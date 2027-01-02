use altair_catalog::CatalogDb;
use altair_core::{
    AltairSettings, AppPaths, CatalogApp, CatalogSort, FluentValue, InstalledApp, Localizer,
    PackageSourceKind, QueueTask, QueueTaskKind, QueueTaskStatus, StarterPack, installed_aliases,
    load_audit_entries, load_custom_packs,
};
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod favorites;
mod matching;
mod types;
pub use favorites::*;
pub use matching::*;
pub use types::*;

impl AltairState {
    /// Initializes persistent paths, settings, SQLite catalog, and Tokio runtime.
    pub fn bootstrap() -> anyhow::Result<Self> {
        Self::bootstrap_with_paths(AppPaths::resolve()?)
    }

    /// Initializes state using an explicit `AppPaths` root (used by tests to avoid shared AppData locks).
    pub(crate) fn bootstrap_with_paths(paths: AppPaths) -> anyhow::Result<Self> {
        let outcome = AltairSettings::load_with_recovery(&paths.config_path());
        let mut settings = outcome.settings;
        let debloat_create_restore_point = settings.debloat_create_restore_point;
        let settings_recovery_warning = outcome.recovery_warning;
        let db = CatalogDb::open(&paths.catalog_db_path())?;

        let curated_apps = db.query(&altair_core::CatalogQuery {
            limit: 5000,
            ..Default::default()
        })?;
        let taxonomy = db.load_taxonomy().unwrap_or_default();
        let starter_packs = db.starter_packs()?;
        let custom_packs = load_custom_packs(&paths.packs_dir());
        let icon_paths = load_cached_icon_paths(&paths.icons_cache_dir());
        let cached_screenshots = load_cached_screenshots(&paths.screenshots_cache_dir());
        let category_counts = db.category_counts(&taxonomy)?;
        let catalog_stats = db.stats()?;
        let footprint_cache = db.load_all_footprints().unwrap_or_default();
        let github_token_configured = altair_pm::has_github_token();
        let backup_gist_token_configured = altair_pm::has_backup_gist_token();
        let mut themes = crate::theme_loader::load_all_themes_with_local(
            &paths.themes_dir(),
            &paths.local_custom_theme_path(),
        );
        // Preserve existing user accent overrides from pre-lock releases by migrating
        // them cleanly into the device-local `Custom` theme on first launch.
        let mut settings_save_error: Option<String> = None;
        if !altair_core::is_custom_local_theme(&settings.theme_name)
            && (settings.custom_accent_hex.is_some() || settings.sync_windows_accent)
        {
            let base = crate::theme_loader::find_theme(&themes, &settings.theme_name).clone();
            let mut forked = base.fork_to_local_custom();
            forked.backdrop = settings.backdrop;
            if let Err(err) = forked.save_atomic(&paths.local_custom_theme_path()) {
                tracing::warn!(
                    "Failed to save migrated local custom theme to {}: {err}",
                    paths.local_custom_theme_path().display()
                );
            }
            if let Some(slot) = themes
                .iter_mut()
                .find(|t| altair_core::is_custom_local_theme(&t.name))
            {
                *slot = forked;
            } else {
                themes.push(forked);
            }
            settings.theme_name = altair_core::CUSTOM_LOCAL_THEME_NAME.to_string();
            if let Err(err) = settings.save(&paths.config_path()) {
                let msg = format!(
                    "Could not save settings to {}: {err}",
                    paths.config_path().display()
                );
                tracing::error!("{msg}");
                settings_save_error = Some(msg);
            }
        }
        let queue_gate = QueueConcurrencyGate::new(settings.max_parallel_downloads);

        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(4)
                .build()?,
        );

        let http = build_http_client(settings.proxy_url.as_deref());

        // Instant startup inventory from Windows Registry ARP + AltairPortable before WinGet finishes
        let reg_apps = altair_pm::scan_registry_installed_apps();
        let portable_gh = altair_pm::scan_portable_github_apps();
        let registry_github_hints = altair_pm::scan_registry_github_hints();
        let initial_installed =
            altair_pm::merge_installed_inventory(portable_gh, Vec::new(), reg_apps, &curated_apps);

        let sidebar_collapsed = settings.sidebar_collapsed;
        let browse_raw_sources = settings.raw_search_all_sources;
        let guard_status = altair_pm::evaluate_guards(&settings);
        let running_processes = altair_pm::running_process_names();
        let running_app_keys =
            Self::compute_running_app_keys(&initial_installed, &running_processes);
        let audit_logs = altair_core::prune_audit_log_by_age(
            &paths.audit_log_path(),
            settings.audit_log_retention_days,
        )
        .unwrap_or_else(|_| load_audit_entries(&paths.audit_log_path()));
        let next_audit_id = audit_logs.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        let os_locale = altair_pm::system_locale_tag();
        let localizer = Localizer::new(
            settings.language.as_deref(),
            os_locale.as_deref(),
            Some(&paths.locales_dir()),
        );

        let terminal_drawer_open = settings.always_show_queue_terminal;
        let queue_history = load_queue_history(&paths.queue_history_path());
        let onboarding_open = !settings.onboarding_completed;
        let discover_refresh_seed = Utc::now().timestamp_millis().max(1) as u64;

