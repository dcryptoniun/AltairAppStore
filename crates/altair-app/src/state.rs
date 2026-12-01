use altair_catalog::{CatalogDb, CatalogStats};
use altair_core::{
    AltairSettings, AltairThemeDef, AppPaths, CatalogApp, CatalogSort, Category, InstalledApp,
    PackageSourceKind, QueueTask, QueueTaskKind, QueueTaskStatus, StarterPack,
};
use altair_pm::{GitHubReleaseInfo, GuardStatus, LeftoverEntry, PackageUpdateInfo};
use chrono::{DateTime, Utc};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// Top-level navigation destinations in the Altair window shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Discover,
    Browse,
    Packs,
    AppDetail(String),
    Library,
    Updates,
    Queue,
    Settings,
    Support,
}

/// Filter tabs for the Library (Installed Apps) screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    #[default]
    All,
    Managed,
    Unmanaged,
    Pinned,
    SelfUpdating,
}

/// Sub-tabs on the App Detail page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppDetailTab {
    #[default]
    Overview,
    WhatsNew,
    Sources,
    Specs,
}

/// Identifies which global keyboard shortcut is currently being rebound in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    CommandPalette,
    ToggleSidebar,
    Refresh,
    FocusSearch,
}

/// Shared application state owned by the root GPUI view.
pub struct AltairState {
    pub paths: AppPaths,
    pub settings: AltairSettings,
    pub db: Arc<Mutex<CatalogDb>>,
    pub themes: Vec<AltairThemeDef>,
    pub runtime: Arc<tokio::runtime::Runtime>,
    pub http: reqwest::Client,

    // Navigation & UI state
    pub screen: Screen,
    pub previous_screen: Screen,
    pub sidebar_collapsed: bool,
    pub search_text: String,
    pub spotlight_index: usize,
    pub command_palette_open: bool,
    pub terminal_drawer_open: bool,

    // Browse filters
    pub browse_category: Option<Category>,
    pub filter_foss: bool,
    pub filter_portable: bool,
    pub filter_no_admin: bool,
    pub filter_verified: bool,
    pub browse_source: Option<PackageSourceKind>,
    pub browse_sort: CatalogSort,
    pub browse_raw_sources: bool,

    // App Detail state
    pub detail_tab: AppDetailTab,
    pub release_notes: HashMap<String, GitHubReleaseInfo>,
    pub loading_release: Option<String>,

    // Catalog & Inventory data
    pub curated_apps: Vec<CatalogApp>,
    pub browse_results: Vec<CatalogApp>,
    pub starter_packs: Vec<StarterPack>,
    pub category_counts: HashMap<Category, usize>,
    pub catalog_stats: CatalogStats,
    pub installed: Vec<InstalledApp>,
    pub updates: Vec<PackageUpdateInfo>,
    pub guard_status: GuardStatus,
    pub running_processes: HashSet<String>,
    pub auto_update_startup_done: bool,
    pub last_auto_check_at: Option<DateTime<Utc>>,
    pub library_filter: LibraryFilter,
    pub selected_library_ids: HashSet<String>,
    pub scanning_inventory: bool,
    pub syncing_index: bool,
    pub last_refresh_at: Option<String>,
    pub capturing_shortcut: Option<ShortcutAction>,
    pub status_banner: Option<String>,
    pub cleanup_preview: Option<(String, Vec<LeftoverEntry>)>,

    // Queue & logs
    pub queue: Vec<QueueTask>,
    pub next_task_id: u64,
}

impl AltairState {
    /// Initializes persistent paths, settings, SQLite catalog, and Tokio runtime.
    pub fn bootstrap() -> anyhow::Result<Self> {
        let paths = AppPaths::resolve()?;
        let settings = AltairSettings::load(&paths.config_path()).unwrap_or_default();
        let mut db = CatalogDb::open(&paths.catalog_db_path())?;
        db.seed_bundled_if_needed()?;

        let curated_apps = db.query(&altair_core::CatalogQuery {
            limit: 500,
            ..Default::default()
        })?;
        let starter_packs = db.starter_packs()?;
        let category_counts = db.category_counts()?;
        let catalog_stats = db.stats()?;
        let themes = crate::theme_loader::load_all_themes(&paths.themes_dir());

        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(4)
                .build()?,
        );

        let http = reqwest::Client::builder()
            .user_agent("Altair-App-Store/0.1")
            .build()?;

        // Instant startup inventory from Windows Registry ARP before WinGet finishes
        let reg_apps = altair_pm::scan_registry_installed_apps();
        let initial_installed =
            altair_pm::merge_installed_inventory(Vec::new(), Vec::new(), reg_apps, &curated_apps);

        let sidebar_collapsed = settings.sidebar_collapsed;
        let browse_raw_sources = settings.raw_search_all_sources;
        let guard_status = altair_pm::evaluate_guards(&settings);
        let running_processes = altair_pm::running_process_names();

