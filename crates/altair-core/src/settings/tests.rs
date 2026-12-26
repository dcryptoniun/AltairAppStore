use super::*;

#[test]
fn package_options_case_insensitive_upsert_and_merge() {
    let mut settings = AltairSettings {
        no_desktop_shortcut: true,
        default_skip_hash_check: false,
        ..AltairSettings::default()
    };

    settings.set_package_options(
        "Mozilla.Firefox",
        PackageInstallOptions {
            preferred_source: Some(PackageSourceKind::Winget),
            prefer_portable: false,
            scope: Some(InstallScope::Machine),
            arch: Some(TargetArch::X64),
            custom_location: Some(r"D:\Apps\Firefox".to_string()),
            custom_args: Some("--silent".to_string()),
            skip_hash_check: true,
            no_desktop_shortcut: false,
            no_start_menu_shortcuts: true,
            interactive: false,
            lock_location: true,
            preserve_data_on_update: Some(true),
            portable_backup_mode: Some(PortableUpdateBackupMode::DataOnly),
            extra_preserve_patterns: vec!["bookmarks".to_string()],
        },
    );

    let effective = settings.effective_package_options("mozilla.firefox");
    assert_eq!(effective.scope, Some(InstallScope::Machine));
    assert_eq!(effective.arch, Some(TargetArch::X64));
    assert_eq!(
        effective.custom_location.as_deref(),
        Some(r"D:\Apps\Firefox")
    );
    assert_eq!(effective.custom_args.as_deref(), Some("--silent"));
    assert!(effective.skip_hash_check);
    assert!(effective.no_desktop_shortcut);
    assert!(effective.no_start_menu_shortcuts);

    settings.set_package_options("MOZILLA.FIREFOX", PackageInstallOptions::default());
    assert!(settings.package_options_for("Mozilla.Firefox").is_none());
}

