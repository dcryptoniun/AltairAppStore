use super::*;
use altair_core::{AppPaths, CleanerCategoryId, CleanerReceipt, CleanerReceiptEntry};
use chrono::Utc;
use std::path::{Path, PathBuf};

#[test]
fn rejects_explicit_exclusions_and_traversals() {
    assert!(is_forbidden_cleaner_path(Path::new(r"C:\Windows\Prefetch")));
    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Windows\Prefetch\CHROME.EXE-1234.pf"
    )));
    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Windows\System32\drivers"
    )));
    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Users\Alice\Downloads"
    )));
    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Users\Alice\AppData\Local\Google\Chrome\User Data\Default\Cookies"
    )));
    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Users\Alice\AppData\Local\Google\Chrome\User Data\Default\Login Data"
    )));
    assert!(is_forbidden_cleaner_path(Path::new(r"C:\Temp\..\Windows")));
    assert!(is_forbidden_cleaner_path(Path::new(r"C:\")));
    assert!(!is_forbidden_cleaner_path(Path::new(
        r"C:\Users\Alice\AppData\Local\Temp\stale_installer.tmp"
    )));
}

#[test]
fn strict_child_and_root_allowlist_validation() {
    let root = CleanerTargetRoot {
        label: "User Temp".to_string(),
        path: PathBuf::from(r"C:\Users\Alice\AppData\Local\Temp"),
        requires_admin: false,
        enumerate_children: true,
        running_process_check: None,
        note: None,
    };
    assert!(is_strict_child_of(
        Path::new(r"C:\Users\Alice\AppData\Local\Temp\foo.tmp"),
        &root.path
    ));
    assert!(!is_strict_child_of(&root.path, &root.path));
    assert!(
        validate_cleaner_path(
            CleanerCategoryId::UserTemp,
            Path::new(r"C:\Users\Alice\AppData\Local\Temp\foo.tmp"),
            std::slice::from_ref(&root)
        )
        .is_ok()
    );
    assert!(
        validate_cleaner_path(
            CleanerCategoryId::UserTemp,
            &root.path,
            std::slice::from_ref(&root)
        )
        .is_err()
    );
    assert!(
        validate_cleaner_path(
            CleanerCategoryId::UserTemp,
            Path::new(r"C:\Users\Alice\Documents\secret.txt"),
            &[root]
        )
        .is_err()
    );

    // Thumbnail Explorer directory only allows thumbcache_*.db files
    let thumb_root = CleanerTargetRoot {
        label: "Explorer Thumbnail Cache".to_string(),
        path: PathBuf::from(r"C:\Users\Alice\AppData\Local\Microsoft\Windows\Explorer"),
        requires_admin: false,
        enumerate_children: true,
        running_process_check: None,
        note: None,
    };
    assert!(
        validate_cleaner_path(
            CleanerCategoryId::ThumbnailShaderCache,
            Path::new(r"C:\Users\Alice\AppData\Local\Microsoft\Windows\Explorer\thumbcache_96.db"),
            std::slice::from_ref(&thumb_root)
        )
        .is_ok()
    );
    assert!(
        validate_cleaner_path(
            CleanerCategoryId::ThumbnailShaderCache,
            Path::new(r"C:\Users\Alice\AppData\Local\Microsoft\Windows\Explorer\iconcache_idx.db"),
            &[thumb_root]
        )
        .is_err()
    );
}

#[test]
fn elevated_validator_blocks_unlisted_categories_and_paths() {
    assert!(
        validate_elevated_cleaner_path(
            CleanerCategoryId::UserTemp.as_str(),
            Path::new(r"C:\Users\Alice\AppData\Local\Temp\foo.tmp")
        )
        .is_err()
    );
    assert!(
        validate_elevated_cleaner_path(
            CleanerCategoryId::SystemTemp.as_str(),
            Path::new(r"C:\Windows\System32\cmd.exe")
        )
        .is_err()
    );
    assert!(
        validate_elevated_cleaner_path("unknown_cat", Path::new(r"C:\Windows\Temp\foo.tmp"))
            .is_err()
    );
}

#[test]
fn receipt_save_load_prune_and_clear_roundtrip() {
    let dir = std::env::temp_dir().join(format!(
        "altair_cleaner_receipt_test_{}",
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let paths = AppPaths::from_root(&dir).unwrap();
    let r_dir = cleaner_receipts_dir(&paths);

    let receipt = CleanerReceipt {
        id: "clean-123".to_string(),
        timestamp: Utc::now(),
        age_filter_hours: 24,
        deleted_items: 2,
        deleted_files: 5,
        reclaimed_bytes: 2048,
        skipped_locked: 1,
        skipped_recent: 3,
        skipped_missing: 0,
        blocked_safety: 0,
        failed_access_denied: 0,
        failed_io: 0,
        failed_count: 0,
        used_elevation: false,
        used_recycle_bin: true,
        entries: vec![CleanerReceiptEntry {
            category: CleanerCategoryId::WingetTemp,
            label: "setup.exe".to_string(),
            path: Some(PathBuf::from(r"C:\Temp\WinGet\setup.exe")),
            reclaimed_bytes: 2048,
            deleted_files: 5,
            skipped_locked: 1,
            skipped_recent: 3,
            skipped_missing: 0,
            blocked_safety: 0,
            failed_access_denied: 0,
            failed_io: 0,
            moved_to_recycle_bin: true,
            status: "partial".to_string(),
        }],
        errors: Vec::new(),
    };
    let saved = save_cleaner_receipt(&r_dir, &receipt).unwrap();
    assert!(saved.is_file());
    let loaded = load_cleaner_receipts(&r_dir);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].id, "clean-123");
    assert!(loaded[0].used_recycle_bin);
    assert!(format_receipt_summary(&loaded[0]).contains("2.0 KB"));

    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Users\Alice\Downloads\installer.exe"
    )));
    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Users\Alice\AppData\Local\Google\Chrome\User Data\Default\Network\Cookies\data"
    )));
    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Users\Alice\AppData\Local\Mozilla\Firefox\Profiles\abc\logins.json"
    )));
    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Users\Alice\AppData\Local\Mozilla\Firefox\Profiles\abc\key4.db"
    )));
    assert!(is_forbidden_cleaner_path(Path::new(
        r"C:\Users\Alice\AppData\Local\Google\Chrome\User Data\Default\Sessions\Tabs"
    )));
    assert!(
        validate_elevated_cleaner_path(
            CleanerCategoryId::OrphanedLeftovers.as_str(),
            Path::new(r"D:\Fake\Program Files\EvilDir")
        )
        .is_err()
    );
    assert!(
        validate_elevated_cleaner_path(
            CleanerCategoryId::OrphanedLeftovers.as_str(),
            Path::new(r"C:\Program Files")
        )
        .is_err()
    );
    let id1 = next_cleaner_receipt_id("clean");
    let id2 = next_cleaner_receipt_id("clean");
    assert_ne!(id1, id2);

    clear_cleaner_receipts(&r_dir).unwrap();
    assert!(load_cleaner_receipts(&r_dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn compute_age_cutoff_clamps_and_never_overflows() {
    use std::time::{Duration, SystemTime};
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(200_000_000);
    assert!(super::executor::compute_age_cutoff(0, now).is_none());
    let day = super::executor::compute_age_cutoff(24, now).unwrap();
    assert_eq!(now.duration_since(day).unwrap().as_secs(), 24 * 3600);
    let huge = super::executor::compute_age_cutoff(u64::MAX, now).unwrap();
    assert_eq!(
        now.duration_since(huge).unwrap().as_secs(),
        altair_core::MAX_CLEANER_AGE_HOURS * 3600
    );
}

#[test]
fn path_clean_stats_status_distinguishes_partial_failed_blocked_locked_and_skipped() {
    assert_eq!(PathCleanStats::default().entry_status(), "skipped");

    let cleaned = PathCleanStats {
        deleted_files: 2,
        reclaimed_bytes: 512,
        ..Default::default()
    };
    assert_eq!(cleaned.entry_status(), "cleaned");

    let partial_denied = PathCleanStats {
        deleted_files: 2,
        failed_access_denied: 1,
        ..Default::default()
    };
    assert_eq!(partial_denied.entry_status(), "partial");
    assert!(partial_denied.has_errors());

    let denied_only = PathCleanStats {
        failed_access_denied: 1,
        ..Default::default()
    };
    assert_eq!(denied_only.entry_status(), "failed");

    let blocked_only = PathCleanStats {
        blocked_safety: 1,
        ..Default::default()
    };
    assert_eq!(blocked_only.entry_status(), "blocked");

    let locked_only = PathCleanStats {
        skipped_locked: 3,
        ..Default::default()
    };
    assert_eq!(locked_only.entry_status(), "locked");
}

#[test]
fn remove_tree_contents_checked_reports_missing_recent_nested_and_root_escape() {
    use std::time::{Duration, SystemTime};
    let root = std::env::temp_dir().join(format!(
        "altair_cleaner_safety_test_{}",
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let outside = std::env::temp_dir().join(format!(
        "altair_cleaner_outside_test_{}",
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    std::fs::create_dir_all(root.join("nested")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let recent_file = root.join("nested").join("fresh.tmp");
    std::fs::write(&recent_file, b"hello").unwrap();

    // 1. Missing directory increments skipped_missing rather than silently returning.
    let mut stats = PathCleanStats::default();
    let mut errs = Vec::new();
    let missing = root.join("does-not-exist");
    super::executor::remove_tree_contents_checked(
        &missing, &root, false, None, false, &mut stats, &mut errs,
    );
    assert_eq!(stats.skipped_missing, 1);

    // 2. Root escape attempt is blocked immediately.
    let mut escape_stats = PathCleanStats::default();
    let mut escape_errs = Vec::new();
    super::executor::remove_tree_contents_checked(
        &outside,
        &root,
        false,
        None,
        false,
        &mut escape_stats,
        &mut escape_errs,
    );
    assert_eq!(escape_stats.blocked_safety, 1);
    assert!(outside.is_dir());

    // 3. Recent file is skipped and non-empty parent survives cleanly.
    let cutoff = SystemTime::now().checked_sub(Duration::from_secs(3600));
    let mut recent_stats = PathCleanStats::default();
    let mut recent_errs = Vec::new();
    super::executor::remove_tree_contents_checked(
        &root,
        &root,
        false,
        cutoff,
        false,
        &mut recent_stats,
        &mut recent_errs,
    );
    assert_eq!(recent_stats.skipped_recent, 1);
    assert_eq!(recent_stats.deleted_files, 0);
    assert!(recent_file.is_file());
    assert!(recent_errs.is_empty());

    // 4. With no age cutoff, nested file and empty nested dir are removed.
    let mut del_stats = PathCleanStats::default();
    let mut del_errs = Vec::new();
    super::executor::remove_tree_contents_checked(
        &root,
        &root,
        false,
        None,
        false,
        &mut del_stats,
        &mut del_errs,
    );
    assert_eq!(del_stats.deleted_files, 1);
    assert_eq!(del_stats.reclaimed_bytes, 5);
    assert!(!recent_file.exists());
    assert!(!root.join("nested").exists());
    assert!(del_errs.is_empty());

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&outside);
}
