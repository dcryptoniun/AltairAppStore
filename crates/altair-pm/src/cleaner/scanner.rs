//! Parallel, read-only preview scanner for all Altair Cleaner tiers and categories.

use super::targets::{
    CleanerEnv, CleanerTargetRoot, is_forbidden_cleaner_path, is_symlink_or_reparse,
    resolve_category_roots,
};
use crate::cleanup::InstalledComponentRef;
use crate::guards::running_process_names;
use crate::uninstaller::safety::OwnershipGraph;
use crate::uninstaller::scanners::program_files_orphans::scan_program_files_orphans;
use altair_core::{
    AppPaths, CleanerCategoryId, CleanerCategoryScan, CleanerItem, CleanerScanReport,
    DEFAULT_CLEANER_AGE_HOURS, MAX_CLEANER_PREVIEW_ITEMS,
};
use chrono::Utc;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Maximum directory recursion depth when summing a single cleaner item size.
const MAX_SCAN_DEPTH: usize = 12;

/// Scans all 13 Cleaner categories concurrently across Tiers 1, 2, and 3.
///
/// Purely read-only: **never** deletes or modifies any files. Applies the age filter
/// (`age_filter_hours`, default `24`) and skips symlinks/reparse points everywhere.
pub fn scan_all_cleaner_targets(
    app_paths: &AppPaths,
    installed_refs: &[InstalledComponentRef],
    age_filter_hours: u64,
) -> CleanerScanReport {
    let started = Instant::now();
    let env = CleanerEnv::from_system();
    let running = running_process_names();
    let effective_age = if age_filter_hours == 0 {
        DEFAULT_CLEANER_AGE_HOURS
    } else {
        age_filter_hours
    };
    let cutoff = SystemTime::now().checked_sub(Duration::from_secs(effective_age * 3600));

    let categories: Vec<CleanerCategoryScan> = std::thread::scope(|scope| {
        let handles: Vec<_> = CleanerCategoryId::ALL
            .iter()
            .copied()
            .map(|cat| {
                let env_ref = &env;
                let running_ref = &running;
                scope.spawn(move || {
                    scan_category_inner(
                        cat,
                        env_ref,
                        app_paths,
                        installed_refs,
                        running_ref,
                        cutoff,
                    )
                })
            })
            .collect();
        handles
            .into_iter()
            .enumerate()
            .map(|(idx, h)| {
                h.join()
                    .unwrap_or_else(|_| CleanerCategoryScan::empty(CleanerCategoryId::ALL[idx]))
            })
            .collect()
    });

    CleanerScanReport {
        scanned_at: Utc::now(),
        age_filter_hours: effective_age,
        categories,
        scan_duration_ms: started.elapsed().as_millis() as u64,
    }
}

/// Scans a single cleaner category (useful for targeted refresh after cleaning).
pub fn scan_single_category(
    cat: CleanerCategoryId,
    app_paths: &AppPaths,
    installed_refs: &[InstalledComponentRef],
    age_filter_hours: u64,
) -> CleanerCategoryScan {
    let env = CleanerEnv::from_system();
    let running = running_process_names();
    let cutoff = (age_filter_hours > 0)
        .then(|| SystemTime::now().checked_sub(Duration::from_secs(age_filter_hours * 3600)))
        .flatten();
    scan_category_inner(cat, &env, app_paths, installed_refs, &running, cutoff)
}

fn scan_category_inner(
    cat: CleanerCategoryId,
    env: &CleanerEnv,
    app_paths: &AppPaths,
    installed_refs: &[InstalledComponentRef],
    running: &HashSet<String>,
    cutoff: Option<SystemTime>,
) -> CleanerCategoryScan {
    match cat {
        CleanerCategoryId::RecycleBin => scan_recycle_bin(),
        CleanerCategoryId::OrphanedLeftovers => {
            scan_orphaned_leftovers(env, installed_refs, running)
        }
        _ => {
            let roots = resolve_category_roots(cat, env, app_paths);
            let effective_cutoff = cat.applies_age_filter().then_some(cutoff).flatten();
            scan_root_list(cat, &roots, running, effective_cutoff)
        }
    }
}

