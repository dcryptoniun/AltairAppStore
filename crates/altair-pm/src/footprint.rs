//! Fast, non-blocking True App Storage Footprint scanner using direct Win32
//! `FindFirstFileExW` enumeration with reparse-point & cloud-placeholder guards,
//! background I/O thread priority, and scoped single-app cache cleanup.

use crate::app_paths::{resolve_app_paths, subtract_nested_sizes};
use crate::cleaner::{
    CleanerEnv, CleanerExecutionOutcome, cleaner_receipts_dir, is_forbidden_cleaner_path,
    is_symlink_or_reparse, next_cleaner_receipt_id, save_cleaner_receipt,
};
use crate::uninstaller::safety::protected_paths::{is_protected_path, normalize_path_str};
use altair_core::{
    AppFootprint, AppPaths, AttributedPath, CleanerCategoryId, CleanerReceipt, CleanerReceiptEntry,
    FootprintBucket, FootprintConfidence, InstalledApp,
};
use chrono::Utc;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Maximum worker threads used during background footprint scans.
pub const FOOTPRINT_WORKER_THREADS: usize = 3;

/// Maximum directory recursion depth when summing a single attributed folder.
const MAX_WALK_DEPTH: usize = 16;

/// Walk outcome for one directory tree.
#[derive(Debug, Clone, Copy, Default)]
pub struct DirSizeResult {
    pub bytes: u64,
    pub access_denied: bool,
}

/// Computes the exact 3-bucket [`AppFootprint`] for a single installed application.
pub fn compute_app_footprint(app: &InstalledApp, env: &CleanerEnv) -> AppFootprint {
    let resolution = resolve_app_paths(app, env);
    let mut raw_entries: Vec<(String, u64)> = Vec::with_capacity(resolution.candidates.len());
    let mut denied_flags: Vec<bool> = Vec::with_capacity(resolution.candidates.len());
    let mut partial_access = false;

    for cand in &resolution.candidates {
        let res = measure_dir_logical_size(&cand.path);
        if res.access_denied {
            partial_access = true;
        }
        raw_entries.push((normalize_path_str(&cand.path.to_string_lossy()), res.bytes));
        denied_flags.push(res.access_denied);
    }

    let exclusive = subtract_nested_sizes(&mut raw_entries);
    let mut install_bytes = 0u64;
    let mut data_bytes = 0u64;
    let mut cache_bytes = 0u64;
    let mut all_exact = !resolution.candidates.is_empty();
    let mut paths: Vec<AttributedPath> = Vec::with_capacity(resolution.candidates.len());

    for (idx, cand) in resolution.candidates.into_iter().enumerate() {
        let bytes = exclusive[idx];
        let access_denied = denied_flags[idx];
        if cand.confidence != "exact" {
            all_exact = false;
        }
        match cand.bucket {
            FootprintBucket::Install => install_bytes = install_bytes.saturating_add(bytes),
            FootprintBucket::UserData => data_bytes = data_bytes.saturating_add(bytes),
            FootprintBucket::Cache => cache_bytes = cache_bytes.saturating_add(bytes),
        }
        paths.push(AttributedPath {
            path: cand.path.to_string_lossy().into_owned(),
            bucket: cand.bucket,
            bytes,
            confidence: cand.confidence.to_string(),
            access_denied,
        });
    }

    paths.sort_by_key(|p| std::cmp::Reverse(p.bytes));
    let confidence = if partial_access {
        FootprintConfidence::Partial
    } else if all_exact {
        FootprintConfidence::Exact
    } else {
        FootprintConfidence::High
    };

    AppFootprint {
        app_id: app.effective_package_id().to_string(),
        provider: app.source.display_name().to_ascii_lowercase(),
        install_bytes,
        data_bytes,
        cache_bytes,
        confidence,
        partial_access,
        paths,
        possibly_related: resolution
            .possibly_related
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
        scanned_at: Utc::now().timestamp(),
    }
}

