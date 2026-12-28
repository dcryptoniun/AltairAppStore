//! Local SQLite FTS5 catalog engine, `source2.msix` parser, and catalog sync for Altair App Store.

pub mod db;
pub mod seed;
pub mod sync;
pub mod winget_index;

pub use db::{CatalogDb, CatalogStats};
pub use seed::{load_bundled_curated_apps, load_bundled_starter_packs};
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
mod tests {
    use super::*;
    use altair_core::CatalogQuery;
    use rusqlite::Connection;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn seed_and_fts5_search() {
        let mut db = CatalogDb::open_in_memory().unwrap();
        let seeded = db.seed_bundled_if_needed().unwrap();
        assert!(seeded >= 40);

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
        assert_eq!(tax.categories.len(), 16);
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
        catalog.seed_bundled_if_needed().unwrap();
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
    fn starter_packs_reference_valid_curated_slugs() {
        let apps = load_bundled_curated_apps().unwrap();
        let packs = load_bundled_starter_packs().unwrap();
        assert!(
            apps.len() >= 120,
            "Expected 120+ curated apps, got {}",
            apps.len()
        );
        assert_eq!(packs.len(), 7);
        let slugs: std::collections::HashSet<&str> = apps.iter().map(|a| a.slug.as_str()).collect();
        for pack in &packs {
            assert!(!pack.app_slugs.is_empty());
            for s in &pack.app_slugs {
                assert!(
                    slugs.contains(s.as_str()),
                    "Starter pack '{}' references missing app slug '{}'",
                    pack.slug,
                    s
                );
            }
        }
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
        db.seed_bundled_if_needed().unwrap();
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
