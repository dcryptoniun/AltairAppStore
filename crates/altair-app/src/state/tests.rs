use super::*;
use altair_core::*;
use std::time::Instant;

fn sample_task(
    id: u64,
    slug: Option<&str>,
    package_id: &str,
    kind: QueueTaskKind,
    status: QueueTaskStatus,
) -> QueueTask {
    QueueTask {
        id,
        app_slug: slug.map(str::to_string),
        app_name: package_id.to_string(),
        package_id: package_id.to_string(),
        source: PackageSourceKind::Winget,
        kind,
        status,
        cancelling: false,
        progress: 0.0,
        speed_mbps: None,
        previous_version: None,
        target_version: None,
        logs: Vec::new(),
        error: Some("failed".to_string()),
        created_at: Utc::now(),
        finished_at: Some(Utc::now()),
    }
}

#[test]
fn prune_superseded_tasks_removes_matching_failed_and_cancelled_only() {
    let mut queue = vec![
        sample_task(
            1,
            Some("wordcraft"),
            "ArtCraft.WordCraft",
            QueueTaskKind::Update,
            QueueTaskStatus::Failed,
        ),
        sample_task(
            2,
            Some("audacity"),
            "Audacity.Audacity",
            QueueTaskKind::Update,
            QueueTaskStatus::Cancelled,
        ),
        sample_task(
            3,
            Some("wordcraft"),
            "ArtCraft.WordCraft",
            QueueTaskKind::Update,
            QueueTaskStatus::Completed,
        ),
        sample_task(
            4,
            Some("wordcraft"),
            "ArtCraft.WordCraft",
            QueueTaskKind::Uninstall,
            QueueTaskStatus::Failed,
        ),
    ];

    prune_superseded_tasks(
        &mut queue,
        None,
        "artcraft.wordcraft",
        QueueTaskKind::Update,
    );

    let ids: Vec<u64> = queue.iter().map(|t| t.id).collect();
    // Failed Update for WordCraft (#1) is removed; Completed Update (#3),
    // Uninstall (#4), and unrelated Audacity (#2) remain.
    assert_eq!(ids, vec![2, 3, 4]);

    // Cross-source Install retry matching by slug clears prior Failed/Cancelled Install/Adopt too.
    queue.push(sample_task(
        5,
        Some("git"),
        "Git.Git",
        QueueTaskKind::Install,
        QueueTaskStatus::Failed,
    ));
    prune_superseded_tasks(&mut queue, Some("git"), "git", QueueTaskKind::Adopt);
    assert!(!queue.iter().any(|t| t.id == 5));
}

#[test]
fn status_banner_timer_countdown_and_hover_pause() {
    let t0 = Instant::now();
    let mut banner = StatusBannerState::new(1, "Done!".into(), Some(6), t0);
    assert!(!banner.is_expired(t0 + Duration::from_secs(3)));
    let frac = banner
        .remaining_fraction(t0 + Duration::from_secs(3))
        .unwrap();
    assert!((frac - 0.5).abs() < 0.05);

    banner.set_hovered(true, t0 + Duration::from_secs(3));
    assert!(!banner.is_expired(t0 + Duration::from_secs(20)));
    banner.set_hovered(false, t0 + Duration::from_secs(20));
    assert!(!banner.is_expired(t0 + Duration::from_secs(22)));
    assert!(banner.is_expired(t0 + Duration::from_secs(24)));
}

