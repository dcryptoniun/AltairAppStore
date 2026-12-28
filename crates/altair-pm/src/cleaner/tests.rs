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
        failed_count: 0,
        used_elevation: false,
        entries: vec![CleanerReceiptEntry {
            category: CleanerCategoryId::WingetTemp,
            label: "setup.exe".to_string(),
            path: Some(PathBuf::from(r"C:\Temp\WinGet\setup.exe")),
            reclaimed_bytes: 2048,
            deleted_files: 5,
            skipped_locked: 1,
            status: "partial".to_string(),
        }],
        errors: Vec::new(),
    };
    let saved = save_cleaner_receipt(&r_dir, &receipt).unwrap();
    assert!(saved.is_file());
    let loaded = load_cleaner_receipts(&r_dir);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].id, "clean-123");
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
