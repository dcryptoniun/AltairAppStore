//! Safe manual cleaner execution engine with privilege separation, locked-file handling,
//! Windows Update service guard, and atomic local receipt recording.

use super::receipt::{cleaner_receipts_dir, save_cleaner_receipt};
use super::targets::{
    CleanerEnv, is_forbidden_cleaner_path, is_symlink_or_reparse, resolve_category_roots,
    validate_cleaner_path, validate_elevated_cleaner_path,
};
use crate::elevated::{ElevatedCleanerOp, run_elevated_cleaner_ops};
use altair_core::{AppPaths, CleanerCategoryId, CleanerItem, CleanerReceipt, CleanerReceiptEntry};
use anyhow::{Result, bail};
use chrono::Utc;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Outcome returned after executing a user-confirmed cleanup selection.
#[derive(Debug, Clone)]
pub struct CleanerExecutionOutcome {
    pub receipt: CleanerReceipt,
    pub receipt_path: Option<PathBuf>,
}

/// Statistics returned by a single path cleanup operation.
#[derive(Debug, Clone, Default)]
pub struct PathCleanStats {
    pub reclaimed_bytes: u64,
    pub deleted_files: u64,
    pub skipped_locked: u64,
}

fn is_locked_error(err: &std::io::Error) -> bool {
    matches!(err.raw_os_error(), Some(5 | 32 | 33 | 145))
        || err.kind() == std::io::ErrorKind::PermissionDenied
}

fn remove_file_if_eligible(
    path: &Path,
    cutoff: Option<SystemTime>,
    stats: &mut PathCleanStats,
    errors: &mut Vec<String>,
) {
    if is_symlink_or_reparse(path) || is_forbidden_cleaner_path(path) {
        return;
    }
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return;
    };
    if !meta.is_file() {
        return;
    }
    if let Some(limit) = cutoff
        && let Ok(modified) = meta.modified()
        && modified > limit
    {
        return;
    }
    let len = meta.len();
    match std::fs::remove_file(path) {
        Ok(()) => {
            stats.reclaimed_bytes += len;
            stats.deleted_files += 1;
        }
        Err(err) if is_locked_error(&err) => {
            stats.skipped_locked += 1;
        }
        Err(err) => {
            if errors.len() < 20 {
                errors.push(format!("{}: {err}", path.display()));
            }
        }
    }
}

fn remove_tree_contents(
    dir: &Path,
    remove_self: bool,
    cutoff: Option<SystemTime>,
    stats: &mut PathCleanStats,
    errors: &mut Vec<String>,
) {
    if is_symlink_or_reparse(dir) || is_forbidden_cleaner_path(dir) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if is_symlink_or_reparse(&p) || is_forbidden_cleaner_path(&p) {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.is_file() {
            remove_file_if_eligible(&p, cutoff, stats, errors);
        } else if meta.is_dir() {
            remove_tree_contents(&p, true, cutoff, stats, errors);
        }
    }
    if remove_self && let Err(err) = std::fs::remove_dir(dir) {
        // Non-empty directory because locked or recent (<24h) files remain — expected & safe.
        if !is_locked_error(&err) && err.raw_os_error() != Some(145) && errors.len() < 20 {
            errors.push(format!("{}: {err}", dir.display()));
        }
    }
}

