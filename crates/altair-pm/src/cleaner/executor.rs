//! Safe manual cleaner execution engine with privilege separation, locked-file handling,
//! Windows Update service guard, and atomic local receipt recording.

use super::receipt::{cleaner_receipts_dir, next_cleaner_receipt_id, save_cleaner_receipt};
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathCleanStats {
    pub reclaimed_bytes: u64,
    pub deleted_files: u64,
    pub skipped_locked: u64,
    pub skipped_recent: u64,
    pub skipped_missing: u64,
    pub blocked_safety: u64,
    pub failed_access_denied: u64,
    pub failed_io: u64,
}

impl PathCleanStats {
    /// Derives a truthful receipt entry status without masking partial failures or access denials.
    pub fn entry_status(&self) -> &'static str {
        let has_failures = self.failed_access_denied > 0 || self.failed_io > 0;
        if self.deleted_files > 0 {
            if has_failures || self.skipped_locked > 0 || self.blocked_safety > 0 {
                "partial"
            } else {
                "cleaned"
            }
        } else if has_failures {
            "failed"
        } else if self.blocked_safety > 0 {
            "blocked"
        } else if self.skipped_locked > 0 {
            "locked"
        } else {
            "skipped"
        }
    }

    pub fn has_errors(&self) -> bool {
        self.failed_access_denied > 0 || self.failed_io > 0 || self.blocked_safety > 0
    }
}

/// Computes an overflow-safe file-age cutoff capped at [`altair_core::MAX_CLEANER_AGE_HOURS`].
pub(crate) fn compute_age_cutoff(age_filter_hours: u64, now: SystemTime) -> Option<SystemTime> {
    if age_filter_hours == 0 {
        return None;
    }
    let clamped = age_filter_hours.min(altair_core::MAX_CLEANER_AGE_HOURS);
    let secs = clamped.checked_mul(3600)?;
    now.checked_sub(Duration::from_secs(secs))
}

fn is_sharing_or_lock_error(err: &std::io::Error) -> bool {
    matches!(err.raw_os_error(), Some(32 | 33))
}

fn is_access_denied_error(err: &std::io::Error) -> bool {
    err.raw_os_error() == Some(5) || err.kind() == std::io::ErrorKind::PermissionDenied
}

fn is_dir_not_empty_error(err: &std::io::Error) -> bool {
    err.raw_os_error() == Some(145) || err.kind() == std::io::ErrorKind::DirectoryNotEmpty
}

fn push_bounded_error(errors: &mut Vec<String>, msg: String) {
    if errors.len() < 20 {
        errors.push(msg);
    }
}

fn record_io_failure(
    path: &Path,
    err: &std::io::Error,
    stats: &mut PathCleanStats,
    errors: &mut Vec<String>,
) {
    if err.kind() == std::io::ErrorKind::NotFound {
        stats.skipped_missing += 1;
    } else if is_sharing_or_lock_error(err) {
        stats.skipped_locked += 1;
    } else if is_access_denied_error(err) {
        stats.failed_access_denied += 1;
        push_bounded_error(errors, format!("{}: access denied ({err})", path.display()));
    } else {
        stats.failed_io += 1;
        push_bounded_error(errors, format!("{}: {err}", path.display()));
    }
}

