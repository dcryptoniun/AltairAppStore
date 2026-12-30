//! Local SQLite FTS5 catalog engine, `source2.msix` parser, and catalog sync for Altair App Store.

pub mod db;
pub mod sync;
pub mod winget_index;

pub use db::{CatalogDb, CatalogStats};
pub use sync::{
    CatalogManifest, DEFAULT_CATALOG_MANIFEST_URL, SyncOutcome, sync_catalog_into_db,
    sync_from_manifest, validate_sync_url, verify_and_install_zst,
};
pub use winget_index::{
    MAX_SOURCE2_MSIX_BYTES, WINGET_SOURCE2_URL, WingetIndexPackage, download_and_import_source2,
    download_and_parse_source2, download_bounded_winget_msix, extract_db_from_msix_bytes,
    find_local_winget_db, parse_winget_sqlite,
};

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use altair_core::{BadgeKind, CatalogApp, CatalogQuery, PackageSources, StarterPack};
    use rusqlite::Connection;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn sample_app(
        slug: &str,
        name: &str,
        categories: &[&str],
        badges: Vec<BadgeKind>,
        winget: &str,
        version: &str,
    ) -> CatalogApp {
        CatalogApp {
            slug: slug.into(),
            name: name.into(),
            publisher: "Sample Publisher".into(),
            summary: format!("{name} sample summary"),
            description: format!("{name} test fixture description"),
            categories: categories.iter().map(|s| (*s).into()).collect(),
            tags: vec![slug.into()],
            badges,
            license: "MIT".into(),
            homepage: "https://example.com".into(),
            repository: None,
            version: version.into(),
            size_mb: Some(10.0),
            installer_type: "exe".into(),
            self_updating: false,
            no_admin_required: true,
            popularity_score: 50,
            sources: PackageSources {
                winget: Some(winget.into()),
                ..Default::default()
            },
            media: altair_core::AppMedia::default(),
            is_curated: true,
            updated_at: None,
        }
    }

    pub(crate) fn seed_test_catalog(db: &mut CatalogDb) -> usize {
        let apps = vec![
            sample_app(
                "vlc",
                "VLC Media Player",
                &["media"],
                vec![BadgeKind::Foss, BadgeKind::NoTelemetry],
                "VideoLAN.VLC",
                "3.0.22",
            ),
            sample_app(
                "zed",
                "Zed",
                &["developer"],
                vec![BadgeKind::Foss, BadgeKind::NoTelemetry],
                "ZedIndustries.Zed",
                "0.180.0",
            ),
            sample_app(
                "docker-desktop",
                "Docker Desktop",
                &["developer"],
                vec![BadgeKind::Verified],
                "Docker.DockerDesktop",
                "4.40.0",
            ),
            sample_app(
                "powertoys",
                "Microsoft PowerToys",
                &["customization", "utilities"],
                vec![BadgeKind::Foss],
                "Microsoft.PowerToys",
                "0.90.0",
            ),
            sample_app(
                "7-zip",
                "7-Zip",
                &["utilities"],
                vec![BadgeKind::Foss, BadgeKind::NoTelemetry],
                "7zip.7zip",
                "25.00",
            ),
        ];
        let packs = vec![StarterPack {
            slug: "essentials".into(),
            name: "Essentials".into(),
            tagline: "Core tools".into(),
            description: "Starter test fixture".into(),
            accent_hex: "#0284c7".into(),
            app_slugs: vec!["vlc".into(), "7-zip".into()],
        }];
        db.upsert_curated(&apps, &packs).unwrap();
        db.set_meta(
            "categories_json",
            r#"[
                {"slug":"media","aliases":[],"icon":"film","order":1,"quick_discover":true,"display_name":"Media","short_name":"Media","description":"","i18n":{}},
                {"slug":"developer","aliases":[],"icon":"code","order":2,"quick_discover":true,"display_name":"Developer","short_name":"Dev","description":"","i18n":{}},
                {"slug":"customization","aliases":[],"icon":"palette","order":3,"quick_discover":false,"display_name":"Customization","short_name":"Themes","description":"","i18n":{}},
                {"slug":"utilities","aliases":[],"icon":"wrench","order":4,"quick_discover":true,"display_name":"Utilities","short_name":"Utils","description":"","i18n":{}}
            ]"#,
        )
        .unwrap();
        apps.len()
    }

    #[test]
    fn seed_and_fts5_search() {
        let mut db = CatalogDb::open_in_memory().unwrap();
        let seeded = seed_test_catalog(&mut db);
        assert_eq!(seeded, 5);

        let vlc = db
            .query(&CatalogQuery {
                text: "vlc".into(),
                ..Default::default()
            })
            .unwrap();
        assert!(vlc.iter().any(|a| a.slug == "vlc"));

        let foss_dev = db
            .query(&CatalogQuery {
                category: Some("developer".into()),
                foss_only: true,
                ..Default::default()
            })
            .unwrap();
        assert!(foss_dev.iter().any(|a| a.slug == "zed"));
        assert!(!foss_dev.iter().any(|a| a.slug == "docker-desktop"));

        let no_tel = db
            .query(&CatalogQuery {
                no_telemetry_only: true,
                ..Default::default()
            })
            .unwrap();
        assert!(
            no_tel
                .iter()
                .all(|a| a.has_badge(altair_core::BadgeKind::NoTelemetry))
        );

        let custom_apps = db
            .query(&CatalogQuery {
                category: Some("customization".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(
            custom_apps
                .iter()
                .any(|a| a.slug == "windhawk" || a.slug == "powertoys")
        );

        let tax = db.load_taxonomy().unwrap();
        assert_eq!(tax.categories.len(), 4);
        let counts = db.category_counts(&tax).unwrap();
        assert!(counts.get("developer").copied().unwrap_or(0) > 0);

        db.set_meta(
            "categories_json",
            r#"[{"slug":"custom-remote","aliases":[],"icon":"wrench","order":1,"quick_discover":true,"display_name":"Remote Tools","short_name":"Remote","description":"","i18n":{}}]"#,
        )
        .unwrap();
        let remote_tax = db.load_taxonomy().unwrap();
        assert_eq!(remote_tax.categories.len(), 1);
        assert_eq!(remote_tax.categories[0].slug, "custom-remote");
    }

    #[test]
    fn source2_msix_extract_and_import() {
        let tmp_dir = std::env::temp_dir().join(format!("altair_test_{}", std::process::id()));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let inner_db = tmp_dir.join("inner.db");
        {
            let conn = Connection::open(&inner_db).unwrap();
            conn.execute_batch(
                "CREATE TABLE packages (id TEXT, name TEXT, publisher TEXT, latest_version TEXT, moniker TEXT, tags TEXT);
                 INSERT INTO packages VALUES ('Example.Tool', 'Example Tool', 'ExampleOrg', '1.2.3', 'ex', 'cli,rust');
                 INSERT INTO packages VALUES ('VideoLAN.VLC', 'VLC Media Player', 'VideoLAN', '3.0.22', 'vlc', 'video');",
            )
            .unwrap();
        }
        let db_bytes = std::fs::read(&inner_db).unwrap();
        let mut zip_buf = Vec::new();
        {
            let cursor = std::io::Cursor::new(&mut zip_buf);
            let mut zip = zip::ZipWriter::new(cursor);
            zip.start_file("Public/index.db", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&db_bytes).unwrap();
            zip.finish().unwrap();
        }

        let extracted = extract_db_from_msix_bytes(&zip_buf, &tmp_dir.join("out.db")).unwrap();
        let parsed = parse_winget_sqlite(&extracted, None).unwrap();
        assert_eq!(parsed.len(), 2);

        let mut catalog = CatalogDb::open_in_memory().unwrap();
        seed_test_catalog(&mut catalog);
        catalog
            .upsert_winget_packages(&[
                parsed[0].clone(),
                parsed[1].clone(),
                WingetIndexPackage {
                    id: "JRSoftware.InnoSetup".into(),
                    name: "Inno Setup 6".into(),
                    publisher: "Jordan Russell".into(),
                    version: "6.7.3".into(),
                    moniker: "innosetup".into(),
                    tags: vec!["installer".into()],
                },
            ])
            .unwrap();

        let inno_spaceless = catalog
            .query(&CatalogQuery {
                text: "innosetup".into(),
                include_raw_sources: true,
                ..Default::default()
            })
            .unwrap();
        assert!(
            inno_spaceless
                .iter()
                .any(|a| a.sources.winget.as_deref() == Some("JRSoftware.InnoSetup"))
        );

        let inno_id = catalog
            .query(&CatalogQuery {
                text: "JRSoftware.InnoSetup".into(),
                include_raw_sources: true,
                ..Default::default()
            })
            .unwrap();
        assert!(
            inno_id
                .iter()
                .any(|a| a.sources.winget.as_deref() == Some("JRSoftware.InnoSetup"))
        );

        let curated_vlc = catalog.get_by_slug("vlc").unwrap().unwrap();
        assert_eq!(curated_vlc.version, "3.0.22");
        assert!(curated_vlc.is_curated);

        let raw_hits = catalog
            .query(&CatalogQuery {
                text: "Example".into(),
                include_raw_sources: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(raw_hits.len(), 1);
        assert_eq!(raw_hits[0].sources.winget.as_deref(), Some("Example.Tool"));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn app_footprint_cache_roundtrip() {
        let db = CatalogDb::open_in_memory().unwrap();
        assert!(db.load_all_footprints().unwrap().is_empty());
        let fp = altair_core::AppFootprint {
            app_id: "Discord.Discord".into(),
            provider: "winget".into(),
            install_bytes: 250 * 1024 * 1024,
            data_bytes: 120 * 1024 * 1024,
            cache_bytes: 400 * 1024 * 1024,
            confidence: altair_core::FootprintConfidence::Exact,
            partial_access: false,
            paths: vec![altair_core::AttributedPath {
                path: r"C:\Users\Alice\AppData\Roaming\discord\Cache".into(),
                bucket: altair_core::FootprintBucket::Cache,
                bytes: 400 * 1024 * 1024,
                confidence: "exact".into(),
                access_denied: false,
            }],
            possibly_related: vec![r"C:\Users\Alice\AppData\Local\DiscordHelper".into()],
            scanned_at: 1_700_000_000,
        };
        db.upsert_footprint(&fp).unwrap();
        let all = db.load_all_footprints().unwrap();
        assert_eq!(all.len(), 1);
        let got = all.get("discord.discord").unwrap();
        assert_eq!(got.total_bytes(), fp.total_bytes());
        assert_eq!(got.paths.len(), 1);
        assert_eq!(got.possibly_related.len(), 1);
        db.delete_footprint("Discord.Discord").unwrap();
        assert!(db.load_all_footprints().unwrap().is_empty());

        // Overwrite + clear_footprint_cache
        db.upsert_footprint(&fp).unwrap();
        let mut updated = fp.clone();
        updated.cache_bytes = 50;
        db.upsert_footprint(&updated).unwrap();
        let after = db.load_all_footprints().unwrap();
        assert_eq!(after.len(), 1);
        assert_eq!(after.get("discord.discord").unwrap().cache_bytes, 50);
        db.clear_footprint_cache().unwrap();
        assert!(db.load_all_footprints().unwrap().is_empty());
    }

    #[test]
    fn fts_query_and_winget_lookup_handle_edge_cases() {
        let mut db = CatalogDb::open_in_memory().unwrap();
        seed_test_catalog(&mut db);
        let q = altair_core::CatalogQuery {
            text: "  \"7-zip\"  ".into(),
            limit: 10,
            ..Default::default()
        };
        let _ = db.query(&q).unwrap();

        let punct = altair_core::CatalogQuery {
            text: "***()\"".into(),
            limit: 10,
            ..Default::default()
        };
        let _ = db.query(&punct).unwrap();

        assert!(
            db.find_by_winget_id("NO.SUCH.PACKAGE.XYZ")
                .unwrap()
                .is_none()
        );
    }
}