/// Executes a single **user-confirmed** cleanup selection.
///
/// User-space items run immediately without UAC; Admin-only items are batched into a single
/// typed `ElevatedCleanerOp` manifest executed by `altair-elevator.exe`.
pub async fn execute_cleaner_plan(
    selected_items: Vec<CleanerItem>,
    app_paths: &AppPaths,
    age_filter_hours: u64,
) -> CleanerExecutionOutcome {
    let env = CleanerEnv::from_system();
    let cutoff = (age_filter_hours > 0)
        .then(|| SystemTime::now().checked_sub(Duration::from_secs(age_filter_hours * 3600)))
        .flatten();

    let mut entries: Vec<CleanerReceiptEntry> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut total_reclaimed = 0u64;
    let mut total_files = 0u64;
    let mut total_locked = 0u64;
    let mut total_deleted_items = 0u64;
    let mut failed_count = 0u64;

    let mut admin_items: Vec<CleanerItem> = Vec::new();
    let mut admin_ops: Vec<ElevatedCleanerOp> = Vec::new();

    for item in selected_items {
        if item.is_running_skipped {
            continue;
        }
        if item.is_recycle_bin {
            match empty_recycle_bin() {
                Ok(()) => {
                    total_reclaimed += item.size_bytes;
                    total_files += item.file_count;
                    total_deleted_items += 1;
                    entries.push(CleanerReceiptEntry {
                        category: item.category,
                        label: item.label,
                        path: None,
                        reclaimed_bytes: item.size_bytes,
                        deleted_files: item.file_count,
                        skipped_locked: 0,
                        status: "cleaned".to_string(),
                    });
                }
                Err(err) => {
                    failed_count += 1;
                    let msg = format!("Recycle Bin: {err}");
                    errors.push(msg);
                    entries.push(CleanerReceiptEntry {
                        category: item.category,
                        label: item.label,
                        path: None,
                        reclaimed_bytes: 0,
                        deleted_files: 0,
                        skipped_locked: 0,
                        status: "failed".to_string(),
                    });
                }
            }
            continue;
        }

        let Some(ref path) = item.path else {
            continue;
        };

        if item.requires_admin {
            if item.category == CleanerCategoryId::WindowsUpdateCache {
                let sd = env
                    .system_root
                    .join("SoftwareDistribution")
                    .join("Download");
                let is_sd = path
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("softwaredistribution");
                if is_sd {
                    admin_ops.push(ElevatedCleanerOp::CleanWindowsUpdate {
                        download_dir: sd,
                        delivery_opt_dirs: Vec::new(),
                    });
                } else {
                    admin_ops.push(ElevatedCleanerOp::RemovePath {
                        category_id: item.category.as_str().to_string(),
                        path: path.clone(),
                    });
                }
            } else {
                admin_ops.push(ElevatedCleanerOp::RemovePath {
                    category_id: item.category.as_str().to_string(),
                    path: path.clone(),
                });
            }
            admin_items.push(item);
            continue;
        }

        // User-space item: strictly validate against allowlisted category roots before deletion.
        let allowed_roots = resolve_category_roots(item.category, &env, app_paths);
        if let Err(err) = validate_cleaner_path(item.category, path, &allowed_roots) {
            failed_count += 1;
            errors.push(err.to_string());
            entries.push(CleanerReceiptEntry {
                category: item.category,
                label: item.label,
                path: Some(path.clone()),
                reclaimed_bytes: 0,
                deleted_files: 0,
                skipped_locked: 0,
                status: "blocked".to_string(),
            });
            continue;
        }

        let item_cutoff = item
            .category
            .applies_age_filter()
            .then_some(cutoff)
            .flatten();
        let mut stats = PathCleanStats::default();
        let mut item_errs = Vec::new();
        if path.is_file() {
            remove_file_if_eligible(path, item_cutoff, &mut stats, &mut item_errs);
        } else if path.is_dir() {
            let remove_self = allowed_roots.iter().any(|r| {
                r.enumerate_children
                    && !path
                        .to_string_lossy()
                        .eq_ignore_ascii_case(&r.path.to_string_lossy())
            });
            remove_tree_contents(path, remove_self, item_cutoff, &mut stats, &mut item_errs);
        }
        let status = if stats.deleted_files > 0 {
            total_deleted_items += 1;
            if stats.skipped_locked > 0 {
                "partial"
            } else {
                "cleaned"
            }
        } else if stats.skipped_locked > 0 {
            "locked"
        } else {
            "skipped"
        };
        total_reclaimed += stats.reclaimed_bytes;
        total_files += stats.deleted_files;
        total_locked += stats.skipped_locked;
        errors.extend(item_errs);
        entries.push(CleanerReceiptEntry {
            category: item.category,
            label: item.label,
            path: Some(path.clone()),
            reclaimed_bytes: stats.reclaimed_bytes,
            deleted_files: stats.deleted_files,
            skipped_locked: stats.skipped_locked,
            status: status.to_string(),
        });
    }

    let used_elevation = !admin_ops.is_empty();
    if !admin_ops.is_empty() {
        let elev_results = run_elevated_cleaner_ops(admin_ops, age_filter_hours).await;
        for (idx, item) in admin_items.into_iter().enumerate() {
            let found = elev_results.iter().find(|(i, _)| *i == idx).map(|(_, r)| r);
            match found {
                Some(Ok(stats)) => {
                    if stats.deleted_files > 0 {
                        total_deleted_items += 1;
                    }
                    total_reclaimed += stats.reclaimed_bytes;
                    total_files += stats.deleted_files;
                    total_locked += stats.skipped_locked;
                    entries.push(CleanerReceiptEntry {
                        category: item.category,
                        label: item.label,
                        path: item.path,
                        reclaimed_bytes: stats.reclaimed_bytes,
                        deleted_files: stats.deleted_files,
                        skipped_locked: stats.skipped_locked,
                        status: if stats.deleted_files > 0 {
                            if stats.skipped_locked > 0 {
                                "partial"
                            } else {
                                "cleaned"
                            }
                        } else if stats.skipped_locked > 0 {
                            "locked"
                        } else {
                            "skipped"
                        }
                        .to_string(),
                    });
                }
                Some(Err(err)) => {
                    failed_count += 1;
                    errors.push(format!("{}: {err}", item.label));
                    entries.push(CleanerReceiptEntry {
                        category: item.category,
                        label: item.label,
                        path: item.path,
                        reclaimed_bytes: 0,
                        deleted_files: 0,
                        skipped_locked: 0,
                        status: "failed".to_string(),
                    });
                }
                None => {
                    failed_count += 1;
                    errors.push(format!(
                        "{}: elevated runner did not report status",
                        item.label
                    ));
                    entries.push(CleanerReceiptEntry {
                        category: item.category,
                        label: item.label,
                        path: item.path,
                        reclaimed_bytes: 0,
                        deleted_files: 0,
                        skipped_locked: 0,
                        status: "failed".to_string(),
                    });
                }
            }
        }
    }

    let now = Utc::now();
    let receipt = CleanerReceipt {
        id: format!("clean-{}", now.timestamp_millis()),
        timestamp: now,
        age_filter_hours,
        deleted_items: total_deleted_items,
        deleted_files: total_files,
        reclaimed_bytes: total_reclaimed,
        skipped_locked: total_locked,
        skipped_recent: 0,
        failed_count,
        used_elevation,
        entries,
        errors,
    };

    let receipt_dir = cleaner_receipts_dir(app_paths);
    let receipt_path = save_cleaner_receipt(&receipt_dir, &receipt).ok();

    CleanerExecutionOutcome {
        receipt,
        receipt_path,
    }
}