/// Scans a prioritized queue of installed apps using a bounded worker pool (2–4 threads) set to
/// low I/O priority (`THREAD_MODE_BACKGROUND_BEGIN` on Windows), streaming each completed
/// [`AppFootprint`] to `tx` as soon as it finishes.
pub fn scan_footprints_batch(
    apps: Vec<InstalledApp>,
    tx: tokio::sync::mpsc::UnboundedSender<AppFootprint>,
    cancel: Arc<AtomicBool>,
) {
    if apps.is_empty() {
        return;
    }
    let env = Arc::new(CleanerEnv::from_system());
    let queue = Arc::new(Mutex::new(std::collections::VecDeque::from(apps)));
    let workers = FOOTPRINT_WORKER_THREADS.min(queue.lock().map(|q| q.len()).unwrap_or(1));

    std::thread::scope(|scope| {
        for _ in 0..workers {
            let q = Arc::clone(&queue);
            let e = Arc::clone(&env);
            let t = tx.clone();
            let c = Arc::clone(&cancel);
            scope.spawn(move || {
                let _bg = BackgroundIoGuard::enter();
                loop {
                    if c.load(Ordering::Relaxed) {
                        break;
                    }
                    let next_app = q.lock().ok().and_then(|mut guard| guard.pop_front());
                    let Some(app) = next_app else {
                        break;
                    };
                    let fp = compute_app_footprint(&app, &e);
                    if t.send(fp).is_err() {
                        break;
                    }
                }
            });
        }
    });
}