#[test]
fn corrupt_settings_file_creates_non_clobbering_backup_and_preserves_original() {
    let dir = std::env::temp_dir().join(format!("altair-settings-recovery-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("settings.toml");
    let corrupt_bytes = b"not = [valid toml\n";
    fs::write(&cfg, corrupt_bytes).unwrap();

    let outcome = AltairSettings::load_with_recovery(&cfg);
    assert!(outcome.recovery_warning.is_some());
    let backup = outcome.backup_path.expect("backup path created");
    assert!(backup.is_file());
    assert_eq!(fs::read(&backup).unwrap(), corrupt_bytes);
    assert_eq!(fs::read(&cfg).unwrap(), corrupt_bytes);

    // Second corrupt recovery creates a distinct copy without clobbering the first backup.
    let outcome2 = AltairSettings::load_with_recovery(&cfg);
    let backup2 = outcome2.backup_path.expect("second backup created");
    assert_ne!(backup, backup2);
    assert!(backup.is_file());
    assert!(backup2.is_file());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn legacy_notification_toggle_migrates_to_split_desktop_and_in_app_flags() {
    let dir =
        std::env::temp_dir().join(format!("altair-settings-notif-mig-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // Previously enabled -> both desktop & in-app enabled.
    let cfg_on = dir.join("on.toml");
    let base_toml = toml::to_string(&AltairSettings::default()).unwrap();
    let legacy_on = base_toml
        .lines()
        .filter(|l| {
            !l.starts_with("desktop_notifications")
                && !l.starts_with("in_app_notifications")
                && !l.starts_with("notification_split_migrated")
        })
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&cfg_on, legacy_on).unwrap();
    let loaded_on = AltairSettings::load(&cfg_on).unwrap();
    assert!(loaded_on.desktop_notifications);
    assert!(loaded_on.in_app_notifications);
    assert!(loaded_on.notification_split_migrated);

    // Previously disabled -> desktop disabled, in-app kept enabled.
    let cfg_off = dir.join("off.toml");
    let legacy_disabled = AltairSettings {
        toast_notifications: false,
        ..AltairSettings::default()
    };
    let legacy_off_toml = toml::to_string(&legacy_disabled)
        .unwrap()
        .lines()
        .filter(|l| {
            !l.starts_with("desktop_notifications")
                && !l.starts_with("in_app_notifications")
                && !l.starts_with("notification_split_migrated")
        })
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&cfg_off, legacy_off_toml).unwrap();
    let loaded_off = AltairSettings::load_with_recovery(&cfg_off).settings;
    assert!(!loaded_off.desktop_notifications);
    assert!(loaded_off.in_app_notifications);
    assert!(loaded_off.notification_split_migrated);

    // Explicit post-migration values stay untouched.
    let cfg_custom = dir.join("custom.toml");
    let custom = AltairSettings {
        toast_notifications: true,
        desktop_notifications: true,
        in_app_notifications: false,
        notification_split_migrated: true,
        ..AltairSettings::default()
    };
    custom.save(&cfg_custom).unwrap();
    let loaded_custom = AltairSettings::load(&cfg_custom).unwrap();
    assert!(loaded_custom.desktop_notifications);
    assert!(!loaded_custom.in_app_notifications);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fresh_install_defaults_to_notify_without_auto_update_and_preserves_existing_choices() {
    let dir = std::env::temp_dir().join(format!(
        "altair-settings-update-defaults-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // Fresh install: no settings.toml on disk -> Notify Me + auto_update_on_detection = false.
    let fresh_path = dir.join("fresh.toml");
    let fresh = AltairSettings::load_with_recovery(&fresh_path).settings;
    assert_eq!(fresh.update_mode, UpdateMode::Notify);
    assert!(!fresh.auto_update_on_detection);
    assert!(!fresh.is_auto_update_enabled());
    assert!(fresh_path.is_file());

    // Existing user who already had SilentAuto + auto_update_on_detection = true keeps it.
    let silent_path = dir.join("existing_silent.toml");
    let existing_silent = AltairSettings {
        update_mode: UpdateMode::SilentAuto,
        auto_update_on_detection: true,
        ..AltairSettings::default()
    };
    existing_silent.save(&silent_path).unwrap();
    let loaded_silent = AltairSettings::load_with_recovery(&silent_path).settings;
    assert_eq!(loaded_silent.update_mode, UpdateMode::SilentAuto);
    assert!(loaded_silent.auto_update_on_detection);
    assert!(loaded_silent.is_auto_update_enabled());

    // Existing user who chose Manual keeps Manual.
    let manual_path = dir.join("existing_manual.toml");
    let existing_manual = AltairSettings {
        update_mode: UpdateMode::Manual,
        auto_update_on_detection: false,
        ..AltairSettings::default()
    };
    existing_manual.save(&manual_path).unwrap();
    let loaded_manual = AltairSettings::load(&manual_path).unwrap();
    assert_eq!(loaded_manual.update_mode, UpdateMode::Manual);
    assert!(!loaded_manual.auto_update_on_detection);
    assert!(!loaded_manual.is_auto_update_enabled());

    // Legacy settings.toml without auto_update_on_detection still honors persisted update_mode.
    let legacy_silent_path = dir.join("legacy_silent.toml");
    fs::write(&legacy_silent_path, "update_mode = \"silent-auto\"\n").unwrap();
    let loaded_legacy_silent = AltairSettings::load(&legacy_silent_path).unwrap();
    assert_eq!(loaded_legacy_silent.update_mode, UpdateMode::SilentAuto);
    assert!(loaded_legacy_silent.is_auto_update_enabled());

    let legacy_notify_path = dir.join("legacy_notify.toml");
    fs::write(&legacy_notify_path, "update_mode = \"notify\"\n").unwrap();
    let loaded_legacy_notify = AltairSettings::load(&legacy_notify_path).unwrap();
    assert_eq!(loaded_legacy_notify.update_mode, UpdateMode::Notify);
    assert!(!loaded_legacy_notify.auto_update_on_detection);
    assert!(!loaded_legacy_notify.is_auto_update_enabled());
    assert!(!loaded_legacy_notify.update_policy_notice_dismissed);

    let notice_path = dir.join("notice_dismissed.toml");
    let dismissed = AltairSettings {
        update_policy_notice_dismissed: true,
        ..AltairSettings::default()
    };
    dismissed.save(&notice_path).unwrap();
    let loaded_dismissed = AltairSettings::load(&notice_path).unwrap();
    assert!(loaded_dismissed.update_policy_notice_dismissed);

    let exported = dismissed.to_toml_string().unwrap();
    let reimported = AltairSettings::from_toml_str(&exported).unwrap();
    assert!(reimported.update_policy_notice_dismissed);
    let snap = reimported.backup_settings_snapshot(&dir).unwrap();
    assert!(snap.exists());
    assert!(
        snap.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("altair-settings-") && n.ends_with(".toml"))
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn donation_reminder_and_shortcut_overlay_defaults() {
    let mut s = AltairSettings::default();
    assert_eq!(s.shortcut_overlay_key, "ctrl");
    assert!(!s.donation_reminder_disabled);

    let now = chrono::Utc::now();
    assert!(s.should_show_donation_banner(now));

    // Dismissed 10 days ago -> stay hidden
    s.donation_reminder_last_dismissed = Some((now - chrono::Duration::days(10)).to_rfc3339());
    assert!(!s.should_show_donation_banner(now));

    // Dismissed 15 days ago -> remind again
    s.donation_reminder_last_dismissed = Some((now - chrono::Duration::days(15)).to_rfc3339());
    assert!(s.should_show_donation_banner(now));

    // Permanently disabled -> never remind
    s.donation_reminder_disabled = true;
    assert!(!s.should_show_donation_banner(now));
}

#[test]
fn storage_drive_and_location_preservation_rules() {
    let mut s = AltairSettings::default();
    assert_eq!(s.drive_scan_mode, DriveScanMode::AllFixedDrives);
    assert!(s.preserve_custom_location_on_update);
    assert!(s.auto_remember_custom_location);
    assert!(s.custom_install_append_subfolder);
    assert_eq!(
        s.portable_update_backup_mode,
        PortableUpdateBackupMode::DataOnly
    );

    assert_eq!(
        AltairSettings::normalize_drive_letter("d").as_deref(),
        Some("D:")
    );
    assert_eq!(
        AltairSettings::normalize_drive_letter(r"e:\Apps\Tool").as_deref(),
        Some("E:")
    );
    assert!(s.is_drive_enabled_for_scan("C:", false));
    assert!(s.is_drive_enabled_for_scan("D:", false));
    assert!(!s.is_drive_enabled_for_scan("F:", true));

    s.drive_scan_mode = DriveScanMode::SystemOnly;
    assert!(s.is_drive_enabled_for_scan("C:", false));
    assert!(!s.is_drive_enabled_for_scan("D:", false));

    s.drive_scan_mode = DriveScanMode::SelectedDrives;
    s.scanned_drives = vec!["D:".into(), "E:".into()];
    s.excluded_drives = vec!["E:".into()];
    assert!(!s.is_drive_enabled_for_scan("C:", false));
    assert!(s.is_drive_enabled_for_scan("D:", false));
    assert!(!s.is_drive_enabled_for_scan("E:", false));

    // Global custom_install_dir derives per-app subfolder for fresh installs, never leaks bare root into updates.
    s.custom_install_dir = Some(r"D:\Apps".into());
    let resolved_new = s
        .resolve_new_install_location("Vendor.App", Some("app"), "My App")
        .unwrap();
    assert_eq!(resolved_new.replace('/', "\\"), r"D:\Apps\My App");
    assert_eq!(
        s.resolve_effective_update_location("Vendor.App", Some("app"), None),
        (None, false)
    );
    assert_eq!(
        s.resolve_effective_update_location(
            "Vendor.App",
            Some("app"),
            Some(r"E:\Portable\VendorApp")
        ),
        (Some(r"E:\Portable\VendorApp".into()), true)
    );

    // Locked/remembered per-app location wins over detected location.
    s.remember_package_location("Vendor.App", r"F:\Custom\App", true);
    assert_eq!(
        s.resolve_effective_update_location(
            "Vendor.App",
            Some("app"),
            Some(r"E:\Portable\VendorApp")
        ),
        (Some(r"F:\Custom\App".into()), true)
    );
    assert!(s.effective_package_options("Vendor.App").lock_location);

    // Custom scan folders deduplicate cleanly.
    assert!(s.add_custom_scan_folder(CustomScanFolder::new(r"D:\Portable\", Some("Port".into()))));
    assert!(!s.add_custom_scan_folder(CustomScanFolder::new(
        r"d:\portable",
        Some("Updated".into())
    )));
    assert_eq!(s.custom_scan_folders.len(), 1);
    assert_eq!(s.custom_scan_folders[0].label.as_deref(), Some("Updated"));
    assert!(s.remove_custom_scan_folder(r"D:\PORTABLE"));
    assert!(s.custom_scan_folders.is_empty());

    // Custom apps upsert/remove cleanly.
    assert!(s.upsert_custom_app(CustomAppEntry {
        name: "MyTool".into(),
        install_location: r"E:\Tools\MyTool\".into(),
        ..Default::default()
    }));
    assert_eq!(s.custom_apps.len(), 1);
    assert!(s.custom_apps[0].id.starts_with("folder::"));
    assert!(s.remove_custom_app(r"e:\tools\mytool"));
    assert!(s.custom_apps.is_empty());

    // Path normalization & traversal hardening.
    assert_eq!(
        AltairSettings::normalize_location_path(r"\\?\D:\Apps\Tool\").as_deref(),
        Some(r"D:\Apps\Tool")
    );
    assert_eq!(
        AltairSettings::normalize_location_path(r"d:/").as_deref(),
        Some(r"D:\")
    );
    assert!(AltairSettings::is_valid_custom_path_syntax(
        r"D:\Apps\My..App"
    ));
    assert!(!AltairSettings::is_valid_custom_path_syntax(
        r"D:\Apps\..\Windows"
    ));
    assert!(!AltairSettings::is_valid_custom_path_syntax(
        "D:\\Apps\\Bad\nPath"
    ));
    assert!(!AltairSettings::is_valid_custom_path_syntax(
        r"relative\dir"
    ));
    assert!(!s.add_custom_scan_folder(CustomScanFolder::new(r"D:\Apps\..\Windows", None)));
    assert!(!s.upsert_custom_app(CustomAppEntry {
        name: "Escape".into(),
        install_location: r"D:\Apps\..\System32".into(),
        ..Default::default()
    }));
}

#[test]
fn changelog_unread_and_mark_read_across_versions() {
    let mut s = AltairSettings::default();
    assert!(s.has_unread_changelog("0.7.0"));
    assert!(s.mark_changelog_read("v0.7.0"));
    assert!(!s.has_unread_changelog("0.7.0"));
    assert!(!s.mark_changelog_read("0.7.0"));
    // Next update automatically marks changelog unread again.
    assert!(s.has_unread_changelog("0.7.1"));
    assert!(s.has_unread_changelog("0.8.0"));
    assert!(s.mark_changelog_read("0.8.0"));
    assert!(!s.has_unread_changelog("v0.8.0"));
}

#[test]
fn tracked_external_apps_upsert_update_and_remove() {
    let mut s = AltairSettings::default();
    let entry = TrackedExternalApp {
        id: "gitlab::gitlab.com/org/app".into(),
        name: "My App".into(),
        source: "gitlab".into(),
        target: "gitlab.com/org/app".into(),
        installed_version: Some("1.0.0".into()),
        latest_version: Some("1.2.0".into()),
        latest_published_at: None,
        latest_page_url: None,
        latest_asset_name: None,
        latest_asset_url: None,
        latest_notes: None,
        preferred_asset_substr: None,
        install_location: None,
        browser_only: false,
        last_checked_at: None,
        last_error: None,
    };
    assert!(entry.has_update());
    assert!(s.upsert_tracked_external_app(entry.clone()));
    assert!(!s.upsert_tracked_external_app(TrackedExternalApp {
        installed_version: Some("1.2.0".into()),
        ..entry
    }));
    assert_eq!(s.tracked_external_apps.len(), 1);
    assert!(!s.tracked_external_apps[0].has_update());
    assert!(s.remove_tracked_external_app("GITLAB::GITLAB.COM/ORG/APP"));
    assert!(s.tracked_external_apps.is_empty());
}

#[test]
fn strip_verbatim_prefix_and_stage_dir_work_cleanly() {
    assert_eq!(
        strip_verbatim_prefix(Path::new(r"\\?\D:\Apps\Altair")),
        PathBuf::from(r"D:\Apps\Altair")
    );
    assert_eq!(
        strip_verbatim_prefix(Path::new(r"\\?\UNC\server\share\Altair")),
        PathBuf::from(r"\\server\share\Altair")
    );
    assert_eq!(
        strip_verbatim_prefix(Path::new(r"C:\Apps\Altair")),
        PathBuf::from(r"C:\Apps\Altair")
    );

    let root = std::env::temp_dir().join(format!(
        "altair_paths_stage_test_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let paths = AppPaths::from_root(&root).unwrap();
    let (stage, used_temp) = paths.resolve_github_stage_dir();
    assert!(!used_temp);
    assert_eq!(stage, paths.cache_dir.join("github-releases"));
    let _ = fs::remove_dir_all(&root);
}