fn is_within_root(path: &Path, root: &Path) -> bool {
    let norm = |p: &Path| {
        altair_core::strip_verbatim_prefix(p)
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    let p_s = norm(path);
    let r_s = norm(root);
    if p_s.is_empty() || r_s.is_empty() {
        return false;
    }
    p_s == r_s
        || p_s
            .strip_prefix(&r_s)
            .is_some_and(|rest| rest.starts_with('\\'))
}

#[cfg(windows)]
fn move_path_to_recycle_bin(target: &Path) -> Result<()> {
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };
    use windows::core::PCWSTR;

    // Double null-terminated UTF-16 path required by SHFileOperationW (strip `\\?\` prefix).
    let clean_target = altair_core::strip_verbatim_prefix(target);
    let mut wide: Vec<u16> = clean_target
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .collect();
    wide.push(0);
    wide.push(0);

    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        ..Default::default()
    };

    // SAFETY: `wide` is double-NUL terminated and lives for the duration of `SHFileOperationW`.
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc == 0 && !op.fAnyOperationsAborted.as_bool() && !target.exists() {
        Ok(())
    } else if op.fAnyOperationsAborted.as_bool() {
        bail!("Move to Recycle Bin aborted for {}", target.display())
    } else {
        bail!(
            "SHFileOperationW could not move {} to Recycle Bin (code {rc})",
            target.display()
        )
    }
}

#[cfg(not(windows))]
fn move_path_to_recycle_bin(target: &Path) -> Result<()> {
    bail!(
        "Recycle Bin move is Windows-only (target: {}).",
        target.display()
    )
}

fn delete_single_file(
    path: &Path,
    use_recycle_bin: bool,
) -> std::result::Result<(), std::io::Error> {
    if use_recycle_bin {
        move_path_to_recycle_bin(path).map_err(|err| std::io::Error::other(err.to_string()))
    } else {
        std::fs::remove_file(path)
    }
}

fn remove_file_if_eligible(
    path: &Path,
    allowed_root: &Path,
    cutoff: Option<SystemTime>,
    use_recycle_bin: bool,
    stats: &mut PathCleanStats,
    errors: &mut Vec<String>,
) {
    if !is_within_root(path, allowed_root)
        || is_symlink_or_reparse(path)
        || is_forbidden_cleaner_path(path)
    {
        stats.blocked_safety += 1;
        push_bounded_error(
            errors,
            format!(
                "{}: blocked by safety guard (reparse point, forbidden path, or outside root)",
                path.display()
            ),
        );
        return;
    }
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(err) => {
            record_io_failure(path, &err, stats, errors);
            return;
        }
    };
    if meta.file_type().is_symlink() {
        stats.blocked_safety += 1;
        push_bounded_error(
            errors,
            format!("{}: blocked by safety guard (symlink)", path.display()),
        );
        return;
    }
    if !meta.is_file() {
        return;
    }
    if let Some(limit) = cutoff
        && let Ok(modified) = meta.modified()
        && modified > limit
    {
        stats.skipped_recent += 1;
        return;
    }
    // TOCTOU re-check immediately before destructive operation.
    if !is_within_root(path, allowed_root)
        || is_symlink_or_reparse(path)
        || is_forbidden_cleaner_path(path)
    {
        stats.blocked_safety += 1;
        push_bounded_error(
            errors,
            format!("{}: blocked by TOCTOU safety re-check", path.display()),
        );
        return;
    }
    let len = meta.len();
    match delete_single_file(path, use_recycle_bin) {
        Ok(()) => {
            stats.reclaimed_bytes += len;
            stats.deleted_files += 1;
        }
        Err(err) => {
            record_io_failure(path, &err, stats, errors);
        }
    }
}