#[test]
fn prune_expired_queue_tasks_respects_interval_and_scope() {
    let now = Utc::now();
    let old = now - chrono::Duration::minutes(20);
    let fresh = now - chrono::Duration::minutes(2);

    let mut old_done = sample_task(
        1,
        None,
        "A.B",
        QueueTaskKind::Install,
        QueueTaskStatus::Completed,
    );
    old_done.finished_at = Some(old);
    let mut old_fail = sample_task(
        2,
        None,
        "C.D",
        QueueTaskKind::Update,
        QueueTaskStatus::Failed,
    );
    old_fail.finished_at = Some(old);
    let mut fresh_done = sample_task(
        3,
        None,
        "E.F",
        QueueTaskKind::Install,
        QueueTaskStatus::Completed,
    );
    fresh_done.finished_at = Some(fresh);
    let active = sample_task(
        4,
        None,
        "G.H",
        QueueTaskKind::Install,
        QueueTaskStatus::Downloading,
    );

    let mut q = vec![old_done, old_fail, fresh_done, active];
    let removed = prune_expired_queue_tasks(&mut q, 15, QueueAutoClearScope::CompletedOnly, now);
    assert_eq!(removed, 1);
    let ids: Vec<u64> = q.iter().map(|t| t.id).collect();
    assert_eq!(ids, vec![2, 3, 4]);

    let removed_all = prune_expired_queue_tasks(&mut q, 15, QueueAutoClearScope::AllFinished, now);
    assert_eq!(removed_all, 1);
    let ids_after: Vec<u64> = q.iter().map(|t| t.id).collect();
    assert_eq!(ids_after, vec![3, 4]);
}

#[test]
fn ignored_and_skipped_exclusions_restore_pending_update_when_cleared() {
    let mut settings = AltairSettings::default();
    settings.ignored_packages.push("mozilla.firefox".into());
    settings
        .skipped_versions
        .push(("git.git".into(), "2.48.0".into()));

    let mut firefox = InstalledApp {
        id: "Mozilla.Firefox".into(),
        name: "Firefox".into(),
        publisher: "Mozilla".into(),
        installed_version: "132.0".into(),
        available_version: Some("133.0".into()),
        source: PackageSourceKind::Winget,
        update_source: None,
        winget_id: Some("Mozilla.Firefox".into()),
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
        is_ignored: true,
        is_self_updating: false,
        estimated_size_kb: None,
        install_date: None,
    };

    assert!(!firefox.has_pending_update());
    // Simulating unignore clears `is_ignored` so available update surfaces immediately.
    settings
        .ignored_packages
        .retain(|p| !p.eq_ignore_ascii_case("Mozilla.Firefox"));
    firefox.is_ignored = settings
        .ignored_packages
        .iter()
        .any(|p| p.eq_ignore_ascii_case("Mozilla.Firefox"));
    assert!(firefox.has_pending_update());

    // Skipped version match is case-insensitive on package ID and clears cleanly.
    assert!(
        settings
            .skipped_versions
            .iter()
            .any(|(p, v)| p.eq_ignore_ascii_case("Git.Git") && v == "2.48.0")
    );
    settings
        .skipped_versions
        .retain(|(p, v)| !(p.eq_ignore_ascii_case("Git.Git") && v == "2.48.0"));
    assert!(settings.skipped_versions.is_empty());
}

#[test]
fn completed_update_clears_pending_version_immediately() {
    let mut installed = vec![InstalledApp {
        id: "Adobe.Acrobat.Reader.64-bit".into(),
        name: "Adobe Acrobat Reader".into(),
        publisher: "Adobe".into(),
        installed_version: "24.001".into(),
        available_version: Some("24.002".into()),
        source: PackageSourceKind::Winget,
        update_source: None,
        winget_id: Some("Adobe.Acrobat.Reader.64-bit".into()),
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
    }];
    apply_completed_update_to_installed(
        &mut installed,
        "adobe.acrobat.reader.64-bit",
        QueueTaskKind::Update,
    );
    assert_eq!(installed[0].installed_version, "24.002");
    assert!(installed[0].available_version.is_none());
    assert!(!installed[0].has_pending_update());
}

