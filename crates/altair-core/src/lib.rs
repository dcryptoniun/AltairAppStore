//! Core domain models, settings, theme definitions, and bundle formats for Altair App Store.

pub mod audit;
pub mod backup;
pub mod bundle;
pub mod cleaner;
pub mod contributors;
pub mod debloat;
pub mod error;
pub mod footprint;
pub mod i18n;
pub mod identity;
pub mod ipc;
pub mod models;
pub mod settings;
pub mod taxonomy;
pub mod theme;

pub use ipc::{
    IPC_PROTOCOL_VERSION, IpcCommand, IpcErrorCode, IpcRequest, IpcResponse, MAX_IPC_FIELD_BYTES,
    MAX_IPC_REQUEST_BYTES, MAX_IPC_RESPONSE_BYTES, QueueTaskSummary, control_pipe_name,
    encode_ipc_response, parse_and_validate_ipc_request, validate_ipc_command,
};

pub use audit::{
    AuditCategory, AuditLevel, AuditLogEntry, MAX_AUDIT_ENTRIES, append_audit_entry,
    atomic_replace_file, clear_audit_log, compact_audit_log_if_needed, format_audit_export_text,
    load_audit_entries, prune_audit_log_by_age, prune_diagnostic_logs_by_age,
};
pub use backup::{
    LocalBackupOutcome, default_backup_dir, execute_local_backup, is_backup_due,
    resolve_backup_dir, sanitized_backup_prefix,
};
pub use bundle::{
    AltairBundle, BackupPreferencesSnapshot, BundleAppEntry, BundleMeta, delete_custom_pack,
    load_custom_packs, sanitize_pack_slug, save_custom_pack,
};
pub use cleaner::{
    CleanerBadge, CleanerCategoryId, CleanerCategoryScan, CleanerItem, CleanerReceipt,
    CleanerReceiptEntry, CleanerScanReport, CleanerTier, DEFAULT_CLEANER_AGE_HOURS,
    MAX_CLEANER_AGE_HOURS, MAX_CLEANER_PREVIEW_ITEMS, format_bytes,
};
pub use contributors::{
    ContributorStampMeta, GitHubContributor, is_bot_contributor, is_maintainer_login,
    merge_repo_contributors, parse_contributors_feed_json, parse_contributors_json,
    rank_display_label, repo_badge_label, stamp_meta,
};
pub use debloat::{
    AppClassification, BloatAppRule, DebloatPreset, DebloatProfile, DebloatTweakDef,
    HardwareWarningTag, RegHive, RegUndoSpec, RegValue, RiskLevel, ServiceStartMode, TweakAction,
    TweakCategory, TweakScope, TweakState, load_embedded_bloat_rules, load_embedded_presets,
    load_embedded_tweaks, validate_debloat_catalog,
};
pub use error::{AltairError, Result};
pub use footprint::{
    AppFootprint, AttributedPath, FOOTPRINT_CACHE_TTL_SECS, FootprintBucket, FootprintConfidence,
    FootprintSummary, LARGE_CACHE_BYTES_THRESHOLD, LARGE_CACHE_PERCENT_THRESHOLD,
};
pub use i18n::{
    FluentValue, LocaleInfo, Localizer, available_locales, resolve_effective_locale_tag,
};
pub use identity::{
    ALTAIR_WEB_BASE_URL, VersionComparison, build_smart_share_url, compare_versions_clean,
    installed_aliases, is_placeholder_version, namespaced_package_id, normalize_display_version,
    normalize_version_clean, prefer_higher_version, split_namespaced_id, url_encode_query,
    versions_match_clean,
};
pub use models::{
    AppMedia, BadgeKind, CatalogApp, CatalogQuery, CatalogSort, DetectionConfidence,
    DetectionOrigin, GitHubAssetHints, InstalledApp, InstallerTech, PackageSourceKind,
    PackageSources, ProviderCapabilities, QueueTask, QueueTaskKind, QueueTaskStatus, StarterPack,
    is_altair_package_id, is_altair_target,
};
pub use settings::{
    AltairSettings, AppPaths, BackdropMode, BackupFormat, BackupSchedule, CardDensity,
    CustomAppEntry, CustomScanFolder, DriveScanMode, FavoriteAppEntry, InstallScope,
    KeyboardShortcuts, NotificationPlacement, PackageInstallOptions, PortableUpdateBackupMode,
    QueueAutoClearScope, SearchBarWidth, SelfUpdateMode, TargetArch, ToolCustomPaths,
    TrackedExternalApp, UpdateMode, UpdateSchedule, WindowModeState, WindowPlacementState,
    build_channel_label, default_portable_preserve_patterns, is_debug_build, is_dir_writable,
    strip_verbatim_prefix,
};
pub use taxonomy::{
    CatalogTaxonomy, CategoryLocaleText, CategoryMeta, CollectionLocaleText,
    DiscoverCollectionMeta, StarterPackI18nMap, StarterPackLocaleText,
};
pub use theme::{
    AltairThemeColors, AltairThemeDef, CUSTOM_LOCAL_THEME_NAME, ThemePolarity,
    contrast_foreground_hex, is_custom_local_theme, normalize_hex_color, parse_hex_rgba,
    parse_hex_u32_rgba,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taxonomy_and_dev_tool_bundle_roundtrip() {
        let tax = CatalogTaxonomy::from_meta_json(
            Some(
                r#"[
                    {"slug":"customization","aliases":["themes"],"icon":"palette","order":1,"quick_discover":true,"display_name":"Customization","short_name":"Themes","description":"","i18n":{}},
                    {"slug":"hardware","aliases":["diagnostics"],"icon":"cpu","order":2,"quick_discover":false,"display_name":"Hardware","short_name":"Hardware","description":"","i18n":{}},
                    {"slug":"education","aliases":["science"],"icon":"graduation-cap","order":3,"quick_discover":false,"display_name":"Education","short_name":"Education","description":"","i18n":{}},
                    {"slug":"finance","aliases":["budgeting"],"icon":"wallet","order":4,"quick_discover":false,"display_name":"Finance","short_name":"Finance","description":"","i18n":{}}
                ]"#,
            ),
            None,
            None,
        );
        assert_eq!(tax.categories.len(), 4);
        assert_eq!(tax.canonical_category_slug("themes"), "customization");
        assert_eq!(tax.canonical_category_slug("diagnostics"), "hardware");
        assert_eq!(tax.canonical_category_slug("science"), "education");
        assert_eq!(tax.canonical_category_slug("budgeting"), "finance");

        let dev_installed = InstalledApp {
            id: "eslint".into(),
            name: "eslint".into(),
            publisher: "npm".into(),
            installed_version: "9.0.0".into(),
            available_version: Some("9.1.0".into()),
            source: PackageSourceKind::Npm,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: None,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };
        assert!(dev_installed.has_pending_update());
        let bundle = AltairBundle::from_installed("Dev Snapshot", &[dev_installed]);
        assert!(bundle.apps.is_empty());
        assert_eq!(bundle.dev_tools.len(), 1);
        assert_eq!(bundle.dev_tools[0].source, PackageSourceKind::Npm);
        let parsed = AltairBundle::from_toml(&bundle.to_toml().unwrap()).unwrap();
        assert_eq!(parsed.dev_tools.len(), 1);
        assert_eq!(parsed.dev_tools[0].package_id, "eslint");
    }

    #[test]
    fn hex_color_parsing() {
        assert_eq!(parse_hex_rgba("#6366F1").unwrap(), (0x63, 0x66, 0xF1, 255));
        assert_eq!(parse_hex_rgba("#FFFFFF14").unwrap(), (255, 255, 255, 0x14));
        assert_eq!(parse_hex_u32_rgba("#11223344").unwrap(), 0x1122_3344);
        assert!(parse_hex_rgba("#123").is_err());
    }

    #[test]
    fn altair_target_matches_scoop_extras_and_custom_bucket_without_graphql_collision() {
        assert!(is_altair_target(
            Some(PackageSourceKind::Scoop),
            "altair-app-store"
        ));
        assert!(is_altair_target(
            Some(PackageSourceKind::Scoop),
            "extras/altair-app-store"
        ));
        assert!(is_altair_target(Some(PackageSourceKind::Scoop), "altair"));
        assert!(!is_altair_target(
            Some(PackageSourceKind::Scoop),
            "extras/altair"
        ));
        assert!(!is_altair_target(
            Some(PackageSourceKind::Winget),
            "altair-app-store"
        ));
    }

    #[test]
    fn bundle_roundtrip_toml() {
        let installed = vec![InstalledApp {
            id: "VideoLAN.VLC".into(),
            name: "VLC Media Player".into(),
            publisher: "VideoLAN".into(),
            installed_version: "3.0.21".into(),
            available_version: None,
            source: PackageSourceKind::Winget,
            update_source: None,
            winget_id: Some("VideoLAN.VLC".into()),
            catalog_slug: Some("vlc".into()),
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: None,
            is_pinned: true,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        }];
        let bundle = AltairBundle::from_installed("My Snapshot", &installed);
        let toml = bundle.to_toml().unwrap();
        let parsed = AltairBundle::from_toml(&toml).unwrap();
        assert_eq!(parsed.apps.len(), 1);
        assert_eq!(parsed.apps[0].package_id, "VideoLAN.VLC");
        assert_eq!(parsed.apps[0].version.as_deref(), Some("3.0.21"));
    }

    #[test]
    fn custom_pack_save_load_delete_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "altair_pack_test_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let pack = AltairBundle::new_custom_pack(
            "My Dev Setup!",
            Some("Core coding utilities".into()),
            None,
            vec![BundleAppEntry {
                name: "Git".into(),
                slug: Some("git".into()),
                source: PackageSourceKind::Winget,
                package_id: "Git.Git".into(),
                version: None,
                pinned: false,
                custom_args: None,
            }],
        );
        assert_eq!(pack.file_slug(), "my-dev-setup");
        save_custom_pack(&dir, &pack).unwrap();

        let loaded = load_custom_packs(&dir);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].meta.name, "My Dev Setup!");
        assert_eq!(
            loaded[0].meta.description.as_deref(),
            Some("Core coding utilities")
        );

        delete_custom_pack(&dir, &pack.file_slug()).unwrap();
        assert!(load_custom_packs(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_defaults_enable_launch_at_login() {
        let defaults = AltairSettings::default();
        assert!(defaults.launch_at_login);
        assert!(!defaults.start_minimized_to_tray);
        assert!(defaults.auto_fetch_icons);
        assert!(defaults.auto_fetch_screenshots);
        assert!(defaults.show_installed_on_discover);
        assert!(defaults.show_installed_on_browse);
        assert!(defaults.auto_ignore_self_updaters);
        assert!(!defaults.check_edge_updates);
        assert_eq!(defaults.update_mode, UpdateMode::Notify);
        assert!(!defaults.auto_update_on_detection);
        assert!(!defaults.is_auto_update_enabled());
    }

    #[test]
    fn keyboard_shortcuts_match_and_format() {
        assert!(KeyboardShortcuts::matches(
            "ctrl+b", true, false, false, "b"
        ));
        assert!(!KeyboardShortcuts::matches(
            "ctrl+b", false, false, false, "b"
        ));
        assert!(KeyboardShortcuts::matches(
            "ctrl+shift+r",
            true,
            true,
            false,
            "r"
        ));
        assert!(KeyboardShortcuts::matches("f5", false, false, false, "f5"));
        assert!(KeyboardShortcuts::matches_unreserved(
            "ctrl+k", true, false, false, false, false, "k"
        ));
        assert!(!KeyboardShortcuts::matches_unreserved(
            "ctrl+k", true, false, false, true, false, "k"
        ));
        assert!(!KeyboardShortcuts::matches_unreserved(
            "f5", false, false, false, true, false, "f5"
        ));
        assert!(!KeyboardShortcuts::matches_unreserved(
            "f5", false, false, false, false, true, "f5"
        ));
        assert_eq!(
            KeyboardShortcuts::format_display("ctrl+shift+k"),
            "Ctrl+Shift+K"
        );
    }

    #[test]
    fn settings_v031_migration_and_hex_accent_helpers() {
        let legacy_toml = r#"
            theme_name = "Tokyo Night"
            font_scale = 2.5
        "#;
        let parsed: AltairSettings = toml::from_str(legacy_toml).unwrap();
        assert_eq!(
            parsed.notification_placement,
            NotificationPlacement::TopRight
        );
        assert_eq!(parsed.sanitized_notification_duration(), 5);
        assert!(parsed.respect_os_reduced_motion);
        assert!(!parsed.background_scheduler_enabled);
        assert_eq!(parsed.sanitized_font_scale(), 1.15);

        assert_eq!(normalize_hex_color("38bdf8").as_deref(), Some("#38BDF8"));
        assert_eq!(normalize_hex_color("#0ea").as_deref(), Some("#00EEAA"));
        assert_eq!(normalize_hex_color("not-hex"), None);
        assert_eq!(contrast_foreground_hex("#22D3EE"), "#090D16");
        assert_eq!(contrast_foreground_hex("#4F46E5"), "#FFFFFF");
        assert_eq!(parsed.sanitized_status_banner_duration(), Some(6));
        assert_eq!(parsed.queue_auto_clear_minutes, 0);
        assert_eq!(
            parsed.queue_auto_clear_scope,
            QueueAutoClearScope::CompletedOnly
        );

        let mut manual_banner = parsed;
        manual_banner.status_banner_duration_secs = 0;
        assert_eq!(manual_banner.sanitized_status_banner_duration(), None);
        manual_banner.status_banner_duration_secs = 99;
        assert_eq!(manual_banner.sanitized_status_banner_duration(), Some(30));
    }

    #[test]
    fn audit_log_roundtrip_and_debug_paths_differ_from_release() {
        let root = std::env::temp_dir().join(format!(
            "altair_audit_test_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let paths = AppPaths::from_root(&root).unwrap();
        let log_path = paths.audit_log_path();

        let entry1 = AuditLogEntry {
            id: 1,
            timestamp: chrono::Utc::now(),
            category: AuditCategory::Settings,
            level: AuditLevel::Info,
            action: "Theme Changed".into(),
            target: Some("Tokyo Night".into()),
            details: "Switched active theme".into(),
        };
        let entry2 = AuditLogEntry {
            id: 2,
            timestamp: chrono::Utc::now(),
            category: AuditCategory::Packages,
            level: AuditLevel::Success,
            action: "Installed App".into(),
            target: Some("Git.Git".into()),
            details: "Completed successfully".into(),
        };

        append_audit_entry(&log_path, &entry1, MAX_AUDIT_ENTRIES).unwrap();
        append_audit_entry(&log_path, &entry2, MAX_AUDIT_ENTRIES).unwrap();
        let loaded = load_audit_entries(&log_path);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].id, 2);
        assert_eq!(loaded[1].id, 1);

        clear_audit_log(&log_path).unwrap();
        assert!(load_audit_entries(&log_path).is_empty());

        let dbg_paths = AppPaths::resolve_for_profile(true).unwrap();
        let rel_paths = AppPaths::resolve_for_profile(false).unwrap();
        assert_ne!(dbg_paths.data_dir, rel_paths.data_dir);
        assert_ne!(dbg_paths.cache_dir, rel_paths.cache_dir);

        let _ = std::fs::remove_dir_all(&root);
    }
}