        let mut state = Self {
            paths,
            settings,
            os_locale,
            localizer,
            db: Arc::new(Mutex::new(db)),
            themes,
            runtime,
            http,
            screen: Screen::Discover,
            previous_screen: Screen::Discover,
            sidebar_collapsed,
            search_text: String::new(),
            spotlight_index: 0,
            spotlight_paused: false,
            spotlight_manual_interaction_at: None,
            spotlight_slide_dir: 1,
            spotlight_anim_gen: 0,
            active_pack_preview_slug: None,
            pack_preview_selected: HashSet::new(),
            shortcut_overlay_active: false,
            donation_banner_dismissed_session: false,
            command_palette_open: false,
            onboarding_open,
            onboarding_step: 0,
            terminal_drawer_open,
            terminal_task_filter: None,
            queue_filter: QueueFilter::All,
            discover_refresh_seed,
            browse_category: None,
            filter_foss: false,
            filter_portable: false,
            filter_no_admin: false,
            filter_verified: false,
            filter_no_telemetry: false,
            filter_self_updating: false,
            browse_install_filter: BrowseInstallFilter::All,
            browse_favorites_only: false,
            favorites_first: false,
            discover_favorites_collapsed: false,
            browse_source: None,
            browse_sort: CatalogSort::Popular,
            browse_raw_sources,
            update_provider_filter: None,
            update_scope_filter: SourceScopeFilter::All,
            update_elevation_filter: UpdateElevationFilter::All,
            update_sort_mode: UpdateSortMode::Priority,
            updates_filter_text: String::new(),
            detail_tab: AppDetailTab::Overview,
            release_notes: HashMap::new(),
            release_notes_errors: HashMap::new(),
            release_sha256: HashMap::new(),
            loading_release: None,
            available_versions: HashMap::new(),
            loading_versions: None,
            github_versions: HashMap::new(),
            loading_github_versions: None,
            detail_options_open: false,
            detail_versions_show_all: false,
            selected_install_version: None,
            expanded_update_notes: HashSet::new(),
            update_release_notes: HashMap::new(),
            loading_update_notes: None,
            installer_host_changes: HashMap::new(),
            detected_installer_hosts: HashMap::new(),
            checked_host_versions: HashMap::new(),
            lightbox_media: None,
            browse_results: curated_apps.clone(),
            browse_catalog_failed: false,
            browse_filter_seq: 0,
            taxonomy,
            curated_apps,
            discover_rails_cache: DiscoverRailsCache::default(),
            starter_packs,
            custom_packs,
            imported_pack_preview: None,
            pack_builder_open: false,
            pack_picker_show_all: false,
            pack_draft_id: None,
            pack_draft_apps: Vec::new(),
            pack_builder_query: String::new(),
            gist_loading: false,
            icon_paths,
            prefetching_icons: false,
            failed_icon_slugs: HashSet::new(),
            cached_screenshots,
            loading_screenshots: None,
            fetched_descriptions: HashMap::new(),
            readme_descriptions: HashMap::new(),
            discovered_github_repos: HashMap::new(),
            loading_descriptions: HashSet::new(),
            category_counts,
            catalog_stats,
            installed: initial_installed,
            updates: Vec::new(),
            scan_report: altair_pm::InventoryScanReport::default(),
            provider_partitions: HashMap::new(),
            retrying_provider: None,
            inventory_scan_gen: 0,
            checking_all_github_repos: false,
            github_token_configured,
            backup_gist_token_configured,
            github_rate_limit_info: None,
            pending_update_plan: None,
            guard_status,
            offline_override: false,
            running_processes,
            running_app_keys,
            startup_apps: Vec::new(),
            startup_filter: StartupFilter::All,
            startup_sort: StartupSortMode::Name,
            startup_sort_desc: false,
            startup_show_hidden: false,
            loading_startup_apps: false,
            confirm_delete_startup: None,
            confirm_delete_startup_batch: None,
            auto_update_startup_done: false,
            last_auto_check_at: None,
            library_filter: LibraryFilter::All,
            library_scope_filter: SourceScopeFilter::All,
            library_drive_filter: None,
            library_folders_panel_open: false,
            library_external_panel_open: false,
            external_source_selected: altair_pm::ExternalReleaseSource::GitLab,
            external_busy_ids: HashSet::new(),
            external_adding: false,
            detected_drives: altair_pm::list_available_drives(),
            drive_scan_summary: None,
            library_show_all: false,
            library_show_uninstalled_favorites: true,
            favorite_keys: HashSet::new(),
            ignore_list_filter: IgnoreListFilter::All,
            updates_health_expanded: false,
            expanded_queue_errors: HashSet::new(),
            duplicate_groups: Vec::new(),
            duplicate_preserve_appdata: true,
            dismissed_duplicate_groups: HashSet::new(),
            selected_library_ids: HashSet::new(),
            selected_catalog_slugs: HashSet::new(),
            selected_update_ids: HashSet::new(),
            selected_startup_ids: HashSet::new(),
            scanning_inventory: false,
            pending_inventory_refresh: None,
            recently_completed_updates: HashMap::new(),
            syncing_index: false,
            repairing_winget_sources: false,
            syncing_winget_pins: false,
            running_conflict_prompt: None,
            searching_winget: false,
            live_winget_query: String::new(),
            live_winget_results: Vec::new(),
            live_search_generation: Arc::default(),
            searching_github: false,
            live_github_query: String::new(),
            live_github_results: Vec::new(),
            live_github_error: None,
            github_search_generation: Arc::default(),
            searching_dev_tools: false,
            live_dev_tool_query: String::new(),
            live_dev_tool_results: Vec::new(),
            live_dev_tool_error: None,
            dev_tool_search_generation: Arc::default(),
            registry_github_hints,
            github_repo_statuses: HashMap::new(),
            checking_github_repo: None,
            support_faq_expanded: None,
            last_refresh_at: None,
            capturing_shortcut: None,
            settings_tab: SettingsTab::General,
            settings_search_query: String::new(),
            show_all_runtime_paths: false,
            show_pat_setup_guide: !github_token_configured,
            cache_usage_bytes: None,
            testing_hook: false,
            hook_test_output: None,
            settings_recovery_warning,
            settings_save_error: Mutex::new(settings_save_error),
            dismissed_dep_banners: HashSet::new(),
            status_banner: None,
            next_banner_id: 1,
            cleanup_preview: None,
            uninstall_confirm_prompt: None,
            deep_cleanup_preview: None,
            show_risky_leftovers: false,
            interactive_fallback_queue: Vec::new(),
            uninstall_backup_sessions: Vec::new(),
            scanning_program_orphans: false,
            program_files_orphans: Vec::new(),
            program_files_orphans_open: false,
            restore_points_status: None,
            loading_restore_points: false,
            creating_restore_point: false,
            deleting_restore_point: None,
            confirm_delete_rp: None,
            debloat: DebloatUiState {
                create_restore_point: debloat_create_restore_point,
                ..Default::default()
            },
            cleaner: CleanerUiState::default(),
            library_sort: LibrarySort::NameAsc,
            footprint_cache,
            footprint_scanning: false,
            footprint_progress: (0, 0),
            footprint_drawer_app_id: None,
            footprint_cleaning_app_id: None,
            footprint_auto_started: false,
            audit_logs,
            next_audit_id,
            audit_filter: AuditLogFilter::All,
            audit_search: String::new(),
            logs_show_all: false,
            pm_dependencies: Vec::new(),
            checking_pm_deps: false,
            installing_pm_dep: None,
            cli_on_windows_path: false,
            cli_install_dir: String::new(),
            self_update: SelfUpdateStatus::Idle,
            pending_self_update_after_queue: false,
            remote_changelog: None,
            github_contributors: Vec::new(),
            loading_contributors: false,
            contributors_error: None,
            about_changelog_expanded: false,
            about_libraries_expanded: false,
            syncing_remote_catalog: false,
            backing_up_now: false,
            uploading_backup_gist: false,
            synthesized_detail_apps: HashMap::new(),
            screen_anim_gen: 1,
            os_reduced_motion: altair_pm::os_animations_disabled(),
            toasts: Vec::new(),
            next_toast_id: 1,
            queue: Vec::new(),
            queue_history,
            queue_history_expanded: false,
            next_task_id: 1,
            queue_paused: false,
            queue_gate,
            terminal_auto_scroll: true,
            terminal_active_only: false,
            terminal_errors_only: false,
            terminal_search_text: String::new(),
            terminal_scope_selected: false,
            terminal_resize_drag_start: None,
        };
        state.rebuild_favorite_keys();
        state.sync_installed_flags();
        state.refresh_github_rate_limit_info();
        Ok(state)
    }

    /// Translates `key` via the loaded Fluent localization bundle with automatic `en-US` fallback.
    pub fn t(&self, key: &str) -> String {
        self.localizer.t(key)
    }

    /// Translates `key` with named Fluent parameters (`{ $var }`).
    pub fn tf<'a>(&self, key: &str, args: &[(&'a str, FluentValue<'a>)]) -> String {
        self.localizer.tf(key, args)
    }

    /// Reloads embedded and external `.ftl` translations using the current language setting.
    pub fn reload_localizer(&mut self) {
        self.localizer = Localizer::new(
            self.settings.language.as_deref(),
            self.os_locale.as_deref(),
            Some(&self.paths.locales_dir()),
        );
    }

    pub fn active_locale_tag(&self) -> &str {
        self.localizer.active_tag()
    }

    pub fn localized_category_name(&self, slug: &str) -> String {
        self.taxonomy
            .localized_category_display(slug, self.active_locale_tag())
    }

    pub fn localized_category_short(&self, slug: &str) -> String {
        self.taxonomy
            .localized_category_short(slug, self.active_locale_tag())
    }

    pub fn localized_category_description(&self, slug: &str) -> String {
        self.taxonomy
            .localized_category_description(slug, self.active_locale_tag())
    }

    pub fn localized_pack_name(&self, pack: &StarterPack) -> String {
        self.taxonomy
            .localized_pack_name(pack, self.active_locale_tag())
    }

    pub fn localized_pack_tagline(&self, pack: &StarterPack) -> String {
        self.taxonomy
            .localized_pack_tagline(pack, self.active_locale_tag())
    }

    pub fn localized_pack_description(&self, pack: &StarterPack) -> String {
        self.taxonomy
            .localized_pack_description(pack, self.active_locale_tag())
    }

    pub fn category_icon(icon_name: &str) -> gpui_kit::assets::IconName {
        use gpui_kit::assets::IconName;
        match icon_name.trim().to_ascii_lowercase().as_str() {
            "globe" => IconName::Globe,
            "terminal" => IconName::Terminal,
            "play" => IconName::Play,
            "palette" => IconName::Palette,
            "file-text" => IconName::FileText,
            "wrench" => IconName::Wrench,
            "sparkles" => IconName::Sparkles,
            "cpu" => IconName::Cpu,
            "gamepad-2" => IconName::Gamepad2,
            "shield-check" => IconName::ShieldCheck,
            "message-square" => IconName::MessageSquare,
            "bot" => IconName::Bot,
            "cloud" => IconName::Cloud,
            "graduation-cap" => IconName::GraduationCap,
            "wallet" => IconName::Wallet,
            "gem" => IconName::Gem,
            _ => IconName::Folder,
        }
    }

    pub fn refresh_github_rate_limit_info(&mut self) {
        let st = altair_pm::last_github_rate_limit_status();
        self.github_token_configured = altair_pm::has_github_token();
        if let Some(auth_err) = st.last_auth_error.as_deref()
            && self.github_token_configured
        {
            self.github_rate_limit_info = Some(format!("PAT invalid ({auth_err})"));
            return;
        }
        let reset = st
            .reset_hint
            .as_deref()
            .map(|h| format!(" • {h}"))
            .unwrap_or_default();
        self.github_rate_limit_info = match (self.github_token_configured, st.remaining, st.limit) {
            (true, Some(rem), Some(lim)) if st.authenticated && lim > 60 => {
                Some(format!("{rem}/{lim} API calls left (PAT active{reset})"))
            }
            (true, _, _) => Some("PAT active — verifying 5,000/hr quota...".to_string()),
            (false, Some(rem), Some(lim)) if !st.authenticated => Some(format!(
                "{rem}/{lim} API calls left (unauthenticated{reset})"
            )),
            (false, _, _) => Some("Unauthenticated (60 req/hr max)".to_string()),
        };
    }

    pub fn clear_browse_filters(&mut self) {
        self.browse_category = None;
        self.browse_favorites_only = false;
        self.filter_foss = false;
        self.filter_portable = false;
        self.filter_no_admin = false;
        self.filter_verified = false;
        self.filter_no_telemetry = false;
        self.filter_self_updating = false;
        self.browse_install_filter = BrowseInstallFilter::All;
        self.browse_source = None;
    }

    /// Re-runs the SQLite FTS5 browse query with current filter state and merges live WinGet/dev-tool hits.
    pub fn refresh_browse_results(&mut self) {
        self.browse_catalog_failed = false;
        let trimmed = self.search_text.trim();
        let has_query = !trimmed.is_empty();
        if self
            .browse_source
            .is_some_and(|s| s.is_dev_tool() || s == PackageSourceKind::MsStore)
        {
            self.browse_results = self
                .live_dev_tool_results
                .iter()
                .filter(|app| {
                    dev_tool_source_and_id(app)
                        .is_some_and(|(src, _)| Some(src) == self.browse_source)
                })
                .filter(|app| !has_query || catalog_app_matches_query(app, trimmed))
                .cloned()
                .collect();
            self.finish_browse_refresh();
            return;
        }

        // Automatically include indexed non-curated WinGet packages during active search
        // unless the user explicitly filtered to another manager (e.g. Scoop/Choco/GitHub).
        let allow_winget_raw = matches!(self.browse_source, None | Some(PackageSourceKind::Winget));
        let include_raw = self.browse_raw_sources || (has_query && allow_winget_raw);

        let query = altair_core::CatalogQuery {
            text: self.search_text.clone(),
            category: self.browse_category.clone(),
            foss_only: self.filter_foss,
            portable_only: self.filter_portable,
            no_admin_only: self.filter_no_admin,
            verified_only: self.filter_verified,
            no_telemetry_only: self.filter_no_telemetry,
            self_updating_only: self.filter_self_updating,
            include_raw_sources: include_raw,
            source_filter: self.browse_source,
            sort: self.browse_sort,
            limit: 250,
            offset: 0,
        };
        // WinGet holds the catalog mutex during its import transaction.
        // Its completion callback replays the latest filters, even on failure.
        let result = if self.syncing_index {
            match self.db.try_lock() {
                Ok(guard) => guard.query(&query),
                Err(std::sync::TryLockError::WouldBlock) => Ok(Vec::new()),
                Err(std::sync::TryLockError::Poisoned(_)) => {
                    Err(anyhow::anyhow!("Catalog lock poisoned"))
                }
            }
        } else {
            self.db
                .lock()
                .map_err(|_| anyhow::anyhow!("Catalog lock poisoned"))
                .and_then(|guard| guard.query(&query))
        };
        self.browse_results = match result {
            Ok(rows) => rows,
            Err(error) => {
                tracing::warn!("Browse catalog query failed: {error}");
                self.browse_catalog_failed = true;
                Vec::new()
            }
        };

        if has_query
            && allow_winget_raw
            && self.browse_category.is_none()
            && !self.filter_foss
            && !self.filter_portable
            && !self.filter_no_admin
            && !self.filter_verified
            && !self.filter_no_telemetry
            && !self.filter_self_updating
        {
            let mut seen_wg: HashSet<String> = self
                .browse_results
                .iter()
                .filter_map(|a| a.sources.winget.as_deref().map(str::to_ascii_lowercase))
                .collect();
            for live in &self.live_winget_results {
                if !catalog_app_matches_query(live, trimmed) {
                    continue;
                }
                let wg_key = live
                    .sources
                    .winget
                    .as_deref()
                    .map(str::to_ascii_lowercase)
                    .unwrap_or_else(|| live.slug.clone());
                if seen_wg.insert(wg_key) {
                    self.browse_results.push(live.clone());
                }
            }
        }

        if has_query
            && matches!(self.browse_source, Some(PackageSourceKind::GitHub))
            && self.browse_category.is_none()
            && !self.filter_foss
            && !self.filter_portable
            && !self.filter_no_admin
            && !self.filter_verified
            && !self.filter_no_telemetry
            && !self.filter_self_updating
        {
            let mut seen_gh: HashSet<String> = self
                .browse_results
                .iter()
                .filter_map(|a| {
                    a.sources
                        .github_repo
                        .as_deref()
                        .map(str::to_ascii_lowercase)
                })
                .collect();
            for live in &self.live_github_results {
                if !catalog_app_matches_query(live, trimmed) {
                    continue;
                }
                let gh_key = live
                    .sources
                    .github_repo
                    .as_deref()
                    .map(str::to_ascii_lowercase)
                    .unwrap_or_else(|| live.slug.clone());
                if seen_gh.insert(gh_key) {
                    self.browse_results.push(live.clone());
                }
            }
        }

        self.finish_browse_refresh();
    }

    fn finish_browse_refresh(&mut self) {
        self.browse_filter_seq = self.browse_filter_seq.wrapping_add(1);
        apply_browse_install_filter(
            &mut self.browse_results,
            &self.installed,
            self.browse_install_filter,
            self.settings.show_installed_on_browse,
        );
        if self.browse_favorites_only {
            let fav_keys = &self.favorite_keys;
            self.browse_results.retain(|app| {
                !fav_keys.is_empty()
                    && catalog_favorite_aliases(app)
                        .iter()
                        .any(|a| fav_keys.contains(a))
            });
        } else if self.favorites_first && !self.favorite_keys.is_empty() {
            let fav_keys = &self.favorite_keys;
            self.browse_results.sort_by_key(|app| {
                let is_fav = catalog_favorite_aliases(app)
                    .iter()
                    .any(|a| fav_keys.contains(a));
                !is_fav
            });
        }
    }

    /// Recomputes cached Discover rail indices and O(1) curated installed/slug lookup maps.
    /// Uses single-pass O(I) HashMap indexes over `self.installed` instead of an O(C*I) scan
    /// so post-scan UI updates never stall the GPUI thread.
    pub fn refresh_discover_cache(&mut self) {
        let mut by_catalog_slug: HashMap<&str, usize> = HashMap::new();
        let mut by_dev_source_id: HashMap<(PackageSourceKind, String), usize> = HashMap::new();
        let mut by_scoop_id: HashMap<String, usize> = HashMap::new();
        let mut by_choco_id: HashMap<String, usize> = HashMap::new();
        let mut by_github_id: HashMap<String, usize> = HashMap::new();
        let mut by_winget_id: HashMap<String, usize> = HashMap::new();
        let mut by_msstore_id: HashMap<String, usize> = HashMap::new();
        let mut by_id_lower: HashMap<String, usize> = HashMap::new();
        let mut by_synthetic_slug: HashMap<String, usize> = HashMap::new();
        let mut by_norm_name: HashMap<String, usize> = HashMap::new();

        for (idx, inst) in self.installed.iter().enumerate() {
            if inst.source.is_dev_tool() {
                by_dev_source_id
                    .entry((inst.source, inst.id.to_ascii_lowercase()))
                    .or_insert(idx);
                continue;
            }
            if let Some(slug) = inst.catalog_slug.as_deref() {
                by_catalog_slug.entry(slug).or_insert(idx);
            }
            let id_lower = inst.id.to_ascii_lowercase();
            by_id_lower.entry(id_lower.clone()).or_insert(idx);
            by_synthetic_slug
                .entry(installed_synthetic_slug(inst))
                .or_insert(idx);
            match inst.source {
                PackageSourceKind::Scoop => {
                    by_scoop_id.entry(id_lower).or_insert(idx);
                }
                PackageSourceKind::Chocolatey => {
                    by_choco_id.entry(id_lower).or_insert(idx);
                }
                PackageSourceKind::GitHub => {
                    by_github_id.entry(id_lower).or_insert(idx);
                }
                PackageSourceKind::MsStore => {
                    by_msstore_id.entry(id_lower).or_insert(idx);
                    if let Some(iw) = inst.winget_id.as_deref() {
                        by_winget_id.entry(iw.to_ascii_lowercase()).or_insert(idx);
                    }
                }
                _ => {
                    if let Some(iw) = inst.winget_id.as_deref() {
                        by_winget_id.entry(iw.to_ascii_lowercase()).or_insert(idx);
                    }
                }
            }
            if inst.winget_id.is_none()
                || matches!(
                    inst.source,
                    PackageSourceKind::MsStore | PackageSourceKind::Unknown
                )
            {
                let norm = altair_pm::normalize_app_name(&inst.name);
                if norm.len() >= 3 {
                    by_norm_name.entry(norm).or_insert(idx);
                }
            }
        }

        let mut curated_by_slug = HashMap::with_capacity(self.curated_apps.len());
        let mut curated_installed_idx = Vec::with_capacity(self.curated_apps.len());
        for (ix, app) in self.curated_apps.iter().enumerate() {
            curated_by_slug.insert(app.slug.clone(), ix);
            let matched = if let Some((dev_src, dev_id)) = dev_tool_source_and_id(app) {
                by_dev_source_id
                    .get(&(dev_src, dev_id.to_ascii_lowercase()))
                    .copied()
            } else {
                let mut best: Option<usize> = None;
                let mut consider = |cand: Option<usize>| {
                    if let Some(c) = cand {
                        best = Some(best.map_or(c, |b| b.min(c)));
                    }
                };
                consider(by_catalog_slug.get(app.slug.as_str()).copied());
                consider(by_id_lower.get(&app.slug.to_ascii_lowercase()).copied());
                consider(by_synthetic_slug.get(&app.slug).copied());
                if let Some(wg) = app.sources.winget.as_deref() {
                    let wg_lower = wg.to_ascii_lowercase();
                    consider(by_winget_id.get(&wg_lower).copied());
                    consider(by_msstore_id.get(&wg_lower).copied());
                }
                if let Some(sc) = app.sources.scoop.as_deref() {
                    consider(by_scoop_id.get(&sc.to_ascii_lowercase()).copied());
                    if let Some(bare) = sc.rsplit('/').next() {
                        consider(by_scoop_id.get(&bare.to_ascii_lowercase()).copied());
                    }
                }
                if let Some(ch) = app.sources.choco.as_deref() {
                    consider(by_choco_id.get(&ch.to_ascii_lowercase()).copied());
                }
                if let Some(gh) = app.sources.github_repo.as_deref() {
                    consider(by_github_id.get(&gh.to_ascii_lowercase()).copied());
                }
                let app_norm = altair_pm::normalize_app_name(&app.name);
                if app_norm.len() >= 3 {
                    consider(by_norm_name.get(&app_norm).copied());
                }
                best
            };
            curated_installed_idx.push(matched);
        }

        let day_seed = crate::views::discover::daily_featured_seed();
        let promo_seed = day_seed ^ self.discover_refresh_seed;
        let daily_featured_indices =
            crate::views::discover::select_daily_featured_indices(&self.curated_apps, day_seed, 4);
        let hero_promo_indices = crate::views::discover::select_hero_promo_indices(
            &self.curated_apps,
            promo_seed,
            &daily_featured_indices,
            2,
        );
        let excluded_slugs: std::collections::HashSet<&str> = daily_featured_indices
            .iter()
            .chain(hero_promo_indices.iter())
            .filter_map(|&ix| self.curated_apps.get(ix).map(|a| a.slug.as_str()))
            .collect();
        let collections = crate::views::discover::select_discover_collections_excluding(
            &self.curated_apps,
            &self.taxonomy.discover_collections,
            self.settings.show_installed_on_discover,
            |app| {
                curated_by_slug
                    .get(&app.slug)
                    .and_then(|&ix| curated_installed_idx.get(ix).copied().flatten())
                    .is_some()
            },
            self.discover_refresh_seed,
            &excluded_slugs,
        )
        .into_iter()
        .map(|(col_id, refs)| {
            let indices = refs
                .into_iter()
                .filter_map(|a| curated_by_slug.get(&a.slug).copied())
                .collect();
            (col_id, indices)
        })
        .collect();

        self.discover_rails_cache = DiscoverRailsCache {
            collections,
            curated_installed_idx,
            curated_by_slug,
        };
    }

    /// Looks up a curated app by slug in O(1) via `discover_rails_cache`.
    pub fn curated_app_by_slug(&self, slug: &str) -> Option<&CatalogApp> {
        self.discover_rails_cache
            .curated_by_slug
            .get(slug)
            .and_then(|&ix| self.curated_apps.get(ix))
    }

    /// Looks up the installed entry matching `curated_apps[curated_idx]` in O(1).
    pub fn discover_installed_for_curated(&self, curated_idx: usize) -> Option<&InstalledApp> {
        self.discover_rails_cache
            .curated_installed_idx
            .get(curated_idx)
            .copied()
            .flatten()
            .and_then(|inst_ix| self.installed.get(inst_ix))
    }

    /// Resolves a `CatalogApp` by slug across curated, browse, live WinGet results,
    /// on-demand installed detail entries, and SQLite.
    pub fn resolve_catalog_app(&self, slug: &str) -> Option<CatalogApp> {
        self.curated_apps
            .iter()
            .find(|a| a.slug == slug)
            .cloned()
            .or_else(|| self.browse_results.iter().find(|a| a.slug == slug).cloned())
            .or_else(|| {
                self.live_winget_results
                    .iter()
                    .find(|a| a.slug == slug)
                    .cloned()
            })
            .or_else(|| {
                self.live_github_results
                    .iter()
                    .find(|a| a.slug == slug)
                    .cloned()
            })
            .or_else(|| self.synthesized_detail_apps.get(slug).cloned())
            .or_else(|| {
                self.db
                    .lock()
                    .ok()
                    .and_then(|db| db.get_by_slug(slug).ok().flatten())
            })
    }

    /// Returns an effective GitHub `owner/repo` for a catalog app (catalog source, discovered repo, or homepage URL).
    pub fn effective_github_repo_for(&self, app: &CatalogApp) -> Option<String> {
        app.sources
            .github_repo
            .clone()
            .or_else(|| self.discovered_github_repos.get(&app.slug).cloned())
            .or_else(|| altair_pm::extract_github_owner_repo(&app.homepage))
    }

    /// Returns an effective GitHub `owner/repo` linked to `inst` (user custom override, then catalog).
    pub fn custom_or_catalog_github_repo(&self, inst: &InstalledApp) -> Option<String> {
        let aliases = installed_aliases(inst);
        if let Some(custom) = self.settings.custom_github_repo_for_aliases(&aliases) {
            return Some(custom.to_string());
        }
        if inst.is_altair_app() {
            return Some(altair_pm::ALTAIR_GITHUB_REPO.to_string());
        }
        if inst.source == PackageSourceKind::GitHub
            && !inst.id.starts_with("arp::")
            && inst.id.contains('/')
        {
            return Some(inst.id.clone());
        }
        if let Some(slug) = &inst.catalog_slug
            && let Some(app) = self.curated_app_by_slug(slug)
            && let Some(repo) = &app.sources.github_repo
        {
            return Some(repo.clone());
        }
        None
    }

    /// Returns an ARP Registry URL hint (`github.com/owner/repo`) for an unmanaged installed app if present.
    pub fn suggested_github_hint_for(&self, inst: &InstalledApp) -> Option<&str> {
        let norm = altair_pm::normalize_app_name(&inst.name);
        self.registry_github_hints
            .get(&inst.id.to_ascii_lowercase())
            .or_else(|| self.registry_github_hints.get(&norm))
            .map(String::as_str)
    }

    /// Returns saved per-app overrides, merging `app.slug` (e.g. `preferred_source`)
    /// with overrides saved under `active_pkg_id`.
    pub fn saved_options_for_app(
        &self,
        app: &CatalogApp,
        active_pkg_id: &str,
    ) -> Option<altair_core::PackageInstallOptions> {
        saved_options_from_settings(&self.settings, app, active_pkg_id)
    }

    /// Resolves effective options for `active_pkg_id`, combining global defaults with
    /// both `app.slug` and `active_pkg_id` overrides.
    pub fn effective_options_for_app(
        &self,
        app: Option<&CatalogApp>,
        active_pkg_id: &str,
    ) -> altair_core::PackageInstallOptions {
        let mut eff = self.settings.effective_package_options(active_pkg_id);
        if let Some(slug_opts) = app.and_then(|c| self.settings.package_options_for(&c.slug))
            && eff.preferred_source.is_none()
        {
            eff.preferred_source = slug_opts.preferred_source;
        }
        eff
    }

    /// Resolves the active `(PackageSourceKind, package_id)` for installing `app`, honoring
    /// Scoop portable preference, per-app `preferred_source` overrides, enabled sources, and priority.
    pub fn resolve_install_source_for_app(
        &self,
        app: &CatalogApp,
        prefer_scoop: bool,
    ) -> Option<(PackageSourceKind, String)> {
        resolve_install_source_with_settings(&self.settings, app, prefer_scoop)
    }

    /// Returns the next enabled alternate `(PackageSourceKind, package_id)` for `app` if `failed_source` fails.
    pub fn fallback_install_source_for_app(
        &self,
        app: &CatalogApp,
        failed_source: PackageSourceKind,
    ) -> Option<(PackageSourceKind, String)> {
        fallback_install_source_with_settings(&self.settings, app, failed_source)
    }

    /// Resolves a curated/SQLite slug or registers a synthesized `CatalogApp` for any installed app
    /// so every Library & Updates row can open the full App Detail screen.
    pub fn register_installed_detail_app(&mut self, inst: &InstalledApp) -> String {
        if let Some(slug) = &inst.catalog_slug
            && self.resolve_catalog_app(slug).is_some()
        {
            return slug.clone();
        }
        let target_id = inst.effective_package_id();
        if let Some(curated) = self.curated_apps.iter().find(|a| {
            [
                a.sources.winget.as_deref(),
                a.sources.scoop.as_deref(),
                a.sources.choco.as_deref(),
            ]
            .into_iter()
            .flatten()
            .any(|cid| cid.eq_ignore_ascii_case(target_id))
        }) {
            return curated.slug.clone();
        }
        let mut synth = installed_app_to_catalog_app(inst);
        if let Some(repo) = self.custom_or_catalog_github_repo(inst) {
            synth.repository = Some(format!("https://github.com/{repo}"));
            synth.sources.github_repo = Some(repo.clone());
            if synth.summary.contains("Unmanaged") {
                synth.summary = format!("Tracked via GitHub Releases ({repo}).");
            }
            if !synth.badges.contains(&altair_core::BadgeKind::Verified) && inst.is_altair_app() {
                synth.badges.push(altair_core::BadgeKind::Verified);
            }
        }
        let slug = synth.slug.clone();
        self.synthesized_detail_apps.insert(slug.clone(), synth);
        slug
    }

    /// Effective reduced-motion check combining user preference and Windows OS animation setting.
    pub fn effective_reduced_motion(&self) -> bool {
        self.settings.reduced_motion
            || (self.settings.respect_os_reduced_motion && self.os_reduced_motion)
    }

    /// Returns top matching apps for the `Ctrl+K` Command Palette across curated and live results.
    pub fn matching_palette_apps(&self, raw_query: &str) -> Vec<&CatalogApp> {
        let trimmed = raw_query.trim();
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for app in self
            .curated_apps
            .iter()
            .chain(self.browse_results.iter())
            .chain(self.live_winget_results.iter())
        {
            if !seen.insert(app.slug.as_str()) {
                continue;
            }
            if trimmed.is_empty() || catalog_app_matches_query(app, trimmed) {
                out.push(app);
                if out.len() >= 7 {
                    break;
                }
            }
        }
        out
    }

    /// Finds an installed entry matching a `CatalogApp` by slug or WinGet ID.
    pub fn find_installed_for_app(&self, app: &CatalogApp) -> Option<&InstalledApp> {
        self.installed
            .iter()
            .find(|inst| catalog_app_matches_installed(app, inst))
    }

    /// Finds every installed entry matching `app` (supports side-by-side Scoop + WinGet installs).
    pub fn find_all_installed_for_app(&self, app: &CatalogApp) -> Vec<&InstalledApp> {
        self.installed
            .iter()
            .filter(|inst| catalog_app_matches_installed(app, inst))
            .collect()
    }

    /// Finds an installed entry matching a package ID (`effective_package_id`, `winget_id`, or `id`).
    pub fn find_installed_by_package_id(&self, pkg_id: &str) -> Option<&InstalledApp> {
        self.installed.iter().find(|inst| {
            inst.effective_package_id().eq_ignore_ascii_case(pkg_id)
                || inst.id.eq_ignore_ascii_case(pkg_id)
        })
    }

    /// Finds an installed entry matching a specific `(source, pkg_id)` pair.
    pub fn find_installed_by_source_and_id(
        &self,
        source: PackageSourceKind,
        pkg_id: &str,
    ) -> Option<&InstalledApp> {
        self.installed.iter().find(|inst| {
            inst.source == source
                && (inst.effective_package_id().eq_ignore_ascii_case(pkg_id)
                    || inst.id.eq_ignore_ascii_case(pkg_id))
        })
    }

    /// Total count of manually ignored packages and skipped specific versions.
    pub fn suppressed_updates_count(&self) -> usize {
        self.settings.ignored_packages.len() + self.settings.skipped_versions.len()
    }

    /// Count of installed self-updating apps that currently have a pending WinGet update
    /// hidden because `auto_ignore_self_updaters` is enabled.
    pub fn skipped_self_updaters_count(&self) -> usize {
        if !self.settings.auto_ignore_self_updaters {
            return 0;
        }
        self.installed
            .iter()
            .filter(|app| app.has_pending_update() && app.is_self_updating)
            .count()
    }

    /// Names + versions of self-updating apps whose pending update is currently hidden from `Updates`.
    pub fn skipped_self_updaters_summary(&self) -> Vec<String> {
        if !self.settings.auto_ignore_self_updaters {
            return Vec::new();
        }
        self.installed
            .iter()
            .filter(|app| app.has_pending_update() && app.is_self_updating)
            .map(|app| {
                let avail = app
                    .available_version
                    .as_deref()
                    .map(altair_core::normalize_display_version)
                    .filter(|v| !v.is_empty())
                    .map(|v| format!(" (v{v})"))
                    .unwrap_or_default();
                format!("{}{avail}", app.name)
            })
            .collect()
    }

    /// Returns any specifically skipped versions recorded for `pkg_id` (case-insensitive).
    pub fn skipped_versions_for_key(&self, pkg_id: &str) -> Vec<String> {
        self.settings
            .skipped_versions
            .iter()
            .filter(|(pkg, _)| pkg.eq_ignore_ascii_case(pkg_id))
            .map(|(_, ver)| ver.clone())
            .collect()
    }

    /// Finds an active queue task for a given catalog app across all configured package IDs.
    pub fn active_task_for_app(&self, app: &CatalogApp) -> Option<&QueueTask> {
        self.queue.iter().find(|t| {
            if !t.status.is_active() {
                return false;
            }
            if t.app_slug.as_deref() == Some(app.slug.as_str()) {
                return true;
            }
            let pid = t.package_id.as_str();
            [
                app.sources.winget.as_deref(),
                app.sources.scoop.as_deref(),
                app.sources.choco.as_deref(),
                app.sources.github_repo.as_deref(),
            ]
            .into_iter()
            .flatten()
            .any(|candidate| candidate.eq_ignore_ascii_case(pid))
        })
    }

    /// Finds an active queue task for an installed application row (matching native and dual-source tasks).
    pub fn active_task_for_installed(&self, inst: &InstalledApp) -> Option<&QueueTask> {
        let eff_id = inst.effective_package_id();
        let eff_upd_src = inst.effective_update_source();
        let linked_gh = self.custom_or_catalog_github_repo(inst);
        self.queue.iter().find(|t| {
            if !t.status.is_active() {
                return false;
            }
            if t.package_id.eq_ignore_ascii_case(eff_id)
                || t.package_id.eq_ignore_ascii_case(&inst.id)
            {
                return true;
            }
            if (t.source == inst.source || t.source == eff_upd_src)
                && inst.catalog_slug.is_some()
                && t.app_slug == inst.catalog_slug
            {
                return true;
            }
            if let Some(gh) = linked_gh.as_deref()
                && t.source == PackageSourceKind::GitHub
                && t.package_id.eq_ignore_ascii_case(gh)
            {
                return true;
            }
            false
        })
    }

    /// Finds an active queue task matching a package operation target to prevent duplicate runs.
    pub fn active_task_for_package(
        &self,
        app_slug: Option<&str>,
        package_id: &str,
        source: PackageSourceKind,
    ) -> Option<&QueueTask> {
        self.queue.iter().find(|t| {
            if !t.status.is_active() {
                return false;
            }
            if t.package_id.eq_ignore_ascii_case(package_id) {
                return true;
            }
            if let Some(slug) = app_slug
                && t.app_slug.as_deref() == Some(slug)
                && (t.source == source
                    || source == PackageSourceKind::GitHub
                    || t.source == PackageSourceKind::GitHub)
            {
                return true;
            }
            false
        })
    }

    /// Returns unique latest `Failed` queue tasks (ignoring packages whose newer task succeeded/is running).
    pub fn failed_tasks(&self) -> Vec<&QueueTask> {
        let mut seen_keys: HashSet<(String, QueueTaskKind)> = HashSet::new();
        let mut failed = Vec::new();
        // `self.queue` stores newest tasks first (`push_task` inserts at index 0).
        for task in &self.queue {
            let key = (task.package_id.to_ascii_lowercase(), task.kind);
            if !seen_keys.insert(key) {
                continue;
            }
            if task.status == QueueTaskStatus::Failed {
                failed.push(task);
            }
        }
        failed
    }

    /// Returns the newest matching queue task for `app` if that newest task has `Failed` status.
    pub fn latest_failed_task_for_app(&self, app: &CatalogApp) -> Option<&QueueTask> {
        self.queue
            .iter()
            .find(|t| {
                if t.app_slug.as_deref() == Some(app.slug.as_str()) {
                    return true;
                }
                let pid = t.package_id.as_str();
                [
                    app.sources.winget.as_deref(),
                    app.sources.scoop.as_deref(),
                    app.sources.choco.as_deref(),
                ]
                .into_iter()
                .flatten()
                .any(|candidate| candidate.eq_ignore_ascii_case(pid))
            })
            .filter(|t| t.status == QueueTaskStatus::Failed)
    }

    /// Returns the newest matching queue task for `inst` if that newest task has `Failed` status.
    pub fn latest_failed_task_for_installed(&self, inst: &InstalledApp) -> Option<&QueueTask> {
        let eff_id = inst.effective_package_id();
        self.queue
            .iter()
            .find(|t| {
                (t.source == inst.source
                    && (t.package_id.eq_ignore_ascii_case(eff_id)
                        || t.package_id.eq_ignore_ascii_case(&inst.id)))
                    || (inst.catalog_slug.is_some()
                        && t.app_slug == inst.catalog_slug
                        && t.source == inst.source)
            })
            .filter(|t| t.status == QueueTaskStatus::Failed)
    }

    /// Returns `true` if `app` currently represents an actionable pending update.
    fn is_actionable_update(&self, app: &InstalledApp) -> bool {
        if !app.has_pending_update() {
            return false;
        }
        if self.active_task_for_installed(app).is_some() {
            return false;
        }
        if app.is_altair_app()
            && (matches!(self.self_update, SelfUpdateStatus::Downloading { .. })
                || self.pending_self_update_after_queue)
        {
            return false;
        }
        if !self.settings.check_edge_updates
            && altair_pm::is_os_managed_edge_id(app.effective_package_id())
        {
            return false;
        }
        if self.settings.auto_ignore_self_updaters && app.is_self_updating {
            return false;
        }
        let aliases = installed_aliases(app);
        if aliases.iter().any(|a| self.is_recently_completed(a)) {
            return false;
        }
        if self
            .settings
            .pinned_packages
            .iter()
            .any(|p| aliases.iter().any(|a| a.eq_ignore_ascii_case(p)))
            || self
                .settings
                .ignored_packages
                .iter()
                .any(|p| aliases.iter().any(|a| a.eq_ignore_ascii_case(p)))
        {
            return false;
        }
        if let Some(avail) = &app.available_version
            && self.settings.skipped_versions.iter().any(|(pkg, ver)| {
                aliases.iter().any(|a| a.eq_ignore_ascii_case(pkg)) && ver == avail
            })
        {
            return false;
        }
        true
    }

    /// Allocation-free count of actionable updates.
    pub fn actionable_updates_count(&self) -> usize {
        self.installed
            .iter()
            .filter(|app| self.is_actionable_update(app))
            .count()
    }

    /// Number of actionable updates (excluding pinned, ignored, and skipped versions).
    pub fn actionable_updates(&self) -> Vec<&InstalledApp> {
        self.installed
            .iter()
            .filter(|app| self.is_actionable_update(app))
            .collect()
    }

    /// Returns a human-meaningful summary of active queue work for the TitleBar activity indicator.
    pub fn titlebar_activity_summary(&self) -> Option<ActivityChipSummary> {
        summarize_active_queue(&self.queue)
    }

    /// Returns installer host change metadata for a package when its pending update host differs from the installed version.
    pub fn installer_host_change_for(&self, package_id: &str) -> Option<&InstallerHostChange> {
        let key = package_id.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        self.installer_host_changes.get(&key)
    }

    /// Allocates and pushes a new queued task, clearing any superseded failed/cancelled
    /// entries for the same package & operation lane so retried operations never leave
    /// stale retry buttons behind. Returns the newly allocated task ID.
    pub fn push_task(
        &mut self,
        app_slug: Option<String>,
        app_name: String,
        package_id: String,
        source: PackageSourceKind,
        kind: QueueTaskKind,
        previous_version: Option<String>,
    ) -> u64 {
        prune_superseded_tasks(&mut self.queue, app_slug.as_deref(), &package_id, kind);
        if self.failed_tasks().is_empty()
            && self.status_banner.as_ref().is_some_and(|b| {
                let lower = b.message.to_ascii_lowercase();
                lower.contains("failed") || lower.contains("1603") || lower.contains("cancelled")
            })
        {
            self.status_banner = None;
        }
        let id = self.next_task_id;
        self.next_task_id += 1;
        self.selected_update_ids
            .retain(|sel| !sel.eq_ignore_ascii_case(&package_id));
        if let Some(inst) = self
            .find_installed_by_source_and_id(source, &package_id)
            .or_else(|| self.find_installed_by_package_id(&package_id))
        {
            let eff = inst.effective_package_id().to_string();
            let raw = inst.id.clone();
            self.selected_update_ids
                .retain(|sel| !sel.eq_ignore_ascii_case(&eff) && !sel.eq_ignore_ascii_case(&raw));
        }
        let target_version = (kind == QueueTaskKind::Update)
            .then(|| {
                self.updates
                    .iter()
                    .find(|u| u.package_id.eq_ignore_ascii_case(&package_id))
                    .map(|u| u.available_version.clone())
                    .or_else(|| {
                        self.find_installed_by_source_and_id(source, &package_id)
                            .or_else(|| self.find_installed_by_package_id(&package_id))
                            .and_then(|i| i.available_version.clone())
                    })
            })
            .flatten();
        self.queue.insert(
            0,
            QueueTask {
                id,
                app_slug,
                app_name,
                package_id,
                source,
                kind,
                status: QueueTaskStatus::Queued,
                cancelling: false,
                progress: 0.0,
                speed_mbps: None,
                previous_version,
                target_version,
                logs: Vec::new(),
                error: None,
                created_at: Utc::now(),
                finished_at: None,
            },
        );
        id
    }

    /// Records a finished queue task into persistent `queue-history.json` (most recent first,
    /// capped to 50 entries and 7 days, with logs trimmed to keep file size small).
    pub fn record_queue_history(&mut self, task: &QueueTask) {
        if task.status.is_active() {
            return;
        }
        let mut entry = task.clone();
        const MAX_HISTORY_LOGS: usize = 120;
        if entry.logs.len() > MAX_HISTORY_LOGS {
            let skip = entry.logs.len() - MAX_HISTORY_LOGS;
            entry.logs = entry.logs.into_iter().skip(skip).collect();
        }
        // Replace an existing history item for the same package completed within 10s, or prepend.
        self.queue_history.retain(|h| {
            !(h.package_id.eq_ignore_ascii_case(&entry.package_id)
                && h.kind == entry.kind
                && h.finished_at == entry.finished_at)
        });
        self.queue_history.insert(0, entry);
        let cutoff = Utc::now() - chrono::Duration::days(7);
        self.queue_history
            .retain(|h| h.finished_at.unwrap_or(h.created_at) >= cutoff);
        self.queue_history.truncate(50);
        self.save_queue_history();
    }

    /// Persists `queue_history` to `queue-history.json`.
    pub fn save_queue_history(&self) {
        let path = self.paths.queue_history_path();
        if let Ok(json) = serde_json::to_string_pretty(&self.queue_history) {
            let _ = std::fs::write(&path, json);
        }
    }

    /// Clears all persisted Activity Queue history entries.
    pub fn clear_queue_history(&mut self) {
        self.queue_history.clear();
        let path = self.paths.queue_history_path();
        let _ = std::fs::remove_file(path);
    }

    /// Applies user pin/ignore flags from `settings` onto `self.installed`.
    /// Returns `true` when internet connectivity is present or manually overridden by the user.
    pub fn is_effective_online(&self) -> bool {
        self.guard_status.is_online || self.offline_override
    }

    /// Returns `true` if `pkg_id` recently completed an install/update within the 45s stale-scan guard window.
    pub fn is_recently_completed(&self, pkg_id: &str) -> bool {
        let now = Instant::now();
        let key = pkg_id.trim().to_ascii_lowercase();
        self.recently_completed_updates
            .get(&key)
            .is_some_and(|at| now.saturating_duration_since(*at) < Duration::from_secs(45))
    }

    /// Optimistically removes a completed package from pending updates so the Updates UI clears
    /// immediately before the background WinGet/Scoop re-scan finishes.
    pub fn mark_package_completed_for_updates(&mut self, package_id: &str, kind: QueueTaskKind) {
        let key = package_id.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        self.recently_completed_updates
            .insert(key.clone(), Instant::now());
        self.selected_update_ids
            .retain(|id| !id.eq_ignore_ascii_case(package_id));
        self.updates
            .retain(|u| !u.package_id.eq_ignore_ascii_case(package_id));
        apply_completed_update_to_installed(&mut self.installed, package_id, kind);
    }

    /// Formats a sanitized Markdown diagnostic summary ready to paste into GitHub bug reports.
    pub fn build_diagnostic_summary(&self) -> String {
        let mode = if self.paths.is_portable {
            "Portable"
        } else {
            "Setup"
        };
        let elevated = if altair_pm::is_running_elevated() {
            "Yes (Administrator)"
        } else {
            "No (Standard User)"
        };
        let pms = if self.pm_dependencies.is_empty() {
            "Not probed yet".to_string()
        } else {
            self.pm_dependencies
                .iter()
                .map(|pm| {
                    format!(
                        "{}: {}",
                        pm.kind.short_name(),
                        pm.version.as_deref().unwrap_or(if pm.installed {
                            "installed"
                        } else {
                            "missing"
                        })
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let recent_errors: Vec<String> = self
            .queue
            .iter()
            .filter(|t| t.status == QueueTaskStatus::Failed)
            .take(5)
            .map(|t| {
                format!(
                    "- `{}` ({}): {}",
                    t.package_id,
                    t.kind.label(),
                    t.error.as_deref().unwrap_or("unknown error")
                )
            })
            .collect();
        let errors_block = if recent_errors.is_empty() {
            "- None".to_string()
        } else {
            recent_errors.join("\n")
        };
        let scan_health = if self.scan_report.providers.is_empty() {
            "Not yet scanned".to_string()
        } else {
            self.scan_report
                .providers
                .iter()
                .map(|p| {
                    let base = format!(
                        "{} (inv={}, upd={})",
                        p.label,
                        p.inventory_state.label(),
                        p.update_state.label()
                    );
                    match &p.error_summary {
                        Some(err) => format!("{base}: {err}"),
                        None => base,
                    }
                })
                .collect::<Vec<_>>()
                .join("; ")
        };
        let catalog_ver = self
            .settings
            .synced_catalog_version
            .as_deref()
            .unwrap_or("bundled");
        let elevator_status = if altair_pm::find_elevator_executable().is_some() {
            "Found"
        } else {
            "Missing (re-extract full portable ZIP or check antivirus quarantine)"
        };
        let raw = format!(
            "### Altair Diagnostics\n- **App Version:** v{} ({})\n- **OS / Arch:** {} ({})\n- **Catalog Version:** {}\n- **Elevated:** {}\n- **Elevator Helper:** {}\n- **Connectivity:** {} (override={})\n- **Package Managers:** {}\n- **Provider Scan Health:** {}\n- **Installed / Pending Updates:** {} / {}\n\n### Recent Queue Errors\n{}\n",
            env!("CARGO_PKG_VERSION"),
            mode,
            std::env::consts::OS,
            std::env::consts::ARCH,
            catalog_ver,
            elevated,
            elevator_status,
            self.guard_status.connectivity.label(),
            self.offline_override,
            pms,
            scan_health,
            self.installed.len(),
            self.actionable_updates().len(),
            errors_block
        );
        redact_diagnostic_text(&raw)
    }

    /// Explains why an `Unknown`-source app appears as Unmanaged instead of assuming user fault.
    pub fn unmanaged_explanation(&self) -> &'static str {
        use altair_pm::ProviderHealthState;
        if let Some(wg) = self.scan_report.entry_for(PackageSourceKind::Winget) {
            if wg.inventory_state == ProviderHealthState::ScanFailed {
                return "WinGet scan failed — package match may be incomplete (see Updates / Dependencies)";
            }
            if wg.inventory_state == ProviderHealthState::Disabled {
                return "WinGet provider is disabled in Settings";
            }
            if wg.inventory_state == ProviderHealthState::Unavailable {
                return "WinGet CLI is unavailable on this system";
            }
        }
        "No matching WinGet, Microsoft Store, Scoop, Chocolatey, or global dev-tool package ID (detected via Windows Registry)"
    }

    pub fn sync_installed_flags(&mut self) {
        self.sync_installed_flags_inner(true);
    }

    pub fn sync_installed_flags_with_precomputed_dups(&mut self) {
        self.sync_installed_flags_inner(false);
    }

    fn sync_installed_flags_inner(&mut self, refresh_dups: bool) {
        let now = Instant::now();
        self.recently_completed_updates
            .retain(|_, at| now.saturating_duration_since(*at) < Duration::from_secs(45));
        let recently_completed = &self.recently_completed_updates;
        for app in &mut self.installed {
            let aliases = installed_aliases(app);
            let custom_repo = self
                .settings
                .custom_github_repo_for_aliases(&aliases)
                .is_some();
            if app.is_altair_app() {
                if app.source == PackageSourceKind::Unknown {
                    app.source = PackageSourceKind::GitHub;
                }
                app.is_self_updating = true;
                if app.winget_id.is_none() {
                    app.winget_id = Some("Mayank.Altair".to_string());
                }
            } else if app.source == PackageSourceKind::Unknown && custom_repo {
                app.source = PackageSourceKind::GitHub;
            } else if app.source == PackageSourceKind::GitHub
                && app.id.starts_with("arp::")
                && !custom_repo
            {
                app.source = PackageSourceKind::Unknown;
                app.available_version = None;
                app.update_source = None;
            }

            if aliases.iter().any(|a| recently_completed.contains_key(a)) {
                app.available_version = None;
                app.update_source = None;
            }
            app.is_pinned = self
                .settings
                .pinned_packages
                .iter()
                .any(|p| aliases.iter().any(|a| a.eq_ignore_ascii_case(p)));
            app.is_ignored = self
                .settings
                .ignored_packages
                .iter()
                .any(|p| aliases.iter().any(|a| a.eq_ignore_ascii_case(p)));
        }
        self.recompute_running_app_keys();
        if refresh_dups {
            self.refresh_duplicate_groups();
        }
        self.refresh_discover_cache();
        self.refresh_browse_results();
    }

    /// Recomputes detected duplicate app installations excluding user-dismissed groups.
    pub fn refresh_duplicate_groups(&mut self) {
        let mut groups = altair_pm::find_duplicate_app_groups(
            &self.installed,
            self.settings.prefer_portable_scoop,
        );
        groups.retain(|g| !self.dismissed_duplicate_groups.contains(&g.group_key));
        self.duplicate_groups = groups;
    }

    /// Computes the set of installed `(source, id)` keys currently matching `running_processes`.
    pub fn compute_running_app_keys(
        installed: &[InstalledApp],
        running_processes: &HashSet<String>,
    ) -> HashSet<(PackageSourceKind, String)> {
        if running_processes.is_empty() {
            return HashSet::new();
        }
        installed
            .iter()
            .filter(|app| altair_pm::is_app_running(app, running_processes))
            .map(|app| (app.source, app.id.clone()))
            .collect()
    }

    /// Recomputes `running_app_keys` from `installed` and `running_processes`.
    pub fn recompute_running_app_keys(&mut self) {
        self.running_app_keys =
            Self::compute_running_app_keys(&self.installed, &self.running_processes);
    }

    /// Replaces the running-process snapshot and refreshes cached O(1) running-app keys.
    pub fn set_running_processes(&mut self, procs: HashSet<String>) {
        self.running_processes = procs;
        self.recompute_running_app_keys();
    }

    /// Checks whether an installed application appears to have an active running process.
    pub fn is_installed_app_running(&self, app: &InstalledApp) -> bool {
        !self.running_app_keys.is_empty()
            && self
                .running_app_keys
                .contains(&(app.source, app.id.clone()))
    }

    /// Refreshes the live snapshot of running Windows processes so running-app
    /// checks reflect apps launched or closed since the last background scan.
    pub fn refresh_running_processes(&mut self) {
        let procs = altair_pm::running_process_names();
        self.set_running_processes(procs);
    }

    /// Returns the number of queued or currently running tasks in the Activity Queue.
    pub fn active_queue_count(&self) -> usize {
        self.queue.iter().filter(|t| t.status.is_active()).count()
    }

    /// Returns `true` when at least one Activity Queue task is queued or actively running.
    pub fn has_active_queue_tasks(&self) -> bool {
        self.queue.iter().any(|t| t.status.is_active())
    }

    /// Re-evaluates Smart Guards against current Windows system state and user toggles.
    pub fn refresh_guard_status(&mut self) {
        self.guard_status = altair_pm::evaluate_guards(&self.settings);
    }

    /// Persists `settings` to disk, recording any write failure so the UI can warn the user.
    pub fn save_settings(&self) {
        let path = self.paths.config_path();
        match self.settings.save(&path) {
            Ok(()) => {
                if let Ok(mut guard) = self.settings_save_error.lock() {
                    *guard = None;
                }
            }
            Err(err) => {
                let msg = format!("Could not save settings to {}: {err}", path.display());
                tracing::error!("{msg}");
                if let Ok(mut guard) = self.settings_save_error.lock() {
                    *guard = Some(msg);
                }
            }
        }
    }

    /// Returns the most recent settings write error, if the last save failed.
    pub fn last_settings_save_error(&self) -> Option<String> {
        self.settings_save_error.lock().ok()?.clone()
    }

    /// Dismisses the active settings save error banner until the next failed save.
    pub fn clear_settings_save_error(&self) {
        if let Ok(mut guard) = self.settings_save_error.lock() {
            *guard = None;
        }
    }

    /// Returns a sidebar badge (`Some(1)`) when an Altair self-update is available or ready.
    pub fn has_ready_self_update_badge(&self) -> Option<usize> {
        match self.self_update {
            SelfUpdateStatus::Available(_) | SelfUpdateStatus::ReadyToInstall { .. } => Some(1),
            _ => None,
        }
    }

    /// Returns `true` when the current running release's What's New / Changelog has not yet been read.
    pub fn has_unread_changelog(&self) -> bool {
        self.settings
            .has_unread_changelog(env!("CARGO_PKG_VERSION"))
    }
}

#[cfg(test)]
mod tests;

fn load_queue_history(path: &std::path::Path) -> Vec<QueueTask> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut items: Vec<QueueTask> = serde_json::from_str(&raw).unwrap_or_default();
    let cutoff = Utc::now() - chrono::Duration::days(7);
    items.retain(|h| !h.status.is_active() && h.finished_at.unwrap_or(h.created_at) >= cutoff);
    items.truncate(50);
    // Assign high distinct IDs so history rows never collide with live session task IDs.
    for (idx, item) in items.iter_mut().enumerate() {
        item.id = 1_000_000_000 + idx as u64;
    }
    items
}