#[test]
fn summarize_active_queue_describes_app_phase_and_progress() {
    assert!(super::summarize_active_queue(&[]).is_none());

    let mut t1 = sample_task(
        1,
        None,
        "Git.Git",
        QueueTaskKind::Update,
        QueueTaskStatus::Downloading,
    );
    t1.app_name = "Git for Windows".into();
    t1.progress = 42.0;
    let t2 = sample_task(
        2,
        None,
        "VLC.VLC",
        QueueTaskKind::Install,
        QueueTaskStatus::Queued,
    );
    let summary = super::summarize_active_queue(&[t2, t1]).expect("active summary");
    assert_eq!(summary.active_count, 2);
    assert!(summary.label.contains("Downloading Git for Windows"));
    assert!(summary.label.contains("42%"));
    assert!(summary.tooltip.contains("2 active queue item(s) total"));
}

#[test]
fn resolve_and_fallback_install_sources_honor_overrides() {
    let mut settings = AltairSettings {
        source_priority: vec![
            PackageSourceKind::Winget,
            PackageSourceKind::GitHub,
            PackageSourceKind::Scoop,
        ],
        ..Default::default()
    };
    settings.set_package_options(
        "argus",
        altair_core::PackageInstallOptions {
            preferred_source: Some(PackageSourceKind::GitHub),
            ..Default::default()
        },
    );
    settings.set_package_options(
        "Ray-lea/Argus",
        altair_core::PackageInstallOptions {
            prefer_portable: true,
            ..Default::default()
        },
    );

    let app = CatalogApp {
        slug: "argus".into(),
        name: "Argus".into(),
        publisher: "Ray-lea".into(),
        summary: String::new(),
        description: String::new(),
        categories: Vec::new(),
        tags: Vec::new(),
        badges: Vec::new(),
        license: String::new(),
        homepage: String::new(),
        repository: None,
        version: "1.0.0".into(),
        size_mb: None,
        installer_type: String::new(),
        self_updating: false,
        no_admin_required: true,
        sources: PackageSources {
            winget: Some("Ray-lea.Argus".into()),
            scoop: None,
            choco: None,
            github_repo: Some("Ray-lea/Argus".into()),
            portable_available: false,
            ..Default::default()
        },
        media: AppMedia::default(),
        is_curated: true,
        popularity_score: 0,
        updated_at: None,
    };

    let resolved = resolve_install_source_with_settings(&settings, &app, false).unwrap();
    assert_eq!(
        resolved,
        (PackageSourceKind::GitHub, "Ray-lea/Argus".into())
    );

    let fallback =
        fallback_install_source_with_settings(&settings, &app, PackageSourceKind::GitHub).unwrap();
    assert_eq!(
        fallback,
        (PackageSourceKind::Winget, "Ray-lea.Argus".into())
    );

    let merged =
        saved_options_from_settings(&settings, &app, "Ray-lea/Argus").expect("merged options");
    assert_eq!(merged.preferred_source, Some(PackageSourceKind::GitHub));
    assert!(merged.prefer_portable);
}