fn scan_root_list(
    cat: CleanerCategoryId,
    roots: &[CleanerTargetRoot],
    running: &HashSet<String>,
    cutoff: Option<SystemTime>,
) -> CleanerCategoryScan {
    let mut scan = CleanerCategoryScan::empty(cat);
    let mut all_items: Vec<CleanerItem> = Vec::new();
    let mut skipped_apps: Vec<String> = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();

    for root in roots {
        if !root.path.exists() || is_symlink_or_reparse(&root.path) {
            continue;
        }
        let running_match = root.running_process_check.and_then(|(stem, display)| {
            let exe = format!("{stem}.exe");
            let hit = running.iter().any(|p| {
                let low = p.to_ascii_lowercase();
                low == stem || low == exe
            });
            hit.then_some(display)
        });

        if root.enumerate_children {
            let Ok(entries) = std::fs::read_dir(&root.path) else {
                continue;
            };
            let is_explorer_thumbs = cat == CleanerCategoryId::ThumbnailShaderCache
                && root
                    .path
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains(r"\microsoft\windows\explorer");

            for entry in entries.flatten() {
                let path = entry.path();
                if is_symlink_or_reparse(&path) || is_forbidden_cleaner_path(&path) {
                    continue;
                }
                let fname = entry.file_name().to_string_lossy().into_owned();
                if is_explorer_thumbs {
                    let low = fname.to_ascii_lowercase();
                    if !(low.starts_with("thumbcache_") && low.ends_with(".db")) {
                        continue;
                    }
                }
                let dedup_key = path.to_string_lossy().to_ascii_lowercase();
                if !seen_paths.insert(dedup_key.clone()) {
                    continue;
                }
                let (bytes, files, recent_count, recent_bytes) =
                    measure_entry_with_age(&path, cutoff, 0);
                scan.skipped_recent_count += recent_count;
                scan.skipped_recent_bytes += recent_bytes;
                if bytes == 0 && files == 0 {
                    continue;
                }
                if let Some(app_name) = running_match {
                    if !skipped_apps.iter().any(|s| s == app_name) {
                        skipped_apps.push(app_name.to_string());
                    }
                }
                scan.total_bytes += bytes;
                scan.total_files += files;
                let default_sel =
                    cat.default_checked() && !root.requires_admin && running_match.is_none();
                all_items.push(CleanerItem {
                    id: format!("{}:{dedup_key}", cat.as_str()),
                    category: cat,
                    label: fname,
                    path: Some(path),
                    size_bytes: bytes,
                    file_count: files,
                    requires_admin: root.requires_admin,
                    is_recycle_bin: false,
                    is_running_skipped: running_match.is_some(),
                    running_app: running_match.map(str::to_string),
                    selected: default_sel,
                    note: root.note.clone(),
                });
            }
        } else {
            let dedup_key = root.path.to_string_lossy().to_ascii_lowercase();
            if !seen_paths.insert(dedup_key.clone()) {
                continue;
            }
            let (bytes, files, recent_count, recent_bytes) =
                measure_entry_with_age(&root.path, cutoff, 0);
            scan.skipped_recent_count += recent_count;
            scan.skipped_recent_bytes += recent_bytes;
            if bytes == 0 && files == 0 {
                continue;
            }
            if let Some(app_name) = running_match {
                if !skipped_apps.iter().any(|s| s == app_name) {
                    skipped_apps.push(app_name.to_string());
                }
            }
            scan.total_bytes += bytes;
            scan.total_files += files;
            let default_sel =
                cat.default_checked() && !root.requires_admin && running_match.is_none();
            all_items.push(CleanerItem {
                id: format!("{}:{dedup_key}", cat.as_str()),
                category: cat,
                label: root.label.clone(),
                path: Some(root.path.clone()),
                size_bytes: bytes,
                file_count: files,
                requires_admin: root.requires_admin,
                is_recycle_bin: false,
                is_running_skipped: running_match.is_some(),
                running_app: running_match.map(str::to_string),
                selected: default_sel,
                note: root.note.clone(),
            });
        }
    }

    // Sort largest reclaimable items first so users immediately see the biggest wins.
    all_items.sort_by(|a, b| {
        b.size_bytes.cmp(&a.size_bytes).then_with(|| {
            a.label
                .to_ascii_lowercase()
                .cmp(&b.label.to_ascii_lowercase())
        })
    });
    if all_items.len() > MAX_CLEANER_PREVIEW_ITEMS {
        scan.truncated_items = all_items.len() - MAX_CLEANER_PREVIEW_ITEMS;
        all_items.truncate(MAX_CLEANER_PREVIEW_ITEMS);
    }
    scan.items = all_items;
    scan.running_apps_skipped = skipped_apps;
    scan
}