pub(crate) fn remove_tree_contents_checked(
    dir: &Path,
    allowed_root: &Path,
    remove_self: bool,
    cutoff: Option<SystemTime>,
    use_recycle_bin: bool,
    stats: &mut PathCleanStats,
    errors: &mut Vec<String>,
) {
    if !is_within_root(dir, allowed_root)
        || is_symlink_or_reparse(dir)
        || is_forbidden_cleaner_path(dir)
    {
        stats.blocked_safety += 1;
        push_bounded_error(
            errors,
            format!(
                "{}: blocked by safety guard (reparse point, forbidden path, or outside root)",
                dir.display()
            ),
        );
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(err) => {
            record_io_failure(dir, &err, stats, errors);
            return;
        }
    };
    for entry_res in entries {
        let entry = match entry_res {
            Ok(e) => e,
            Err(err) => {
                record_io_failure(dir, &err, stats, errors);
                continue;
            }
        };
        let p = entry.path();
        if !is_within_root(&p, allowed_root)
            || is_symlink_or_reparse(&p)
            || is_forbidden_cleaner_path(&p)
        {
            stats.blocked_safety += 1;
            push_bounded_error(
                errors,
                format!(
                    "{}: blocked by safety guard (reparse point, forbidden path, or outside root)",
                    p.display()
                ),
            );
            continue;
        }
        let meta = match std::fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(err) => {
                record_io_failure(&p, &err, stats, errors);
                continue;
            }
        };
        if meta.file_type().is_symlink() {
            stats.blocked_safety += 1;
            push_bounded_error(
                errors,
                format!("{}: blocked by safety guard (symlink)", p.display()),
            );
            continue;
        }
        if meta.is_file() {
            remove_file_if_eligible(&p, allowed_root, cutoff, use_recycle_bin, stats, errors);
        } else if meta.is_dir() {
            remove_tree_contents_checked(
                &p,
                allowed_root,
                true,
                cutoff,
                use_recycle_bin,
                stats,
                errors,
            );
        }
    }
    if remove_self {
        if !is_within_root(dir, allowed_root)
            || is_symlink_or_reparse(dir)
            || is_forbidden_cleaner_path(dir)
        {
            stats.blocked_safety += 1;
            return;
        }
        if let Err(err) = std::fs::remove_dir(dir)
            && !is_dir_not_empty_error(&err)
        {
            // Non-empty directory because locked or recent files remain — expected & safe.
            if err.kind() != std::io::ErrorKind::NotFound {
                record_io_failure(dir, &err, stats, errors);
            }
        }
    }
}