#[test]
fn browse_install_filter_respects_mode_and_setting() {
    let make_app = |slug: &str, winget_id: &str| CatalogApp {
        slug: slug.into(),
        name: slug.into(),
        publisher: "Test".into(),
        summary: String::new(),
        description: String::new(),
        categories: vec![],
        tags: vec![],
        badges: vec![],
        license: String::new(),
        homepage: String::new(),
        repository: None,
        version: "1.0.0".into(),
        size_mb: None,
        installer_type: String::new(),
        self_updating: false,
        no_admin_required: false,
        sources: PackageSources {
            winget: Some(winget_id.into()),
            scoop: None,
            choco: None,
            github_repo: None,
            portable_available: false,
            ..Default::default()
        },
        media: AppMedia::default(),
        is_curated: true,
        popularity_score: 0,
        updated_at: None,
    };
    let installed = vec![InstalledApp {
        id: "Vendor.One".into(),
        name: "One".into(),
        publisher: "Vendor".into(),
        installed_version: "1.0.0".into(),
        available_version: None,
        source: PackageSourceKind::Winget,
        update_source: None,
        winget_id: Some("Vendor.One".into()),
        catalog_slug: Some("app-one".into()),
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
    }];
    let sample = vec![
        make_app("app-one", "Vendor.One"),
        make_app("app-two", "Vendor.Two"),
    ];

    let mut all_shown = sample.clone();
    apply_browse_install_filter(&mut all_shown, &installed, BrowseInstallFilter::All, true);
    assert_eq!(all_shown.len(), 2);

    let mut default_hidden = sample.clone();
    apply_browse_install_filter(
        &mut default_hidden,
        &installed,
        BrowseInstallFilter::All,
        false,
    );
    assert_eq!(
        default_hidden
            .iter()
            .map(|a| a.slug.as_str())
            .collect::<Vec<_>>(),
        vec!["app-two"]
    );

    let mut only_installed = sample.clone();
    apply_browse_install_filter(
        &mut only_installed,
        &installed,
        BrowseInstallFilter::Installed,
        false,
    );
    assert_eq!(
        only_installed
            .iter()
            .map(|a| a.slug.as_str())
            .collect::<Vec<_>>(),
        vec!["app-one"]
    );

    let mut only_not_installed = sample;
    apply_browse_install_filter(
        &mut only_not_installed,
        &installed,
        BrowseInstallFilter::NotInstalled,
        true,
    );
    assert_eq!(
        only_not_installed
            .iter()
            .map(|a| a.slug.as_str())
            .collect::<Vec<_>>(),
        vec!["app-two"]
    );
}

#[test]
fn diagnostic_summary_redacts_secrets_and_username() {
    let raw = "Error at C:\\Users\\alice_dev\\AppData\\Local\\Altair via https://bob:s3cr3t@proxy.corp:8080/ --token=abc";
    let redacted = redact_diagnostic_text(raw);
    assert!(!redacted.contains("alice_dev"));
    assert!(!redacted.contains("s3cr3t"));
    assert!(redacted.contains("C:\\Users\\<user>"));
    assert!(redacted.contains("https://<redacted>@proxy.corp:8080/"));
}

