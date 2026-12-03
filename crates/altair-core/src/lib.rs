//! Core domain models, settings, theme definitions, and bundle formats for Altair App Store.

pub mod bundle;
pub mod error;
pub mod models;
pub mod settings;
pub mod theme;

pub use bundle::{
    AltairBundle, BundleAppEntry, BundleMeta, delete_custom_pack, load_custom_packs,
    sanitize_pack_slug, save_custom_pack,
};
pub use error::{AltairError, Result};
pub use models::{
    AppMedia, BadgeKind, CatalogApp, CatalogQuery, CatalogSort, Category, InstalledApp,
    PackageSourceKind, PackageSources, QueueTask, QueueTaskKind, QueueTaskStatus, StarterPack,
};
pub use settings::{
    AltairSettings, AppPaths, BackdropMode, CardDensity, InstallScope, KeyboardShortcuts,
    SelfUpdateMode, TargetArch, UpdateMode, UpdateSchedule,
};
pub use theme::{
    AltairThemeColors, AltairThemeDef, ThemePolarity, parse_hex_rgba, parse_hex_u32_rgba,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_roundtrip_all() {
        assert_eq!(Category::all().len(), 12);
        for &cat in Category::all() {
            assert_eq!(Category::from_slug(cat.slug()), Some(cat));
        }
    }

    #[test]
    fn hex_color_parsing() {
        assert_eq!(parse_hex_rgba("#6366F1").unwrap(), (0x63, 0x66, 0xF1, 255));
        assert_eq!(parse_hex_rgba("#FFFFFF14").unwrap(), (255, 255, 255, 0x14));
        assert_eq!(parse_hex_u32_rgba("#11223344").unwrap(), 0x1122_3344);
        assert!(parse_hex_rgba("#123").is_err());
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
            winget_id: Some("VideoLAN.VLC".into()),
            catalog_slug: Some("vlc".into()),
            install_location: None,
            uninstall_command: None,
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
}