fn measure_entry_with_age(
    path: &Path,
    cutoff: Option<SystemTime>,
    depth: usize,
) -> (u64, u64, u64, u64) {
    if depth > MAX_SCAN_DEPTH || is_symlink_or_reparse(path) {
        return (0, 0, 0, 0);
    }
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return (0, 0, 0, 0);
    };
    if meta.is_file() {
        let len = meta.len();
        if let Some(limit) = cutoff
            && let Ok(modified) = meta.modified()
            && modified > limit
        {
            return (0, 0, 1, len);
        }
        return (len, 1, 0, 0);
    }
    if meta.is_dir() {
        let Ok(entries) = std::fs::read_dir(path) else {
            return (0, 0, 0, 0);
        };
        let mut bytes = 0u64;
        let mut files = 0u64;
        let mut rec_count = 0u64;
        let mut rec_bytes = 0u64;
        for entry in entries.flatten() {
            let (b, f, rc, rb) = measure_entry_with_age(&entry.path(), cutoff, depth + 1);
            bytes += b;
            files += f;
            rec_count += rc;
            rec_bytes += rb;
        }
        return (bytes, files, rec_count, rec_bytes);
    }
    (0, 0, 0, 0)
}

fn scan_orphaned_leftovers(
    env: &CleanerEnv,
    installed_refs: &[InstalledComponentRef],
    running: &HashSet<String>,
) -> CleanerCategoryScan {
    let mut scan = CleanerCategoryScan::empty(CleanerCategoryId::OrphanedLeftovers);
    if installed_refs.is_empty() {
        scan.unavailable_reason =
            Some("Scan Installed Library first so Altair can cross-check active apps.".to_string());
        return scan;
    }
    let _ = env;
    let mut roots: Vec<PathBuf> = Vec::new();
    for pf in [r"C:\Program Files", r"C:\Program Files (x86)"] {
        let p = PathBuf::from(pf);
        if p.is_dir() {
            roots.push(p);
        }
    }
    let running_vec: Vec<String> = running.iter().cloned().collect();
    let graph = OwnershipGraph::build(installed_refs, &running_vec, &[]);
    let orphans = scan_program_files_orphans(&roots, &graph);

    let mut items: Vec<CleanerItem> = orphans
        .into_iter()
        .filter(|o| !o.confidence.blocked && o.confidence.score >= 45)
        .filter(|o| !is_symlink_or_reparse(&o.path) && !is_forbidden_cleaner_path(&o.path))
        .map(|o| {
            let label = o
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| o.path.to_string_lossy().into_owned());
            let key = o.path.to_string_lossy().to_ascii_lowercase();
            let size = o.total_bytes;
            let files = o.file_count as u64;
            scan.total_bytes += size;
            scan.total_files += files;
            let note = if o.is_empty {
                Some("Empty leftover folder not matched to any installed app.".to_string())
            } else {
                Some(format!(
                    "Unreferenced folder (confidence score: {}) — review carefully before removing.",
                    o.confidence.score
                ))
            };
            CleanerItem {
                id: format!("orphaned_leftovers:{key}"),
                category: CleanerCategoryId::OrphanedLeftovers,
                label,
                path: Some(o.path),
                size_bytes: size,
                file_count: files,
                requires_admin: true,
                is_recycle_bin: false,
                is_running_skipped: false,
                running_app: None,
                selected: false, // Always review first
                note,
            }
        })
        .collect();

    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    if items.len() > MAX_CLEANER_PREVIEW_ITEMS {
        scan.truncated_items = items.len() - MAX_CLEANER_PREVIEW_ITEMS;
        items.truncate(MAX_CLEANER_PREVIEW_ITEMS);
    }
    scan.items = items;
    scan
}

#[cfg(windows)]
fn scan_recycle_bin() -> CleanerCategoryScan {
    use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
    use windows::core::PCWSTR;

    let mut scan = CleanerCategoryScan::empty(CleanerCategoryId::RecycleBin);
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    // SAFETY: `info.cbSize` is initialized to the struct size and `PCWSTR::null()` queries all drives.
    let hr = unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) };
    if hr.is_ok() && (info.i64Size > 0 || info.i64NumItems > 0) {
        let bytes = info.i64Size.max(0) as u64;
        let files = info.i64NumItems.max(0) as u64;
        scan.total_bytes = bytes;
        scan.total_files = files;
        scan.items.push(CleanerItem {
            id: "recycle_bin:all".to_string(),
            category: CleanerCategoryId::RecycleBin,
            label: format!("Windows Recycle Bin ({files} items)"),
            path: None,
            size_bytes: bytes,
            file_count: files,
            requires_admin: false,
            is_recycle_bin: true,
            is_running_skipped: false,
            running_app: None,
            selected: false, // Permanent deletion — always require explicit opt-in
            note: Some("Empties the Recycle Bin permanently across all drives.".to_string()),
        });
    }
    scan
}

#[cfg(not(windows))]
fn scan_recycle_bin() -> CleanerCategoryScan {
    let mut scan = CleanerCategoryScan::empty(CleanerCategoryId::RecycleBin);
    scan.unavailable_reason = Some("Recycle Bin inspection is Windows-only.".to_string());
    scan
}