/// Executes a single **user-confirmed** cleanup selection.
///
/// User-space items run immediately without UAC; Admin-only items are batched into a single
/// typed `ElevatedCleanerOp` manifest executed by `altair-elevator.exe`.
///
/// When `use_recycle_bin` is `true`, eligible files are moved to the Windows Recycle Bin
/// via `SHFileOperationW(FOF_ALLOWUNDO)` instead of permanent deletion. (Emptying the
/// Recycle Bin category itself always clears the Recycle Bin.)
pub async fn execute_cleaner_plan(
    selected_items: Vec<CleanerItem>,
    app_paths: &AppPaths,
    age_filter_hours: u64,
    use_recycle_bin: bool,
) -> CleanerExecutionOutcome {
    let env = CleanerEnv::from_system();
    let cutoff = compute_age_cutoff(age_filter_hours, SystemTime::now());

    let mut entries: Vec<CleanerReceiptEntry> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut total_reclaimed = 0u64;
    let mut total_files = 0u64;
    let mut total_locked = 0u64;
    let mut total_recent = 0u64;
    let mut total_missing = 0u64;
    let mut total_blocked = 0u64;
    let mut total_denied = 0u64;
    let mut total_io = 0u64;
    let mut total_deleted_items = 0u64;
    let mut failed_count = 0u64;
    let mut any_recycled = false;

    let mut admin_items: Vec<CleanerItem> = Vec::new();
    let mut admin_ops: Vec<ElevatedCleanerOp> = Vec::new();

    for item in selected_items {
        if item.is_running_skipped {
            continue;
        }
        if item.is_recycle_bin {
            match empty_recycle_bin() {
                Ok(true) => {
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
                        skipped_recent: 0,
                        skipped_missing: 0,
                        blocked_safety: 0,
                        failed_access_denied: 0,
                        failed_io: 0,
                        moved_to_recycle_bin: false,
                        status: "cleaned".to_string(),
                    });
                }
                Ok(false) => {
                    entries.push(CleanerReceiptEntry {
                        category: item.category,
                        label: item.label,
                        path: None,
                        reclaimed_bytes: 0,
                        deleted_files: 0,
                        skipped_locked: 0,
                        skipped_recent: 0,
                        skipped_missing: 0,
                        blocked_safety: 0,
                        failed_access_denied: 0,
                        failed_io: 0,
                        moved_to_recycle_bin: false,
                        status: "skipped".to_string(),
                    });
                }
                Err(err) => {
                    failed_count += 1;
                    total_io += 1;
                    let msg = format!("Recycle Bin: {err}");
                    errors.push(msg);
                    entries.push(CleanerReceiptEntry {
                        category: item.category,
                        label: item.label,
                        path: None,
                        reclaimed_bytes: 0,
                        deleted_files: 0,
                        skipped_locked: 0,
                        skipped_recent: 0,
                        skipped_missing: 0,
                        blocked_safety: 0,
                        failed_access_denied: 0,
                        failed_io: 1,
                        moved_to_recycle_bin: false,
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
            total_blocked += 1;
            errors.push(err.to_string());
            entries.push(CleanerReceiptEntry {
                category: item.category,
                label: item.label,
                path: Some(path.clone()),
                reclaimed_bytes: 0,
                deleted_files: 0,
                skipped_locked: 0,
                skipped_recent: 0,
                skipped_missing: 0,
                blocked_safety: 1,
                failed_access_denied: 0,
                failed_io: 0,
                moved_to_recycle_bin: false,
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
        match std::fs::symlink_metadata(path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                stats.blocked_safety += 1;
                push_bounded_error(
                    &mut item_errs,
                    format!("{}: blocked by safety guard (symlink)", path.display()),
                );
            }
            Ok(meta) if meta.is_file() => {
                remove_file_if_eligible(
                    path,
                    path,
                    item_cutoff,
                    use_recycle_bin,
                    &mut stats,
                    &mut item_errs,
                );
            }
            Ok(meta) if meta.is_dir() => {
                let remove_self = allowed_roots.iter().any(|r| {
                    r.enumerate_children
                        && !path
                            .to_string_lossy()
                            .eq_ignore_ascii_case(&r.path.to_string_lossy())
                });
                remove_tree_contents_checked(
                    path,
                    path,
                    remove_self,
                    item_cutoff,
                    use_recycle_bin,
                    &mut stats,
                    &mut item_errs,
                );
            }
            Ok(_) => {}
            Err(err) => record_io_failure(path, &err, &mut stats, &mut item_errs),
        }

        let status = stats.entry_status();
        if stats.deleted_files > 0 {
            total_deleted_items += 1;
            if use_recycle_bin {
                any_recycled = true;
            }
        }
        if matches!(status, "failed" | "blocked") {
            failed_count += 1;
        }
        total_reclaimed += stats.reclaimed_bytes;
        total_files += stats.deleted_files;
        total_locked += stats.skipped_locked;
        total_recent += stats.skipped_recent;
        total_missing += stats.skipped_missing;
        total_blocked += stats.blocked_safety;
        total_denied += stats.failed_access_denied;
        total_io += stats.failed_io;
        errors.extend(item_errs);
        entries.push(CleanerReceiptEntry {
            category: item.category,
            label: item.label,
            path: Some(path.clone()),
            reclaimed_bytes: stats.reclaimed_bytes,
            deleted_files: stats.deleted_files,
            skipped_locked: stats.skipped_locked,
            skipped_recent: stats.skipped_recent,
            skipped_missing: stats.skipped_missing,
            blocked_safety: stats.blocked_safety,
            failed_access_denied: stats.failed_access_denied,
            failed_io: stats.failed_io,
            moved_to_recycle_bin: use_recycle_bin && stats.deleted_files > 0,
            status: status.to_string(),
        });
    }

    let used_elevation = !admin_ops.is_empty();
    if !admin_ops.is_empty() {
        let elev_results: Vec<(usize, Result<PathCleanStats>)> = if crate::is_running_elevated() {
            admin_ops
                .iter()
                .enumerate()
                .map(|(i, op)| {
                    (
                        i,
                        execute_elevated_cleaner_op(op, age_filter_hours, use_recycle_bin),
                    )
                })
                .collect()
        } else {
            run_elevated_cleaner_ops(admin_ops, age_filter_hours, use_recycle_bin).await
        };
        for (idx, item) in admin_items.into_iter().enumerate() {
            let found = elev_results.iter().find(|(i, _)| *i == idx).map(|(_, r)| r);
            match found {
                Some(Ok(stats)) => {
                    let status = stats.entry_status();
                    if stats.deleted_files > 0 {
                        total_deleted_items += 1;
                        if use_recycle_bin {
                            any_recycled = true;
                        }
                    }
                    if matches!(status, "failed" | "blocked") {
                        failed_count += 1;
                    }
                    total_reclaimed += stats.reclaimed_bytes;
                    total_files += stats.deleted_files;
                    total_locked += stats.skipped_locked;
                    total_recent += stats.skipped_recent;
                    total_missing += stats.skipped_missing;
                    total_blocked += stats.blocked_safety;
                    total_denied += stats.failed_access_denied;
                    total_io += stats.failed_io;
                    entries.push(CleanerReceiptEntry {
                        category: item.category,
                        label: item.label,
                        path: item.path,
                        reclaimed_bytes: stats.reclaimed_bytes,
                        deleted_files: stats.deleted_files,
                        skipped_locked: stats.skipped_locked,
                        skipped_recent: stats.skipped_recent,
                        skipped_missing: stats.skipped_missing,
                        blocked_safety: stats.blocked_safety,
                        failed_access_denied: stats.failed_access_denied,
                        failed_io: stats.failed_io,
                        moved_to_recycle_bin: use_recycle_bin && stats.deleted_files > 0,
                        status: status.to_string(),
                    });
                }
                Some(Err(err)) => {
                    failed_count += 1;
                    total_io += 1;
                    errors.push(format!("{}: {err}", item.label));
                    entries.push(CleanerReceiptEntry {
                        category: item.category,
                        label: item.label,
                        path: item.path,
                        reclaimed_bytes: 0,
                        deleted_files: 0,
                        skipped_locked: 0,
                        skipped_recent: 0,
                        skipped_missing: 0,
                        blocked_safety: 0,
                        failed_access_denied: 0,
                        failed_io: 1,
                        moved_to_recycle_bin: false,
                        status: "failed".to_string(),
                    });
                }
                None => {
                    failed_count += 1;
                    total_io += 1;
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
                        skipped_recent: 0,
                        skipped_missing: 0,
                        blocked_safety: 0,
                        failed_access_denied: 0,
                        failed_io: 1,
                        moved_to_recycle_bin: false,
                        status: "failed".to_string(),
                    });
                }
            }
        }
    }

    let now = Utc::now();
    let mut receipt = CleanerReceipt {
        id: next_cleaner_receipt_id("clean"),
        timestamp: now,
        age_filter_hours: age_filter_hours.min(altair_core::MAX_CLEANER_AGE_HOURS),
        deleted_items: total_deleted_items,
        deleted_files: total_files,
        reclaimed_bytes: total_reclaimed,
        skipped_locked: total_locked,
        skipped_recent: total_recent,
        skipped_missing: total_missing,
        blocked_safety: total_blocked,
        failed_access_denied: total_denied,
        failed_io: total_io,
        failed_count,
        used_elevation,
        used_recycle_bin: any_recycled || use_recycle_bin,
        entries,
        errors,
    };

    let receipt_dir = cleaner_receipts_dir(app_paths);
    let receipt_path = match save_cleaner_receipt(&receipt_dir, &receipt) {
        Ok(p) => Some(p),
        Err(err) => {
            tracing::warn!(error = %err, "Failed to persist cleaner receipt");
            receipt
                .errors
                .push(format!("Could not save cleanup receipt: {err}"));
            None
        }
    };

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
    use_recycle_bin: bool,
) -> Result<PathCleanStats> {
    let cutoff = compute_age_cutoff(age_filter_hours, SystemTime::now());
    match op {
        ElevatedCleanerOp::RemovePath { category_id, path } => {
            validate_elevated_cleaner_path(category_id, path)?;
            let cat = CleanerCategoryId::parse(category_id)
                .ok_or_else(|| anyhow::anyhow!("Unknown cleaner category '{category_id}'"))?;
            let item_cutoff = cat.applies_age_filter().then_some(cutoff).flatten();
            let mut stats = PathCleanStats::default();
            let mut errs = Vec::new();
            match std::fs::symlink_metadata(path) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    stats.blocked_safety += 1;
                    push_bounded_error(
                        &mut errs,
                        format!("{}: blocked by safety guard (symlink)", path.display()),
                    );
                }
                Ok(meta) if meta.is_file() => {
                    remove_file_if_eligible(
                        path,
                        path,
                        item_cutoff,
                        use_recycle_bin,
                        &mut stats,
                        &mut errs,
                    );
                }
                Ok(meta) if meta.is_dir() => {
                    let remove_self = cat == CleanerCategoryId::OrphanedLeftovers
                        || cat == CleanerCategoryId::SystemTemp
                        || cat == CleanerCategoryId::CrashDumpsWer;
                    remove_tree_contents_checked(
                        path,
                        path,
                        remove_self,
                        item_cutoff,
                        use_recycle_bin,
                        &mut stats,
                        &mut errs,
                    );
                }
                Ok(_) => {}
                Err(err) => record_io_failure(path, &err, &mut stats, &mut errs),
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
            match std::fs::symlink_metadata(download_dir) {
                Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {
                    remove_tree_contents_checked(
                        download_dir,
                        download_dir,
                        false,
                        None,
                        use_recycle_bin,
                        &mut stats,
                        &mut errs,
                    );
                }
                Ok(m) if m.file_type().is_symlink() => {
                    stats.blocked_safety += 1;
                    push_bounded_error(
                        &mut errs,
                        format!(
                            "{}: blocked by safety guard (symlink)",
                            download_dir.display()
                        ),
                    );
                }
                Ok(_) => {}
                Err(err) => record_io_failure(download_dir, &err, &mut stats, &mut errs),
            }
            for dir in delivery_opt_dirs {
                match std::fs::symlink_metadata(dir) {
                    Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {
                        remove_tree_contents_checked(
                            dir,
                            dir,
                            false,
                            None,
                            use_recycle_bin,
                            &mut stats,
                            &mut errs,
                        );
                    }
                    Ok(m) if m.file_type().is_symlink() => {
                        stats.blocked_safety += 1;
                        push_bounded_error(
                            &mut errs,
                            format!("{}: blocked by safety guard (symlink)", dir.display()),
                        );
                    }
                    Ok(_) => {}
                    Err(err) => record_io_failure(dir, &err, &mut stats, &mut errs),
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
fn empty_recycle_bin() -> Result<bool> {
    use windows::Win32::UI::Shell::{
        SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO,
        SHQueryRecycleBinW,
    };
    use windows::core::PCWSTR;

    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    // SAFETY: `info.cbSize` is initialized and `PCWSTR::null()` queries all drives.
    if unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }.is_ok()
        && info.i64Size <= 0
        && info.i64NumItems <= 0
    {
        return Ok(false);
    }

    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    // SAFETY: Empties the Recycle Bin silently after explicit user confirmation in Altair UI.
    unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), flags) }
        .map_err(|err| anyhow::anyhow!("SHEmptyRecycleBinW failed: {err}"))?;
    Ok(true)
}

#[cfg(not(windows))]
fn empty_recycle_bin() -> Result<bool> {
    bail!("Recycle Bin cleanup is Windows-only.")
}