/// Executes a single typed [`ElevatedCleanerOp`] **inside `altair-elevator.exe`** after
/// strict allowlist re-validation (zero shell strings).
pub fn execute_elevated_cleaner_op(
    op: &ElevatedCleanerOp,
    age_filter_hours: u64,
) -> Result<PathCleanStats> {
    let cutoff = (age_filter_hours > 0)
        .then(|| SystemTime::now().checked_sub(Duration::from_secs(age_filter_hours * 3600)))
        .flatten();
    match op {
        ElevatedCleanerOp::RemovePath { category_id, path } => {
            validate_elevated_cleaner_path(category_id, path)?;
            let cat = CleanerCategoryId::parse(category_id)
                .ok_or_else(|| anyhow::anyhow!("Unknown cleaner category '{category_id}'"))?;
            let item_cutoff = cat.applies_age_filter().then_some(cutoff).flatten();
            let mut stats = PathCleanStats::default();
            let mut errs = Vec::new();
            if path.is_file() {
                remove_file_if_eligible(path, item_cutoff, &mut stats, &mut errs);
            } else if path.is_dir() {
                let remove_self = cat == CleanerCategoryId::OrphanedLeftovers
                    || cat == CleanerCategoryId::SystemTemp
                    || cat == CleanerCategoryId::CrashDumpsWer;
                remove_tree_contents(path, remove_self, item_cutoff, &mut stats, &mut errs);
            }
            if !errs.is_empty() && stats.deleted_files == 0 && stats.skipped_locked == 0 {
                bail!("{}", errs.join("; "));
            }
            Ok(stats)
        }
        ElevatedCleanerOp::CleanWindowsUpdate {
            download_dir,
            delivery_opt_dirs,
        } => {
            validate_elevated_cleaner_path(
                CleanerCategoryId::WindowsUpdateCache.as_str(),
                download_dir,
            )?;
            for dir in delivery_opt_dirs {
                validate_elevated_cleaner_path(
                    CleanerCategoryId::WindowsUpdateCache.as_str(),
                    dir,
                )?;
            }
            let _guard = pause_wuauserv_guard();
            let mut stats = PathCleanStats::default();
            let mut errs = Vec::new();
            if download_dir.is_dir() {
                remove_tree_contents(download_dir, false, None, &mut stats, &mut errs);
            }
            for dir in delivery_opt_dirs {
                if dir.is_dir() {
                    remove_tree_contents(dir, false, None, &mut stats, &mut errs);
                }
            }
            if !errs.is_empty() && stats.deleted_files == 0 && stats.skipped_locked == 0 {
                bail!("{}", errs.join("; "));
            }
            Ok(stats)
        }
    }
}

struct WuauservGuard {
    should_restart: bool,
}

impl Drop for WuauservGuard {
    fn drop(&mut self) {
        if self.should_restart {
            let _ = run_sc_command(&["start", "wuauserv"]);
        }
    }
}

fn pause_wuauserv_guard() -> WuauservGuard {
    #[cfg(windows)]
    {
        let stopped = run_sc_command(&["stop", "wuauserv"]);
        if stopped {
            std::thread::sleep(Duration::from_millis(800));
        }
        WuauservGuard {
            should_restart: stopped,
        }
    }
    #[cfg(not(windows))]
    {
        WuauservGuard {
            should_restart: false,
        }
    }
}

fn run_sc_command(args: &[&str]) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let mut cmd = std::process::Command::new("sc.exe");
        cmd.args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(crate::process::CREATE_NO_WINDOW);
        cmd.status().is_ok_and(|s| s.success())
    }
    #[cfg(not(windows))]
    {
        let _ = args;
        false
    }
}

#[cfg(windows)]
fn empty_recycle_bin() -> Result<()> {
    use windows::Win32::UI::Shell::{
        SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW,
    };
    use windows::core::PCWSTR;

    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    // SAFETY: Empties the Recycle Bin silently after explicit user confirmation in Altair UI.
    let hr = unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), flags) };
    if hr.is_ok() {
        Ok(())
    } else {
        bail!("SHEmptyRecycleBinW failed (0x{:08X})", hr.0 as u32)
    }
}

#[cfg(not(windows))]
fn empty_recycle_bin() -> Result<()> {
    bail!("Recycle Bin cleanup is Windows-only.")
}