#[test]
fn live_npm_results_respect_favorite_filters_and_order() {
    let (root, mut state) = bootstrap_isolated_state("live_favorites");
    let package = |name: &str| {
        npm_hit_to_catalog_app(altair_pm::NpmPackageHit {
            name: name.into(),
            version: "1.0.0".into(),
            description: String::new(),
            publisher: String::new(),
            homepage: None,
        })
    };
    state.browse_source = Some(PackageSourceKind::Npm);
    state.live_dev_tool_results = vec![package("alpha"), package("beta"), package("gamma")];
    let key = catalog_favorite_key(&state.live_dev_tool_results[1]);
    state.favorite_keys.insert(key);
    state.favorites_first = true;
    state.refresh_browse_results();
    let names = state
        .browse_results
        .iter()
        .map(|app| app.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["beta", "alpha", "gamma"]);

    state.browse_favorites_only = true;
    state.refresh_browse_results();
    assert_eq!(state.browse_results.len(), 1);
    assert_eq!(state.browse_results[0].name, "beta");
    state.favorite_keys.clear();
    state.refresh_browse_results();
    assert!(state.browse_results.is_empty());
    drop(state);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn clearing_browse_filters_exits_favorites_without_changing_query_or_sort() {
    let (root, mut state) = bootstrap_isolated_state("clear_favorites");
    state.search_text = "vlc".into();
    state.favorites_first = true;
    state.browse_favorites_only = true;
    state.favorite_keys.clear();
    state.refresh_browse_results();
    assert!(state.browse_results.is_empty());

    state.clear_browse_filters();
    state.refresh_browse_results();
    assert!(!state.browse_favorites_only);
    assert!(state.favorites_first);
    assert_eq!(state.search_text, "vlc");
    assert!(state.browse_results.iter().any(|app| app.slug == "vlc"));
    drop(state);
    let _ = std::fs::remove_dir_all(&root);
}

fn bootstrap_isolated_state(label: &str) -> (std::path::PathBuf, AltairState) {
    static NEXT_TEST_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let seq = NEXT_TEST_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "altair_state_test_{label}_{}_{seq}_{nanos}",
        std::process::id()
    ));
    let paths = AppPaths::from_root(&root).expect("isolated test paths");
    let mut state = AltairState::bootstrap_with_paths(paths).expect("isolated bootstrap");
    let fixture_app = |slug: &str, name: &str, winget: &str, github: Option<&str>| CatalogApp {
        slug: slug.into(),
        name: name.into(),
        publisher: "Fixture".into(),
        summary: format!("{name} test fixture"),
        description: format!("{name} test fixture description"),
        categories: vec!["utilities".into()],
        tags: vec![slug.into()],
        badges: vec![altair_core::BadgeKind::Foss],
        license: "MIT".into(),
        homepage: "https://example.com".into(),
        repository: None,
        version: "1.0.0".into(),
        size_mb: Some(10.0),
        installer_type: "exe".into(),
        self_updating: false,
        no_admin_required: true,
        popularity_score: 50,
        sources: altair_core::PackageSources {
            winget: Some(winget.into()),
            github_repo: github.map(str::to_string),
            ..Default::default()
        },
        media: altair_core::AppMedia::default(),
        is_curated: true,
        updated_at: None,
    };
    let fixtures = vec![
        fixture_app("vlc", "VLC Media Player", "VideoLAN.VLC", None),
        fixture_app("blender", "Blender", "BlenderFoundation.Blender", None),
        fixture_app(
            "altair",
            "Altair App Store",
            "dcryptoniun.AltairAppStore",
            Some("dcryptoniun/AltairAppStore"),
        ),
    ];
    if let Ok(mut db) = state.db.lock() {
        db.upsert_curated(&fixtures, &[])
            .expect("seed fixture catalog");
    }
    state.curated_apps = fixtures;
    state.refresh_browse_results();
    (root, state)
}