/// Safely cleans **only** the attributed `Cache` bucket paths for one app, skipping symlinks,
/// forbidden paths, and locked files, and records a local [`CleanerReceipt`].
pub fn clean_app_cache_paths(
    app_name: &str,
    cache_paths: &[String],
    app_paths: &AppPaths,
) -> CleanerExecutionOutcome {
    let mut entries = Vec::new();
    let mut errors = Vec::new();
    let mut reclaimed = 0u64;
    let mut deleted_files = 0u64;
    let mut skipped_locked = 0u64;
    let mut deleted_items = 0u64;
    let mut failed_count = 0u64;

    for raw in cache_paths {
        let path = PathBuf::from(raw);
        if !path.is_absolute()
            || is_protected_path(&path)
            || is_forbidden_cleaner_path(&path)
            || is_symlink_or_reparse(&path)
        {
            failed_count += 1;
            errors.push(format!("Blocked unsafe cache path: {}", path.display()));
            continue;
        }
        if !std::fs::symlink_metadata(&path)
            .ok()
            .is_some_and(|m| m.is_dir())
        {
            continue;
        }
        let mut stats = (0u64, 0u64, 0u64);
        clean_cache_dir_recursive(&path, &mut stats, &mut errors);
        let (b, f, l) = stats;
        if f > 0 {
            deleted_items += 1;
        }
        reclaimed += b;
        deleted_files += f;
        skipped_locked += l;
        entries.push(CleanerReceiptEntry {
            category: CleanerCategoryId::AppMediaCaches,
            label: format!("{app_name} cache"),
            path: Some(path),
            reclaimed_bytes: b,
            deleted_files: f,
            skipped_locked: l,
            skipped_recent: 0,
            skipped_missing: 0,
            blocked_safety: 0,
            failed_access_denied: 0,
            failed_io: 0,
            moved_to_recycle_bin: false,
            status: if f > 0 {
                if l > 0 { "partial" } else { "cleaned" }
            } else if l > 0 {
                "locked"
            } else {
                "skipped"
            }
            .to_string(),
        });
    }

    let now = Utc::now();
    let mut receipt = CleanerReceipt {
        id: next_cleaner_receipt_id("app-cache"),
        timestamp: now,
        age_filter_hours: 0,
        deleted_items,
        deleted_files,
        reclaimed_bytes: reclaimed,
        skipped_locked,
        skipped_recent: 0,
        skipped_missing: 0,
        blocked_safety: 0,
        failed_access_denied: 0,
        failed_io: 0,
        failed_count,
        used_elevation: false,
        used_recycle_bin: false,
        entries,
        errors,
    };
    let receipt_path = match save_cleaner_receipt(&cleaner_receipts_dir(app_paths), &receipt) {
        Ok(p) => Some(p),
        Err(err) => {
            tracing::warn!(error = %err, "Failed to persist app cache cleanup receipt");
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

fn clean_cache_dir_recursive(dir: &Path, stats: &mut (u64, u64, u64), errors: &mut Vec<String>) {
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
            let len = meta.len();
            match std::fs::remove_file(&p) {
                Ok(()) => {
                    stats.0 = stats.0.saturating_add(len);
                    stats.1 = stats.1.saturating_add(1);
                }
                Err(err)
                    if matches!(err.raw_os_error(), Some(5 | 32 | 33 | 145))
                        || err.kind() == std::io::ErrorKind::PermissionDenied =>
                {
                    stats.2 = stats.2.saturating_add(1);
                }
                Err(err) => {
                    if errors.len() < 15 {
                        errors.push(format!("{}: {err}", p.display()));
                    }
                }
            }
        } else if meta.is_dir() {
            clean_cache_dir_recursive(&p, stats, errors);
            let _ = std::fs::remove_dir(&p);
        }
    }
}

/// Measures a directory's logical byte size using direct Win32 `FindFirstFileExW`
/// (`FindExInfoBasic`, `FIND_FIRST_EX_LARGE_FETCH`) while skipping reparse points and
/// unhydrated cloud placeholders.
#[cfg(windows)]
pub fn measure_dir_logical_size(root: &Path) -> DirSizeResult {
    let mut out = DirSizeResult::default();
    walk_win32_dir(root, 0, &mut out);
    out
}

#[cfg(windows)]
fn walk_win32_dir(dir: &Path, depth: usize, out: &mut DirSizeResult) {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    use windows::Win32::Storage::FileSystem::{
        FIND_FIRST_EX_LARGE_FETCH, FindClose, FindExInfoBasic, FindExSearchNameMatch,
        FindFirstFileExW, FindNextFileW, WIN32_FIND_DATAW,
    };
    use windows::core::PCWSTR;

    const ATTR_DIRECTORY: u32 = 0x0000_0010;
    const ATTR_REPARSE_POINT: u32 = 0x0000_0400;
    const ATTR_OFFLINE: u32 = 0x0000_1000;
    const ATTR_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

    if depth > MAX_WALK_DEPTH {
        return;
    }

    let mut pattern: Vec<u16> = dir.as_os_str().encode_wide().collect();
    if !pattern.ends_with(&[b'\\' as u16]) {
        pattern.push(b'\\' as u16);
    }
    pattern.push(b'*' as u16);
    pattern.push(0);

    let mut data = WIN32_FIND_DATAW::default();
    // SAFETY: `pattern` is NUL-terminated UTF-16 and `data` is initialized for writing.
    let handle = match unsafe {
        FindFirstFileExW(
            PCWSTR(pattern.as_ptr()),
            FindExInfoBasic,
            (&mut data as *mut WIN32_FIND_DATAW).cast(),
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_LARGE_FETCH,
        )
    } {
        Ok(h) => h,
        Err(err) => {
            if err.code() == ERROR_ACCESS_DENIED.to_hresult() {
                out.access_denied = true;
            }
            return;
        }
    };

    loop {
        let name_len = data
            .cFileName
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(data.cFileName.len());
        let name_slice = &data.cFileName[..name_len];
        let is_dot = name_slice == [b'.' as u16] || name_slice == [b'.' as u16, b'.' as u16];
        if !is_dot {
            let attrs = data.dwFileAttributes;
            let skip = (attrs & ATTR_REPARSE_POINT) != 0
                || (attrs & ATTR_OFFLINE) != 0
                || (attrs & ATTR_RECALL_ON_DATA_ACCESS) != 0;
            if !skip {
                if (attrs & ATTR_DIRECTORY) != 0 {
                    let child = dir.join(OsString::from_wide(name_slice));
                    walk_win32_dir(&child, depth + 1, out);
                } else {
                    let size = ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64);
                    out.bytes = out.bytes.saturating_add(size);
                }
            }
        }
        // SAFETY: `handle` is valid from `FindFirstFileExW` and `data` is writable.
        if unsafe { FindNextFileW(handle, &mut data) }.is_err() {
            break;
        }
    }

    // SAFETY: Closes the valid search handle returned by `FindFirstFileExW`.
    let _ = unsafe { FindClose(handle) };
}