        Ok(Self {
            paths,
            settings,
            db: Arc::new(Mutex::new(db)),
            themes,
            runtime,
            http,
            screen: Screen::Discover,
            previous_screen: Screen::Discover,
            sidebar_collapsed,
            search_text: String::new(),
            spotlight_index: 0,
            command_palette_open: false,
            terminal_drawer_open: false,
            browse_category: None,
            filter_foss: false,
            filter_portable: false,
            filter_no_admin: false,
            filter_verified: false,
            browse_source: None,
            browse_sort: CatalogSort::Popular,
            browse_raw_sources,
            detail_tab: AppDetailTab::Overview,
            release_notes: HashMap::new(),
            loading_release: None,
            browse_results: curated_apps.clone(),
            curated_apps,
            starter_packs,
            category_counts,
            catalog_stats,
            installed: initial_installed,
            updates: Vec::new(),
            guard_status,
            running_processes,
            auto_update_startup_done: false,
            last_auto_check_at: None,
            library_filter: LibraryFilter::All,
            selected_library_ids: HashSet::new(),
            scanning_inventory: false,
            syncing_index: false,
            last_refresh_at: None,
            capturing_shortcut: None,
            status_banner: None,
            cleanup_preview: None,
            queue: Vec::new(),
            next_task_id: 1,
        })
    }

    /// Re-runs the SQLite FTS5 browse query with current filter state.
    pub fn refresh_browse_results(&mut self) {
        let query = altair_core::CatalogQuery {
            text: self.search_text.clone(),
            category: self.browse_category,
            foss_only: self.filter_foss,
            portable_only: self.filter_portable,
            no_admin_only: self.filter_no_admin,
            verified_only: self.filter_verified,
            include_raw_sources: self.browse_raw_sources,
            source_filter: self.browse_source,
            sort: self.browse_sort,
            limit: 250,
            offset: 0,
        };
        if let Ok(guard) = self.db.lock()
            && let Ok(rows) = guard.query(&query)
        {
            self.browse_results = rows;
        }
    }

    /// Finds an installed entry matching a `CatalogApp` by slug or WinGet ID.
    pub fn find_installed_for_app(&self, app: &CatalogApp) -> Option<&InstalledApp> {
        let wg_lower = app.sources.winget.as_deref().map(str::to_ascii_lowercase);
        self.installed.iter().find(|inst| {
            inst.catalog_slug.as_deref() == Some(app.slug.as_str())
                || (wg_lower.is_some()
                    && inst.winget_id.as_deref().map(str::to_ascii_lowercase) == wg_lower)
        })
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
            ]
            .into_iter()
            .flatten()
            .any(|candidate| candidate.eq_ignore_ascii_case(pid))
        })
    }

    /// Finds an active queue task for an installed application row.
    pub fn active_task_for_installed(&self, inst: &InstalledApp) -> Option<&QueueTask> {
        self.queue.iter().find(|t| {
            if !t.status.is_active() {
                return false;
            }
            if inst.catalog_slug.is_some() && t.app_slug == inst.catalog_slug {
                return true;
            }
            if let Some(wg) = &inst.winget_id
                && wg.eq_ignore_ascii_case(&t.package_id)
            {
                return true;
            }
            inst.id.eq_ignore_ascii_case(&t.package_id)
        })
    }

    /// Number of actionable updates (excluding pinned, ignored, and skipped versions).
    pub fn actionable_updates(&self) -> Vec<&InstalledApp> {
        self.installed
            .iter()
            .filter(|app| {
                if !app.has_pending_update() {
                    return false;
                }
                if self.settings.auto_ignore_self_updaters && app.is_self_updating {
                    return false;
                }
                let id_key = app.winget_id.as_deref().unwrap_or(&app.id);
                if self
                    .settings
                    .pinned_packages
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(id_key))
                    || self
                        .settings
                        .ignored_packages
                        .iter()
                        .any(|p| p.eq_ignore_ascii_case(id_key))
                {
                    return false;
                }
                if let Some(avail) = &app.available_version
                    && self
                        .settings
                        .skipped_versions
                        .iter()
                        .any(|(pkg, ver)| pkg.eq_ignore_ascii_case(id_key) && ver == avail)
                {
                    return false;
                }
                true
            })
            .collect()
    }

    /// Returns `(completed_or_active_index, total_active_batch, avg_progress_percent)` for the floating pill.
    pub fn floating_queue_summary(&self) -> Option<(usize, usize, f32)> {
        let active: Vec<&QueueTask> = self.queue.iter().filter(|t| t.status.is_active()).collect();
        if active.is_empty() {
            return None;
        }
        let total = active.len();
        let sum_pct: f32 = active.iter().map(|t| t.progress).sum();
        let running = active
            .iter()
            .filter(|t| {
                matches!(
                    t.status,
                    QueueTaskStatus::Downloading | QueueTaskStatus::Installing
                )
            })
            .count()
            .max(1);
        Some((running, total, (sum_pct / total as f32).clamp(0.0, 100.0)))
    }

    /// Allocates and pushes a new queued task, returning its task ID.
    pub fn push_task(
        &mut self,
        app_slug: Option<String>,
        app_name: String,
        package_id: String,
        source: PackageSourceKind,
        kind: QueueTaskKind,
    ) -> u64 {
        let id = self.next_task_id;
        self.next_task_id += 1;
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
                progress: 0.0,
                speed_mbps: None,
                logs: Vec::new(),
                error: None,
                created_at: Utc::now(),
                finished_at: None,
            },
        );
        id
    }

    /// Applies user pin/ignore flags from `settings` onto `self.installed`.
    pub fn sync_installed_flags(&mut self) {
        for app in &mut self.installed {
            let key = app.winget_id.as_deref().unwrap_or(&app.id);
            app.is_pinned = self
                .settings
                .pinned_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(key));
            app.is_ignored = self
                .settings
                .ignored_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(key));
        }
    }

    /// Checks whether an installed application appears to have an active running process.
    pub fn is_installed_app_running(&self, app: &InstalledApp) -> bool {
        altair_pm::is_app_running(app, &self.running_processes)
    }

    /// Re-evaluates Smart Guards against current Windows system state and user toggles.
    pub fn refresh_guard_status(&mut self) {
        self.guard_status = altair_pm::evaluate_guards(&self.settings);
    }

    /// Persists `settings` to disk.
    pub fn save_settings(&self) {
        let _ = self.settings.save(&self.paths.config_path());
    }
}