#[test]
fn custom_github_link_and_altair_promote_from_unmanaged() {
    let (root, mut state) = bootstrap_isolated_state("custom_gh");
    state.installed = vec![
        InstalledApp {
            id: "arp::altair app store".into(),
            name: "Altair App Store".into(),
            publisher: String::new(),
            installed_version: "0.5.9".into(),
            available_version: None,
            source: PackageSourceKind::Unknown,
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
        },
        InstalledApp {
            id: "arp::customtool".into(),
            name: "Custom Tool".into(),
            publisher: "Org".into(),
            installed_version: "1.0.0".into(),
            available_version: None,
            source: PackageSourceKind::Unknown,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: None,
            uninstall_command: Some("\"C:\\CustomTool\\unins000.exe\"".into()),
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
        },
    ];
    state.settings.custom_github_repos.clear();
    state.sync_installed_flags();
    assert_eq!(state.installed[0].source, PackageSourceKind::GitHub);
    assert!(state.installed[0].is_self_updating);
    assert_eq!(state.installed[1].source, PackageSourceKind::Unknown);

    state
        .settings
        .set_custom_github_repo("arp::customtool", Some("owner/customtool"))
        .unwrap();
    state.sync_installed_flags();
    assert_eq!(state.installed[1].source, PackageSourceKind::GitHub);

    state
        .settings
        .set_custom_github_repo("arp::customtool", None)
        .unwrap();
    state.sync_installed_flags();
    assert_eq!(state.installed[1].source, PackageSourceKind::Unknown);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sync_installed_flags_refreshes_browse_and_matches_msstore_entries() {
    let (root, mut state) = bootstrap_isolated_state("msstore_browse");
    state.installed.clear();
    state.search_text.clear();
    state.settings.show_installed_on_browse = false;
    state.settings.show_installed_on_discover = false;
    state.browse_category = None;
    state.browse_source = None;
    state.browse_install_filter = BrowseInstallFilter::All;
    state.refresh_browse_results();

    let vlc_app = state
        .browse_results
        .iter()
        .find(|a| a.slug == "vlc")
        .expect("vlc present before install")
        .clone();
    assert!(state.browse_results.iter().any(|a| a.slug == "blender"));

    state.installed = vec![InstalledApp {
        id: "9NBLGGH4NNS1".into(),
        name: vlc_app.name.clone(),
        publisher: vlc_app.publisher.clone(),
        installed_version: vlc_app.version.clone(),
        available_version: None,
        source: PackageSourceKind::MsStore,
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
    }];
    state.sync_installed_flags();

    assert!(state.find_installed_for_app(&vlc_app).is_some());
    assert!(!state.browse_results.iter().any(|a| a.slug == "vlc"));
    assert!(state.browse_results.iter().any(|a| a.slug == "blender"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn settings_tab_order_places_backup_before_shortcuts() {
    let tabs = SettingsTab::all();
    assert_eq!(
        tabs,
        [
            SettingsTab::General,
            SettingsTab::Appearance,
            SettingsTab::UpdatesGuards,
            SettingsTab::PackagesHooks,
            SettingsTab::LogsQueue,
            SettingsTab::Backup,
            SettingsTab::Shortcuts,
        ]
    );
}

#[test]
fn queue_concurrency_gate_enforces_limit_pause_and_dynamic_resize() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let gate = QueueConcurrencyGate::new(1);
        let paused = std::sync::atomic::AtomicBool::new(false);
        let cancel = std::sync::atomic::AtomicBool::new(false);

        let p1 = gate
            .acquire_with_flags(&paused, Some(&cancel))
            .await
            .expect("first permit acquired");
        assert_eq!(gate.active(), 1);
        assert_eq!(gate.limit(), 1);

        // Second acquire must wait while limit is 1.
        let gate_clone = std::sync::Arc::clone(&gate);
        let paused_false = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let p_flag = std::sync::Arc::clone(&paused_false);
        let wait_fut =
            tokio::spawn(async move { gate_clone.acquire_with_flags(&p_flag, None).await });
        tokio::time::sleep(Duration::from_millis(40)).await;
        assert!(!wait_fut.is_finished());

        // Increasing limit dynamically wakes the waiter without replacing the gate.
        gate.set_limit(2);
        let p2 = tokio::time::timeout(Duration::from_millis(500), wait_fut)
            .await
            .expect("waiter should wake after limit increase")
            .unwrap()
            .expect("second permit acquired");
        assert_eq!(gate.active(), 2);

        drop(p1);
        drop(p2);
        assert_eq!(gate.active(), 0);

        // Cancelled task returns None immediately even when paused.
        paused.store(true, std::sync::atomic::Ordering::Relaxed);
        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(
            gate.acquire_with_flags(&paused, Some(&cancel))
                .await
                .is_none()
        );
    });
}

#[test]
fn active_task_matching_covers_dual_source_and_cross_kind_duplicates() {
    let (root, mut state) = bootstrap_isolated_state("active_match");

    let inst = InstalledApp {
        id: "Ray-lea.Argus".into(),
        name: "Argus".into(),
        publisher: "Ray-lea".into(),
        installed_version: "1.0.0".into(),
        available_version: Some("1.1.0".into()),
        source: PackageSourceKind::Winget,
        update_source: Some(PackageSourceKind::GitHub),
        winget_id: Some("Ray-lea.Argus".into()),
        catalog_slug: Some("argus".into()),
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

    state.push_task(
        Some("argus".into()),
        "Argus".into(),
        "Ray-lea/Argus".into(),
        PackageSourceKind::GitHub,
        QueueTaskKind::Update,
        Some("1.0.0".into()),
    );

    assert!(state.active_task_for_installed(&inst).is_some());
    assert!(
        state
            .active_task_for_package(Some("argus"), "Ray-lea.Argus", PackageSourceKind::Winget)
            .is_some()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn failed_provider_and_registry_diagnostics_report_scan_failed() {
    let part = crate::app::sync_tasks::failed_provider_partition(
        PackageSourceKind::Bun,
        "12:00:00",
        "Bun scan task failed: task panicked".to_string(),
    );
    assert_eq!(
        part.diagnostic.inventory_state,
        altair_pm::ProviderHealthState::ScanFailed
    );
    assert_eq!(
        part.diagnostic.update_state,
        altair_pm::ProviderHealthState::ScanFailed
    );
    assert!(part.installed.is_empty());

    let reg = crate::app::sync_tasks::registry_diagnostic_entry(
        42,
        "12:00:00",
        Some("Windows Registry scan panicked".to_string()),
    );
    assert_eq!(
        reg.inventory_state,
        altair_pm::ProviderHealthState::ScanFailed
    );
    assert_eq!(reg.inventory_count, 42);
}

#[test]
fn active_update_tasks_hide_items_from_updates_and_reappear_on_failure_or_cancel() {
    let (root, mut state) = bootstrap_isolated_state("updates_hide_active");
    state.installed = vec![InstalledApp {
        id: "Git.Git".into(),
        name: "Git".into(),
        publisher: "The Git Development Community".into(),
        installed_version: "2.46.0".into(),
        available_version: Some("2.47.0".into()),
        source: PackageSourceKind::Winget,
        update_source: None,
        winget_id: Some("Git.Git".into()),
        catalog_slug: Some("git".into()),
        install_location: None,
        uninstall_command: None,
        quiet_uninstall_command: None,
        registry_key_path: None,
        bundle_provider_key: None,
        windows_installer: false,
        no_remove: false,
        is_update: false,
        is_64bit: None,
        install_scope: Some(altair_core::InstallScope::Machine),
        is_pinned: false,
        is_ignored: false,
        is_self_updating: false,
        estimated_size_kb: None,
        install_date: None,
    }];
    state.selected_update_ids.insert("Git.Git".into());
    assert_eq!(state.actionable_updates_count(), 1);

    let tid = state.push_task(
        Some("git".into()),
        "Git".into(),
        "Git.Git".into(),
        PackageSourceKind::Winget,
        QueueTaskKind::Update,
        Some("2.46.0".into()),
    );
    assert!(
        !state.selected_update_ids.contains("Git.Git"),
        "queueing an update must clear its stale Updates selection"
    );
    assert_eq!(
        state.actionable_updates_count(),
        0,
        "actively queued/updating app must be hidden from Updates"
    );

    if let Some(task) = state.queue.iter_mut().find(|t| t.id == tid) {
        task.status = altair_core::QueueTaskStatus::Failed;
    }
    assert_eq!(
        state.actionable_updates_count(),
        1,
        "failed update should reappear in Updates for retry"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn altair_self_update_active_or_deferred_hides_from_updates() {
    let (root, mut state) = bootstrap_isolated_state("altair_self_hide");
    state.installed = vec![InstalledApp {
        id: "Mayank.Altair".into(),
        name: "Altair App Store".into(),
        publisher: "dcryptoniun".into(),
        installed_version: "0.6.1".into(),
        available_version: Some("0.6.2".into()),
        source: PackageSourceKind::GitHub,
        update_source: Some(PackageSourceKind::GitHub),
        winget_id: Some("Mayank.Altair".into()),
        catalog_slug: Some("altair".into()),
        install_location: None,
        uninstall_command: None,
        quiet_uninstall_command: None,
        registry_key_path: None,
        bundle_provider_key: None,
        windows_installer: false,
        no_remove: false,
        is_update: false,
        is_64bit: None,
        install_scope: Some(altair_core::InstallScope::User),
        is_pinned: false,
        is_ignored: false,
        is_self_updating: false,
        estimated_size_kb: None,
        install_date: None,
    }];
    assert_eq!(state.actionable_updates_count(), 1);

    state.pending_self_update_after_queue = true;
    assert_eq!(state.actionable_updates_count(), 0);

    state.pending_self_update_after_queue = false;
    state.self_update = SelfUpdateStatus::Downloading {
        release: altair_pm::SelfUpdateRelease {
            version: "0.6.2".into(),
            tag_name: "v0.6.2".into(),
            notes: String::new(),
            html_url: String::new(),
            asset_name: String::new(),
            download_url: String::new(),
            asset_size: 0,
            expected_sha256: None,
        },
        percent: 25.0,
    };
    assert_eq!(state.actionable_updates_count(), 0);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn empty_icons_and_directories_do_not_block_refetch() {
    let (root, state) = bootstrap_isolated_state("cache_entries");
    let icons = root.join("sample-icons");
    std::fs::create_dir_all(icons.join("folder.png")).unwrap();
    std::fs::write(icons.join("empty.png"), []).unwrap();
    std::fs::write(icons.join("existing.png"), [1; 128]).unwrap();
    std::fs::write(icons.join("folder.png/nested"), [2; 32]).unwrap();
    assert_eq!(crate::media::dir_size_bytes(&icons), 160);
    assert_eq!(crate::media::dir_size_bytes(&root.join("missing")), 0);
    let found = load_cached_icon_paths(&icons);
    assert_eq!(found.len(), 1);
    assert!(found.contains_key("existing"));
    let shots = root.join("sample-shots");
    let dir = shots.join("demo");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, size) in [("b", 4097), ("a", 4096), ("short", 4095)] {
        std::fs::write(dir.join(name), vec![0; size]).unwrap();
    }
    assert_eq!(
        load_cached_screenshots(&shots)["demo"],
        vec![dir.join("a"), dir.join("b")]
    );
    drop(state);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn failed_catalog_refresh_discards_stale_results_and_recovers() {
    let (root, mut state) = bootstrap_isolated_state("browse_catalog_failure");
    state.search_text = "vlc".into();
    state.refresh_browse_results();
    assert!(state.browse_results.iter().any(|app| app.slug == "vlc"));

    let db = state.db.clone();
    let worker = std::thread::spawn(move || {
        let _guard = db.lock().unwrap();
        panic!("simulate catalog worker failure");
    });
    assert!(worker.join().is_err());
    state.search_text = "blender".into();
    state.refresh_browse_results();
    assert!(state.browse_catalog_failed);
    assert!(state.browse_results.is_empty());

    state.db.clear_poison();
    state.refresh_browse_results();
    assert!(!state.browse_catalog_failed);
    assert!(state.browse_results.iter().any(|app| app.slug == "blender"));
    drop(state);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn browse_defers_a_busy_index_and_uses_the_latest_search() {
    let (root, mut state) = bootstrap_isolated_state("busy_index");
    state.syncing_index = true;
    let db = state.db.clone();
    let (locked, ready) = std::sync::mpsc::channel();
    let (resume, wait) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _guard = db.lock().unwrap();
        locked.send(()).unwrap();
        wait.recv_timeout(Duration::from_secs(5)).is_ok()
    });
    ready.recv().unwrap();
    state.search_text = "vlc".into();
    state.refresh_browse_results();
    let _ = resume.send(());
    assert!(worker.join().unwrap(), "Browse waited for the index lock");
    assert!(!state.browse_catalog_failed);
    assert!(state.browse_results.is_empty());

    state.syncing_index = false;
    state.search_text = "blender".into();
    state.refresh_browse_results();
    assert!(state.browse_results.iter().any(|app| app.slug == "blender"));
    drop(state);
    let _ = std::fs::remove_dir_all(&root);
}