/// Non-Windows fallback logical-size walker for cross-platform unit tests.
#[cfg(not(windows))]
pub fn measure_dir_logical_size(root: &Path) -> DirSizeResult {
    let mut out = DirSizeResult::default();
    walk_std_dir(root, 0, &mut out);
    out
}

#[cfg(not(windows))]
fn walk_std_dir(dir: &Path, depth: usize, out: &mut DirSizeResult) {
    if depth > MAX_WALK_DEPTH || is_symlink_or_reparse(dir) {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(err) => {
            if err.kind() == std::io::ErrorKind::PermissionDenied {
                out.access_denied = true;
            }
            return;
        }
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk_std_dir(&p, depth + 1, out);
        } else if meta.is_file() {
            out.bytes = out.bytes.saturating_add(meta.len());
        }
    }
}

struct BackgroundIoGuard {
    #[cfg(windows)]
    entered: bool,
}

impl BackgroundIoGuard {
    fn enter() -> Self {
        #[cfg(windows)]
        {
            use windows::Win32::System::Threading::{
                GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
            };
            // SAFETY: Lowers only the calling worker thread's I/O & CPU scheduling priority.
            let entered =
                unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) }
                    .is_ok();
            Self { entered }
        }
        #[cfg(not(windows))]
        {
            Self {}
        }
    }
}

impl Drop for BackgroundIoGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.entered {
            use windows::Win32::System::Threading::{
                GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_END,
            };
            // SAFETY: Matches a successful `THREAD_MODE_BACKGROUND_BEGIN` on the same thread.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_paths::is_shared_root_name;

    #[test]
    fn subtract_nested_prevents_double_counting() {
        let mut entries = vec![
            (r"c:\users\a\appdata\roaming\discord".to_string(), 1000),
            (r"c:\users\a\appdata\roaming\discord\cache".to_string(), 600),
            (
                r"c:\users\a\appdata\roaming\discord\code cache".to_string(),
                150,
            ),
        ];
        let exclusive = subtract_nested_sizes(&mut entries);
        assert_eq!(exclusive, vec![250, 600, 150]);
        assert_eq!(exclusive.iter().sum::<u64>(), 1000);
    }

    #[test]
    fn shared_root_blocklist_protects_common_dirs() {
        assert!(is_shared_root_name("Microsoft"));
        assert!(is_shared_root_name("Common Files"));
        assert!(is_shared_root_name("Google"));
        assert!(is_shared_root_name("WindowsApps"));
        assert!(!is_shared_root_name("Discord"));
    }

    #[test]
    fn measure_dir_sums_files_cleanly() {
        let tmp = std::env::temp_dir().join(format!("altair_fp_test_{}", std::process::id()));
        let sub = tmp.join("sub");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(tmp.join("a.bin"), vec![1u8; 128]).unwrap();
        std::fs::write(sub.join("b.bin"), vec![2u8; 256]).unwrap();
        let res = measure_dir_logical_size(&tmp);
        assert!(!res.access_denied);
        assert_eq!(res.bytes, 384);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn subtract_nested_handles_three_levels_and_sibling_prefixes() {
        let mut entries = vec![
            (r"c:\app".to_string(), 1000),
            (r"c:\app\cache".to_string(), 400),
            (r"c:\app\cache\sub".to_string(), 100),
            (r"c:\app2".to_string(), 250),
        ];
        let exclusive = subtract_nested_sizes(&mut entries);
        assert_eq!(exclusive, vec![600, 300, 100, 250]);
        assert_eq!(exclusive.iter().sum::<u64>(), 1250);
    }

    #[test]
    fn clean_app_cache_blocks_relative_and_forbidden_paths() {
        let tmp = std::env::temp_dir().join(format!("altair_fp_clean_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let paths = AppPaths::from_root(&tmp).unwrap();
        let outcome = clean_app_cache_paths(
            "TestApp",
            &[
                "relative/cache".to_string(),
                r"C:\Windows\System32\drivers".to_string(),
            ],
            &paths,
        );
        assert_eq!(outcome.receipt.failed_count, 2);
        assert_eq!(outcome.receipt.deleted_files, 0);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
