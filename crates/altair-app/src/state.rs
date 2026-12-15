use crate::toasts::ToastItem;
use altair_catalog::{CatalogDb, CatalogStats};
use altair_core::{
    AltairBundle, AltairSettings, AltairThemeDef, AppMedia, AppPaths, AuditCategory, AuditLevel,
    AuditLogEntry, BadgeKind, BundleAppEntry, CatalogApp, CatalogSort, Category, FluentValue,
    InstallScope, InstalledApp, Localizer, PackageSourceKind, PackageSources, QueueAutoClearScope,
    QueueTask, QueueTaskKind, QueueTaskStatus, StarterPack, load_audit_entries, load_custom_packs,
};
use altair_pm::{
    GitHubReleaseInfo, GuardStatus, LeftoverEntry, PackageUpdateInfo, SelfUpdateRelease,
    WingetSearchHit,
};
use chrono::{DateTime, Utc};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Cached Discover storefront rail selections and installed-app index lookups.
#[derive(Debug, Clone, Default)]
pub struct DiscoverRailsCache {
    pub upgrades: Vec<usize>,
    pub foss_picks: Vec<usize>,
    pub ai_dev: Vec<usize>,
    pub curated_installed_idx: Vec<Option<usize>>,
    pub curated_by_slug: HashMap<String, usize>,
}

/// Top-level navigation destinations in the Altair window shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Discover,
    Browse,
    Packs,
    AppDetail(String),
    Library,
    Startup,
    Updates,
    Queue,
    Logs,
    Settings,
    Support,
    About,
}

/// Rich active-queue summary shown directly inside the TitleBar instead of an overlapping floating overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityChipSummary {
    pub label: String,
    pub tooltip: String,
    pub active_count: usize,
}

/// Organizes Settings into focused tabs to prevent excessive vertical scrolling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Appearance,
    UpdatesGuards,
    PackagesHooks,
    LogsQueue,
    Shortcuts,
}

impl SettingsTab {
    pub const fn all() -> [Self; 6] {
        [
            Self::General,
            Self::Appearance,
            Self::UpdatesGuards,
            Self::PackagesHooks,
            Self::LogsQueue,
            Self::Shortcuts,
        ]
    }

    pub const fn hint(self) -> &'static str {
        match self {
            Self::General => "Startup, tray behavior, notifications, banner timer, and privileges",
            Self::Appearance => "Themes, backdrop material, accent color, font scale, and motion",
            Self::UpdatesGuards => {
                "Auto-update policy, Windows Task Scheduler, Smart Guards, and self-updates"
            }
            Self::PackagesHooks => {
                "WinGet/Scoop/Chocolatey status & installer, scope, proxy, cache, and hooks"
            }
            Self::LogsQueue => {
                "Activity Queue auto-removal interval and persistent Audit Log controls"
            }
            Self::Shortcuts => "Custom keybindings and quick navigation reference",
        }
    }
}

/// Filter tabs on the persistent Audit Logs screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuditLogFilter {
    #[default]
    All,
    Packages,
    Settings,
    Errors,
    System,
}

impl AuditLogFilter {
    pub const fn matches(self, cat: AuditCategory, level: AuditLevel) -> bool {
        match self {
            Self::All => true,
            Self::Packages => matches!(cat, AuditCategory::Packages),
            Self::Settings => matches!(cat, AuditCategory::Settings),
            Self::Errors => {
                matches!(cat, AuditCategory::Errors) || matches!(level, AuditLevel::Error)
            }
            Self::System => matches!(cat, AuditCategory::System),
        }
    }
}

/// Top workspace status banner with optional auto-dismiss timer and smooth hover pause.
#[derive(Debug, Clone)]
pub struct StatusBannerState {
    pub id: u64,
    pub message: String,
    pub duration_secs: Option<u64>,
    pub hovered: bool,
    pub elapsed_accum: Duration,
    pub active_since: Option<Instant>,
}

impl StatusBannerState {
    pub fn new(id: u64, message: String, duration_secs: Option<u64>, now: Instant) -> Self {
        Self {
            id,
            message,
            duration_secs,
            hovered: false,
            elapsed_accum: Duration::ZERO,
            active_since: duration_secs.map(|_| now),
        }
    }

    pub fn set_hovered(&mut self, hovered: bool, now: Instant) {
        if self.hovered == hovered {
            return;
        }
        self.hovered = hovered;
        if hovered {
            if let Some(since) = self.active_since.take() {
                self.elapsed_accum += now.saturating_duration_since(since);
            }
        } else if self.duration_secs.is_some() {
            self.active_since = Some(now);
        }
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        self.elapsed_accum
            + self
                .active_since
                .map(|since| now.saturating_duration_since(since))
                .unwrap_or(Duration::ZERO)
    }

    /// Returns fraction remaining (`0.0..=1.0`) for visual countdown strip rendering.
    pub fn remaining_fraction(&self, now: Instant) -> Option<f32> {
        let secs = self.duration_secs?;
        let total = Duration::from_secs(secs.max(1)).as_secs_f32();
        let remaining = (1.0 - (self.elapsed(now).as_secs_f32() / total)).clamp(0.0, 1.0);
        Some(remaining)
    }

    /// Returns `true` when non-hovered banner lifetime has elapsed.
    pub fn is_expired(&self, now: Instant) -> bool {
        if self.hovered {
            return false;
        }
        self.duration_secs
            .is_some_and(|secs| self.elapsed(now) >= Duration::from_secs(secs))
    }
}

/// Live state of Altair's own in-app self-updater.
#[derive(Debug, Clone, Default)]
pub enum SelfUpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(SelfUpdateRelease),
    Downloading {
        release: SelfUpdateRelease,
        percent: f32,
    },
    ReadyToInstall {
        release: SelfUpdateRelease,
        downloaded_path: std::path::PathBuf,
    },
    Failed(String),
}

/// Filter tabs for the Library (Installed Apps) screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    #[default]
    All,
    Managed,
    Unmanaged,
    Pinned,
    Ignored,
    SelfUpdating,
}

/// Filter chips on the Windows Startup Apps Manager screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartupFilter {
    #[default]
    All,
    Enabled,
    Disabled,
    Admin,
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

/// Recorded hostname transition when a pending update downloads from a different host than the installed version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallerHostChange {
    pub old_host: String,
    pub new_host: String,
}

/// Preview row shown in the Bulk Update Plan modal before user-initiated batch updates are queued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdatePlanEntry {
    pub app_slug: Option<String>,
    pub app_name: String,
    pub package_id: String,
    pub source: PackageSourceKind,
    pub installed_version: String,
    pub available_version: String,
    pub scope: Option<altair_core::InstallScope>,
    pub expects_uac: bool,
    pub is_running: bool,
    pub host_change: Option<InstallerHostChange>,
    pub special_note: Option<String>,
    pub selected: bool,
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
    pub os_locale: Option<String>,
    pub localizer: Localizer,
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
    pub terminal_drawer_expanded: bool,
    pub terminal_task_filter: Option<u64>,
    pub queue_filter: QueueFilter,
    pub discover_refresh_seed: u64,

    // Browse filters
    pub browse_category: Option<Category>,
    pub filter_foss: bool,
    pub filter_portable: bool,
    pub filter_no_admin: bool,
    pub filter_verified: bool,
    pub filter_no_telemetry: bool,
    pub filter_self_updating: bool,
    pub browse_install_filter: BrowseInstallFilter,
    pub browse_source: Option<PackageSourceKind>,
    pub browse_sort: CatalogSort,
    pub browse_raw_sources: bool,

    // App Detail & Updates UI state
    pub detail_tab: AppDetailTab,
    pub release_notes: HashMap<String, GitHubReleaseInfo>,
    pub release_sha256: HashMap<String, (String, String)>,
    pub loading_release: Option<String>,
    pub available_versions: HashMap<String, Vec<String>>,
    pub loading_versions: Option<String>,
    pub github_versions: HashMap<String, Vec<String>>,
    pub loading_github_versions: Option<String>,
    pub detail_options_open: bool,
    pub detail_versions_show_all: bool,
    pub selected_install_version: Option<String>,
    pub expanded_update_notes: HashSet<String>,
    pub update_release_notes: HashMap<String, String>,
    pub loading_update_notes: Option<String>,
    pub installer_host_changes: HashMap<String, InstallerHostChange>,
    pub detected_installer_hosts: HashMap<String, String>,
    pub checked_host_versions: HashMap<String, String>,
    pub lightbox_media: Option<(Vec<MediaSource>, usize)>,

    // Catalog & Inventory data
    pub curated_apps: Vec<CatalogApp>,
    pub browse_results: Vec<CatalogApp>,
    pub discover_rails_cache: DiscoverRailsCache,
    pub starter_packs: Vec<StarterPack>,
    pub custom_packs: Vec<AltairBundle>,
    pub imported_pack_preview: Option<AltairBundle>,
    pub pack_builder_open: bool,
    pub pack_picker_show_all: bool,
    pub pack_draft_id: Option<String>,
    pub pack_draft_apps: Vec<BundleAppEntry>,
    pub pack_builder_query: String,
    pub gist_loading: bool,
    pub icon_paths: HashMap<String, std::path::PathBuf>,
    pub cached_screenshots: HashMap<String, Vec<std::path::PathBuf>>,
    pub loading_screenshots: Option<String>,
    pub fetched_descriptions: HashMap<String, String>,
    pub readme_descriptions: HashMap<String, String>,
    pub discovered_github_repos: HashMap<String, String>,
    pub loading_descriptions: HashSet<String>,
    pub category_counts: HashMap<Category, usize>,
    pub catalog_stats: CatalogStats,
    pub installed: Vec<InstalledApp>,
    pub updates: Vec<PackageUpdateInfo>,
    pub scan_report: altair_pm::InventoryScanReport,
    pub pending_update_plan: Option<Vec<UpdatePlanEntry>>,
    pub guard_status: GuardStatus,
    pub offline_override: bool,
    pub running_processes: HashSet<String>,
    pub startup_apps: Vec<altair_pm::StartupAppEntry>,
    pub startup_filter: StartupFilter,
    pub auto_update_startup_done: bool,
    pub last_auto_check_at: Option<DateTime<Utc>>,
    pub library_filter: LibraryFilter,
    pub library_show_all: bool,
    pub selected_library_ids: HashSet<String>,
    pub selected_catalog_slugs: HashSet<String>,
    pub selected_update_ids: HashSet<String>,
    pub selected_startup_ids: HashSet<String>,
    pub scanning_inventory: bool,
    pub pending_inventory_refresh: Option<bool>,
    pub recently_completed_updates: HashMap<String, Instant>,
    pub syncing_index: bool,
    pub repairing_winget_sources: bool,
    pub syncing_winget_pins: bool,
    pub running_conflict_prompt: Option<RunningAppPrompt>,
    pub searching_winget: bool,
    pub live_winget_query: String,
    pub live_winget_results: Vec<CatalogApp>,
    pub live_search_seq: u64,
    pub searching_github: bool,
    pub live_github_query: String,
    pub live_github_results: Vec<CatalogApp>,
    pub live_github_error: Option<String>,
    pub github_search_seq: u64,
    pub registry_github_hints: HashMap<String, String>,
    pub github_repo_statuses: HashMap<String, String>,
    pub checking_github_repo: Option<String>,
    pub support_faq_expanded: Option<usize>,
    pub last_refresh_at: Option<String>,
    pub capturing_shortcut: Option<ShortcutAction>,
    pub settings_tab: SettingsTab,
    pub show_ignored_updates: bool,
    pub status_banner: Option<StatusBannerState>,
    pub next_banner_id: u64,
    pub cleanup_preview: Option<(String, Vec<LeftoverEntry>)>,

    // Audit Logs & System Dependencies
    pub audit_logs: Vec<AuditLogEntry>,
    pub next_audit_id: u64,
    pub audit_filter: AuditLogFilter,
    pub audit_search: String,
    pub logs_show_all: bool,
    pub pm_dependencies: Vec<altair_pm::PackageManagerStatus>,
    pub checking_pm_deps: bool,
    pub installing_pm_dep: Option<altair_pm::PackageManagerKind>,
    pub cli_on_windows_path: bool,
    pub cli_install_dir: String,

    // Altair self-updater, catalog sync & smooth in-app toasts
    pub self_update: SelfUpdateStatus,
    pub remote_changelog: Option<String>,
    pub about_changelog_expanded: bool,
    pub about_libraries_expanded: bool,
    pub syncing_remote_catalog: bool,
    pub synthesized_detail_apps: HashMap<String, CatalogApp>,
    pub screen_anim_gen: u64,
    pub os_reduced_motion: bool,
    pub toasts: Vec<ToastItem>,
    pub next_toast_id: u64,

    // Queue & logs
    pub queue: Vec<QueueTask>,
    pub next_task_id: u64,
    pub queue_paused: bool,
    pub download_semaphore: Arc<tokio::sync::Semaphore>,
}

/// Builds a shared `reqwest::Client`, honoring optional user HTTP(S)/SOCKS proxy configuration.
pub fn build_http_client(proxy_url: Option<&str>) -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .user_agent(concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")));
    if let Some(raw) = proxy_url.map(str::trim).filter(|s| !s.is_empty())
        && let Ok(proxy) = reqwest::Proxy::all(raw)
    {
        builder = builder.proxy(proxy);
    }
    builder.build().unwrap_or_else(|_| reqwest::Client::new())
}

/// Scans existing validated icon PNG files inside `icons_cache_dir`.
pub fn load_cached_icon_paths(icons_dir: &std::path::Path) -> HashMap<String, std::path::PathBuf> {
    let mut map = HashMap::new();
    let Ok(entries) = std::fs::read_dir(icons_dir) else {
        return map;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("png")
            && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
        {
            map.insert(stem.to_string(), p);
        }
    }
    map
}

/// Filter tabs inside the Activity Queue screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QueueFilter {
    #[default]
    All,
    Active,
    Failed,
}

/// Install-status filter inside the Categories & Browse screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrowseInstallFilter {
    #[default]
    All,
    NotInstalled,
    Installed,
}

impl BrowseInstallFilter {
    /// Human-readable label shown inside the Browse filter chip.
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "Status: Default",
            Self::NotInstalled => "Status: Not Installed",
            Self::Installed => "Status: Installed",
        }
    }

    /// Advances to the next install-status filter mode.
    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::NotInstalled,
            Self::NotInstalled => Self::Installed,
            Self::Installed => Self::All,
        }
    }
}

/// Filters Browse results according to the active install-status chip or global setting.
pub(crate) fn apply_browse_install_filter(
    results: &mut Vec<CatalogApp>,
    installed: &[InstalledApp],
    filter: BrowseInstallFilter,
    show_installed_on_browse: bool,
) {
    match filter {
        BrowseInstallFilter::All => {
            if !show_installed_on_browse {
                results.retain(|app| {
                    !installed
                        .iter()
                        .any(|inst| catalog_app_matches_installed(app, inst))
                });
            }
        }
        BrowseInstallFilter::NotInstalled => {
            results.retain(|app| {
                !installed
                    .iter()
                    .any(|inst| catalog_app_matches_installed(app, inst))
            });
        }
        BrowseInstallFilter::Installed => {
            results.retain(|app| {
                installed
                    .iter()
                    .any(|inst| catalog_app_matches_installed(app, inst))
            });
        }
    }
}

/// Pending user decision when manually updating or uninstalling an app that is currently running.
#[derive(Debug, Clone)]
pub struct RunningAppPrompt {
    pub app_slug: Option<String>,
    pub app_name: String,
    pub package_id: String,
    pub source: PackageSourceKind,
    pub kind: QueueTaskKind,
    pub process_names: Vec<String>,
}

/// Image source for Detail gallery & Lightbox (distinguishes local files from remote URLs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaSource {
    File(std::path::PathBuf),
    Url(String),
}

/// Scans cached screenshot files grouped per app slug inside `screenshots_cache_dir`.
pub fn load_cached_screenshots(
    screenshots_dir: &std::path::Path,
) -> HashMap<String, Vec<std::path::PathBuf>> {
    let mut map = HashMap::new();
    let Ok(slug_dirs) = std::fs::read_dir(screenshots_dir) else {
        return map;
    };
    for dir_entry in slug_dirs.flatten() {
        let dir = dir_entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(slug) = dir.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.metadata().is_ok_and(|m| m.len() >= 4096))
            .collect();
        files.sort();
        if !files.is_empty() {
            map.insert(slug, files);
        }
    }
    map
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
        let custom_packs = load_custom_packs(&paths.packs_dir());
        let icon_paths = load_cached_icon_paths(&paths.icons_cache_dir());
        let cached_screenshots = load_cached_screenshots(&paths.screenshots_cache_dir());
        let category_counts = db.category_counts()?;
        let catalog_stats = db.stats()?;
        let themes = crate::theme_loader::load_all_themes(&paths.themes_dir());
        let download_semaphore = Arc::new(tokio::sync::Semaphore::new(
            settings.max_parallel_downloads.clamp(1, 5) as usize,
        ));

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
            command_palette_open: false,
            terminal_drawer_open,
            terminal_drawer_expanded: false,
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
            browse_source: None,
            browse_sort: CatalogSort::Popular,
            browse_raw_sources,
            detail_tab: AppDetailTab::Overview,
            release_notes: HashMap::new(),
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
            pending_update_plan: None,
            guard_status,
            offline_override: false,
            running_processes,
            startup_apps: altair_pm::list_startup_apps(),
            startup_filter: StartupFilter::All,
            auto_update_startup_done: false,
            last_auto_check_at: None,
            library_filter: LibraryFilter::All,
            library_show_all: false,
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
            live_search_seq: 0,
            searching_github: false,
            live_github_query: String::new(),
            live_github_results: Vec::new(),
            live_github_error: None,
            github_search_seq: 0,
            registry_github_hints,
            github_repo_statuses: HashMap::new(),
            checking_github_repo: None,
            support_faq_expanded: None,
            last_refresh_at: None,
            capturing_shortcut: None,
            settings_tab: SettingsTab::General,
            show_ignored_updates: false,
            status_banner: None,
            next_banner_id: 1,
            cleanup_preview: None,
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
            remote_changelog: None,
            about_changelog_expanded: false,
            about_libraries_expanded: false,
            syncing_remote_catalog: false,
            synthesized_detail_apps: HashMap::new(),
            screen_anim_gen: 1,
            os_reduced_motion: altair_pm::os_animations_disabled(),
            toasts: Vec::new(),
            next_toast_id: 1,
            queue: Vec::new(),
            next_task_id: 1,
            queue_paused: false,
            download_semaphore,
        };
        state.refresh_discover_cache();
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

    /// Re-runs the SQLite FTS5 browse query with current filter state and merges live WinGet hits.
    pub fn refresh_browse_results(&mut self) {
        let trimmed = self.search_text.trim();
        let has_query = !trimmed.is_empty();
        // Automatically include indexed non-curated WinGet packages during active search
        // unless the user explicitly filtered to another manager (e.g. Scoop/Choco/GitHub).
        let allow_winget_raw = matches!(self.browse_source, None | Some(PackageSourceKind::Winget));
        let include_raw = self.browse_raw_sources || (has_query && allow_winget_raw);

        let query = altair_core::CatalogQuery {
            text: self.search_text.clone(),
            category: self.browse_category,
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
        if let Ok(guard) = self.db.lock()
            && let Ok(rows) = guard.query(&query)
        {
            self.browse_results = rows;
        }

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

        apply_browse_install_filter(
            &mut self.browse_results,
            &self.installed,
            self.browse_install_filter,
            self.settings.show_installed_on_browse,
        );
    }

    /// Recomputes cached Discover rail indices and O(1) curated installed/slug lookup maps.
    pub fn refresh_discover_cache(&mut self) {
        let mut curated_by_slug = HashMap::with_capacity(self.curated_apps.len());
        let mut curated_installed_idx = Vec::with_capacity(self.curated_apps.len());
        for (ix, app) in self.curated_apps.iter().enumerate() {
            curated_by_slug.insert(app.slug.clone(), ix);
            let matched = self
                .installed
                .iter()
                .position(|inst| catalog_app_matches_installed(app, inst));
            curated_installed_idx.push(matched);
        }

        let (upgrades_refs, foss_refs, ai_refs) = crate::views::discover::select_discover_rails(
            &self.curated_apps,
            self.settings.show_installed_on_discover,
            |app| {
                curated_by_slug
                    .get(&app.slug)
                    .and_then(|&ix| curated_installed_idx.get(ix).copied().flatten())
                    .is_some()
            },
            self.discover_refresh_seed,
        );

        let upgrades = upgrades_refs
            .into_iter()
            .filter_map(|a| curated_by_slug.get(&a.slug).copied())
            .collect();
        let foss_picks = foss_refs
            .into_iter()
            .filter_map(|a| curated_by_slug.get(&a.slug).copied())
            .collect();
        let ai_dev = ai_refs
            .into_iter()
            .filter_map(|a| curated_by_slug.get(&a.slug).copied())
            .collect();

        self.discover_rails_cache = DiscoverRailsCache {
            upgrades,
            foss_picks,
            ai_dev,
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

    /// Returns an effective GitHub `owner/repo` linked to `inst` (user custom override, then catalog).
    pub fn custom_or_catalog_github_repo(&self, inst: &InstalledApp) -> Option<String> {
        let eff_id = inst.effective_package_id();
        if let Some(custom) = self
            .settings
            .custom_github_repo_for(eff_id)
            .or_else(|| self.settings.custom_github_repo_for(&inst.id))
        {
            return Some(custom.to_string());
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
            synth.sources.github_repo = Some(repo);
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
            ]
            .into_iter()
            .flatten()
            .any(|candidate| candidate.eq_ignore_ascii_case(pid))
        })
    }

    /// Finds an active queue task for an installed application row.
    pub fn active_task_for_installed(&self, inst: &InstalledApp) -> Option<&QueueTask> {
        let eff_id = inst.effective_package_id();
        self.queue.iter().find(|t| {
            if !t.status.is_active() {
                return false;
            }
            if t.source == inst.source
                && (t.package_id.eq_ignore_ascii_case(eff_id)
                    || t.package_id.eq_ignore_ascii_case(&inst.id))
            {
                return true;
            }
            inst.catalog_slug.is_some()
                && t.app_slug == inst.catalog_slug
                && t.source == inst.source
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
        if self.settings.auto_ignore_self_updaters && app.is_self_updating {
            return false;
        }
        let id_key = app.effective_package_id();
        if self.is_recently_completed(id_key) {
            return false;
        }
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
                previous_version,
                logs: Vec::new(),
                error: None,
                created_at: Utc::now(),
                finished_at: None,
            },
        );
        id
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
        format!(
            "### Altair Diagnostics\n- **App Version:** v{} ({})\n- **Elevated:** {}\n- **Connectivity:** {} (override={})\n- **Package Managers:** {}\n- **Provider Scan Health:** {}\n- **Installed / Pending Updates:** {} / {}\n\n### Recent Queue Errors\n{}\n",
            env!("CARGO_PKG_VERSION"),
            mode,
            elevated,
            self.guard_status.connectivity.label(),
            self.offline_override,
            pms,
            scan_health,
            self.installed.len(),
            self.actionable_updates().len(),
            errors_block
        )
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
        "No matching WinGet, Scoop, or Chocolatey package ID (detected via Windows Registry)"
    }

    pub fn sync_installed_flags(&mut self) {
        let now = Instant::now();
        self.recently_completed_updates
            .retain(|_, at| now.saturating_duration_since(*at) < Duration::from_secs(45));
        let recently_completed = &self.recently_completed_updates;
        for app in &mut self.installed {
            let key = app.effective_package_id().to_string();
            if recently_completed.contains_key(&key.trim().to_ascii_lowercase()) {
                app.available_version = None;
            }
            app.is_pinned = self
                .settings
                .pinned_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&key));
            app.is_ignored = self
                .settings
                .ignored_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&key));
        }
        self.refresh_discover_cache();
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

    /// Returns a sidebar badge (`Some(1)`) when an Altair self-update is available or ready.
    pub fn has_ready_self_update_badge(&self) -> Option<usize> {
        match self.self_update {
            SelfUpdateStatus::Available(_) | SelfUpdateStatus::ReadyToInstall { .. } => Some(1),
            _ => None,
        }
    }
}

/// Checks whether a `CatalogApp` matches a search query (handling spaceless & WinGet ID forms).
pub fn catalog_app_matches_query(app: &CatalogApp, query: &str) -> bool {
    let q_lower = query.trim().to_ascii_lowercase();
    if q_lower.is_empty() {
        return true;
    }
    let q_compact: String = q_lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let name_lower = app.name.to_ascii_lowercase();
    let name_compact: String = name_lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let id_lower = app
        .sources
        .winget
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();

    name_lower.contains(&q_lower)
        || (!q_compact.is_empty() && name_compact.contains(&q_compact))
        || app.slug.to_ascii_lowercase().contains(&q_lower)
        || app.publisher.to_ascii_lowercase().contains(&q_lower)
        || id_lower.contains(&q_lower)
        || app
            .tags
            .iter()
            .any(|t| t.to_ascii_lowercase().contains(&q_lower))
}

/// Deterministic detail slug for non-curated installed applications.
pub fn installed_synthetic_slug(inst: &InstalledApp) -> String {
    let raw_key = inst.effective_package_id();
    let sanitized: String = raw_key
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("inst-{}", sanitized.trim_matches('-'))
}

/// Converts an installed system/package-manager record into a rich `CatalogApp` for App Detail.
pub fn installed_app_to_catalog_app(inst: &InstalledApp) -> CatalogApp {
    let raw_key = inst.effective_package_id();
    let slug = inst
        .catalog_slug
        .clone()
        .unwrap_or_else(|| installed_synthetic_slug(inst));

    let scope_desc = match inst.install_scope {
        Some(InstallScope::Machine) => "All Users (HKLM / Machine)",
        Some(InstallScope::User) => "Per-User (HKCU / User Profile)",
        None => "Unknown Scope",
    };
    let mut details = vec![
        format!("Source: {}", inst.source.display_name()),
        format!("Package ID: {raw_key}"),
        format!("Install Scope: {scope_desc}"),
    ];
    if !inst.installed_version.is_empty() {
        details.push(format!("Installed Version: v{}", inst.installed_version));
    }
    if let Some(avail) = &inst.available_version {
        details.push(format!("Available Update: v{avail}"));
    }
    if let Some(loc) = &inst.install_location {
        details.push(format!("Install Folder: {loc}"));
    }
    if let Some(kb) = inst.estimated_size_kb {
        details.push(format!("Estimated Footprint: {:.1} MB", kb as f64 / 1024.0));
    }

    let winget = inst
        .winget_id
        .clone()
        .or_else(|| (inst.source == PackageSourceKind::Winget).then(|| inst.id.clone()));
    let scoop = (inst.source == PackageSourceKind::Scoop).then(|| inst.id.clone());
    let choco = (inst.source == PackageSourceKind::Chocolatey).then(|| inst.id.clone());
    let mut badges = Vec::new();
    if inst.source != PackageSourceKind::Unknown {
        badges.push(BadgeKind::Verified);
    }
    if inst.install_scope == Some(InstallScope::User) {
        badges.push(BadgeKind::NoAdminRequired);
    }
    if inst.is_self_updating {
        badges.push(BadgeKind::SelfUpdating);
    }

    CatalogApp {
        slug,
        name: inst.name.clone(),
        publisher: if inst.publisher.is_empty() {
            "Installed Application".to_string()
        } else {
            inst.publisher.clone()
        },
        summary: format!(
            "Installed locally via {} ({scope_desc}).",
            inst.source.display_name()
        ),
        description: details.join(" • "),
        categories: vec!["utilities".to_string()],
        tags: vec![inst.source.display_name().to_ascii_lowercase()],
        badges,
        license: String::new(),
        homepage: String::new(),
        repository: None,
        version: inst
            .available_version
            .clone()
            .unwrap_or_else(|| inst.installed_version.clone()),
        size_mb: inst.estimated_size_kb.map(|kb| kb as f32 / 1024.0),
        installer_type: if inst.is_msi() {
            "msi".to_string()
        } else {
            String::new()
        },
        self_updating: inst.is_self_updating,
        no_admin_required: inst.install_scope == Some(InstallScope::User),
        sources: PackageSources {
            winget,
            scoop,
            choco,
            github_repo: None,
            portable_available: inst.source == PackageSourceKind::Scoop,
        },
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: 50,
        updated_at: inst.install_date.clone(),
    }
}

/// Converts a live GitHub repository search hit into a browsable & installable `CatalogApp`.
pub fn github_hit_to_catalog_app(hit: altair_pm::GitHubRepoSearchHit) -> CatalogApp {
    let slug_clean: String = hit
        .full_name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let slug = format!("gh-{}", slug_clean.trim_matches('-'));
    let summary = if hit.description.trim().is_empty() {
        format!("GitHub repository {} ({} ★)", hit.full_name, hit.stars)
    } else {
        hit.description.clone()
    };
    let mut tags = vec!["github".to_string()];
    tags.extend(hit.topics.into_iter().take(6));
    let mut badges = vec![BadgeKind::Foss];
    if hit.stars >= 500 {
        badges.push(BadgeKind::Verified);
    }
    CatalogApp {
        slug,
        name: hit.name,
        publisher: hit.owner,
        summary,
        description: format!(
            "Live GitHub repository discovery: {} ({} stars). Inspect the What's New or Sources tab to check releases & download verified Windows assets (HTTPS API — no git.exe required).",
            hit.full_name, hit.stars
        ),
        categories: vec!["utilities".to_string()],
        tags,
        badges,
        license: hit.license_spdx.unwrap_or_default(),
        homepage: hit.homepage.unwrap_or_else(|| hit.html_url.clone()),
        repository: Some(hit.html_url),
        version: String::new(),
        size_mb: None,
        installer_type: "GitHub Release".to_string(),
        self_updating: false,
        no_admin_required: false,
        sources: PackageSources {
            winget: None,
            scoop: None,
            choco: None,
            github_repo: Some(hit.full_name),
            portable_available: true,
        },
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: hit.stars.min(100_000),
        updated_at: None,
    }
}

/// Maps a live `winget search` row into a browsable & installable `CatalogApp`.
pub fn winget_hit_to_catalog_app(hit: WingetSearchHit) -> CatalogApp {
    let slug = format!(
        "wg-{}",
        hit.id.to_ascii_lowercase().replace(['.', '/', ' '], "-")
    );
    let publisher = hit
        .id
        .split('.')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("WinGet Community")
        .to_string();
    let summary = if hit.match_hint.is_empty() {
        format!("WinGet package {} ({})", hit.id, hit.source)
    } else {
        format!("WinGet package {} ({})", hit.id, hit.match_hint)
    };
    let mut tags = vec!["winget".to_string()];
    if !hit.match_hint.is_empty() {
        tags.push(hit.match_hint.clone());
    }

    CatalogApp {
        slug,
        name: if hit.name.is_empty() {
            hit.id.clone()
        } else {
            hit.name
        },
        publisher,
        summary,
        description: format!(
            "Live WinGet repository package `{}` (Source: {}). Discovered via `winget search`.",
            hit.id, hit.source
        ),
        categories: vec!["utilities".to_string()],
        tags,
        badges: Vec::new(),
        license: String::new(),
        homepage: String::new(),
        repository: None,
        version: hit.version,
        size_mb: None,
        installer_type: String::new(),
        self_updating: false,
        no_admin_required: false,
        sources: PackageSources {
            winget: Some(hit.id),
            scoop: None,
            choco: None,
            github_repo: None,
            portable_available: false,
        },
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: 10,
        updated_at: None,
    }
}

fn catalog_app_matches_installed(app: &CatalogApp, inst: &InstalledApp) -> bool {
    let wg_lower = app.sources.winget.as_deref().map(str::to_ascii_lowercase);
    let scoop_match = app.sources.scoop.as_deref().is_some_and(|sc| {
        inst.source == PackageSourceKind::Scoop
            && (inst.id.eq_ignore_ascii_case(sc)
                || sc
                    .rsplit('/')
                    .next()
                    .is_some_and(|bare| inst.id.eq_ignore_ascii_case(bare)))
    });
    let choco_match = app.sources.choco.as_deref().is_some_and(|ch| {
        inst.source == PackageSourceKind::Chocolatey && inst.id.eq_ignore_ascii_case(ch)
    });
    let github_match = app.sources.github_repo.as_deref().is_some_and(|gh| {
        inst.source == PackageSourceKind::GitHub && inst.id.eq_ignore_ascii_case(gh)
    });
    inst.catalog_slug.as_deref() == Some(app.slug.as_str())
        || (wg_lower.is_some()
            && inst.source != PackageSourceKind::Scoop
            && inst.source != PackageSourceKind::Chocolatey
            && inst.source != PackageSourceKind::GitHub
            && inst.winget_id.as_deref().map(str::to_ascii_lowercase) == wg_lower)
        || scoop_match
        || choco_match
        || github_match
        || inst.id.eq_ignore_ascii_case(&app.slug)
        || installed_synthetic_slug(inst) == app.slug
}

fn same_operation_lane(a: QueueTaskKind, b: QueueTaskKind) -> bool {
    a == b
        || matches!(
            (a, b),
            (
                QueueTaskKind::Install | QueueTaskKind::Adopt,
                QueueTaskKind::Install | QueueTaskKind::Adopt
            )
        )
}

/// Removes prior `Failed` or `Cancelled` tasks for the same package/slug and operation lane
/// when a fresh retry or re-queued operation starts.
fn prune_superseded_tasks(
    queue: &mut Vec<QueueTask>,
    app_slug: Option<&str>,
    package_id: &str,
    kind: QueueTaskKind,
) {
    queue.retain(|q| {
        let is_superseded_status = matches!(
            q.status,
            QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
        );
        let same_target = q.package_id.eq_ignore_ascii_case(package_id)
            || app_slug.is_some_and(|slug| q.app_slug.as_deref() == Some(slug));
        !(is_superseded_status && same_target && same_operation_lane(q.kind, kind))
    });
}

/// Removes finished Activity Queue entries older than `max_age_minutes` according to `scope`.
pub fn prune_expired_queue_tasks(
    queue: &mut Vec<QueueTask>,
    max_age_minutes: u32,
    scope: QueueAutoClearScope,
    now_utc: DateTime<Utc>,
) -> usize {
    if max_age_minutes == 0 {
        return 0;
    }
    let max_age = chrono::Duration::minutes(i64::from(max_age_minutes));
    let before = queue.len();
    queue.retain(|q| {
        if q.status.is_active() {
            return true;
        }
        let eligible = match scope {
            QueueAutoClearScope::CompletedOnly => q.status == QueueTaskStatus::Completed,
            QueueAutoClearScope::AllFinished => matches!(
                q.status,
                QueueTaskStatus::Completed | QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
            ),
        };
        if !eligible {
            return true;
        }
        match q.finished_at {
            Some(done_at) => now_utc.signed_duration_since(done_at) < max_age,
            None => true,
        }
    });
    before.saturating_sub(queue.len())
}

/// Formats an active-queue chip summary with the current app name, phase, progress, and multi-line tooltip.
pub fn summarize_active_queue(queue: &[QueueTask]) -> Option<ActivityChipSummary> {
    let active: Vec<&QueueTask> = queue.iter().filter(|t| t.status.is_active()).collect();
    if active.is_empty() {
        return None;
    }
    let primary = active
        .iter()
        .copied()
        .find(|t| {
            matches!(
                t.status,
                QueueTaskStatus::Downloading | QueueTaskStatus::Installing
            )
        })
        .unwrap_or(active[0]);

    let verb = match primary.status {
        QueueTaskStatus::Downloading => "Downloading",
        QueueTaskStatus::Installing => match primary.kind {
            QueueTaskKind::Install | QueueTaskKind::Adopt => "Installing",
            QueueTaskKind::Update => "Updating",
            QueueTaskKind::Uninstall => "Uninstalling",
        },
        QueueTaskStatus::Queued => "Queued",
        _ => "Running",
    };
    let total = active.len();
    let short_name = truncate_chip_name(&primary.app_name, 20);
    let pct_part = if primary.progress >= 1.0 {
        format!(" {:.0}%", primary.progress.clamp(0.0, 100.0))
    } else {
        String::new()
    };

    let label = if total == 1 {
        if primary.status == QueueTaskStatus::Queued {
            format!("Queued: {short_name}")
        } else {
            format!("{verb} {short_name}{pct_part}")
        }
    } else {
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
        format!("{verb} {short_name} ({running}/{total}{pct_part})")
    };

    let mut tip_lines = vec![format!(
        "Current: {verb} {} ({})",
        primary.app_name,
        primary.source.display_name()
    )];
    if let Some(detail) = primary
        .logs
        .last()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        tip_lines.push(detail.to_string());
    }
    if total > 1 {
        let queued_n = active
            .iter()
            .filter(|t| t.status == QueueTaskStatus::Queued)
            .count();
        tip_lines.push(format!(
            "{total} active queue item(s) total ({queued_n} waiting)"
        ));
    }
    tip_lines.push("Click to open Activity Queue".to_string());

    Some(ActivityChipSummary {
        label,
        tooltip: tip_lines.join("\n"),
        active_count: total,
    })
}

fn truncate_chip_name(name: &str, max_chars: usize) -> String {
    let trimmed = name.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let prefix: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{prefix}…")
}

/// Merges saved per-app overrides from `app.slug` (e.g. `preferred_source`) and `active_pkg_id`.
pub fn saved_options_from_settings(
    settings: &AltairSettings,
    app: &CatalogApp,
    active_pkg_id: &str,
) -> Option<altair_core::PackageInstallOptions> {
    let slug_opts = settings.package_options_for(&app.slug);
    let id_opts = settings.package_options_for(active_pkg_id);
    match (slug_opts, id_opts) {
        (None, None) => None,
        (Some(s), None) => (!s.is_empty()).then(|| s.clone()),
        (None, Some(i)) => (!i.is_empty()).then(|| i.clone()),
        (Some(s), Some(i)) => {
            let mut merged = i.clone();
            if merged.preferred_source.is_none() {
                merged.preferred_source = s.preferred_source;
            }
            (!merged.is_empty()).then_some(merged)
        }
    }
}

fn settings_source_enabled(settings: &AltairSettings, kind: PackageSourceKind) -> bool {
    match kind {
        PackageSourceKind::Winget => settings.enable_winget,
        PackageSourceKind::Scoop => settings.enable_scoop,
        PackageSourceKind::Chocolatey => settings.enable_chocolatey,
        PackageSourceKind::GitHub => settings.enable_github_releases,
        PackageSourceKind::Unknown => false,
    }
}

/// Resolves the active `(PackageSourceKind, package_id)` for installing `app` under `settings`.
pub fn resolve_install_source_with_settings(
    settings: &AltairSettings,
    app: &CatalogApp,
    prefer_scoop: bool,
) -> Option<(PackageSourceKind, String)> {
    if (prefer_scoop || settings.prefer_portable_scoop)
        && settings.enable_scoop
        && let Some(scoop_id) = &app.sources.scoop
    {
        return Some((PackageSourceKind::Scoop, scoop_id.clone()));
    }

    let preferred_override = settings
        .package_options_for(&app.slug)
        .and_then(|o| o.preferred_source)
        .or_else(|| {
            app.sources
                .preferred(&settings.source_priority)
                .and_then(|(_, id)| settings.package_options_for(id))
                .and_then(|o| o.preferred_source)
        });

    if let Some(src) = preferred_override
        && settings_source_enabled(settings, src)
        && let Some(id) = app.sources.id_for(src)
    {
        return Some((src, id.to_string()));
    }

    for &kind in &settings.source_priority {
        if settings_source_enabled(settings, kind)
            && let Some(id) = app.sources.id_for(kind)
        {
            return Some((kind, id.to_string()));
        }
    }
    for kind in [
        PackageSourceKind::Winget,
        PackageSourceKind::Scoop,
        PackageSourceKind::GitHub,
        PackageSourceKind::Chocolatey,
    ] {
        if settings_source_enabled(settings, kind)
            && let Some(id) = app.sources.id_for(kind)
        {
            return Some((kind, id.to_string()));
        }
    }
    app.sources
        .preferred(&settings.source_priority)
        .map(|(k, id)| (k, id.to_string()))
}

/// Returns the next enabled alternate `(PackageSourceKind, package_id)` if `failed_source` fails.
pub fn fallback_install_source_with_settings(
    settings: &AltairSettings,
    app: &CatalogApp,
    failed_source: PackageSourceKind,
) -> Option<(PackageSourceKind, String)> {
    for &kind in &settings.source_priority {
        if kind != failed_source
            && settings_source_enabled(settings, kind)
            && let Some(id) = app.sources.id_for(kind)
        {
            return Some((kind, id.to_string()));
        }
    }
    for kind in [
        PackageSourceKind::Winget,
        PackageSourceKind::Scoop,
        PackageSourceKind::GitHub,
        PackageSourceKind::Chocolatey,
    ] {
        if kind != failed_source
            && settings_source_enabled(settings, kind)
            && let Some(id) = app.sources.id_for(kind)
        {
            return Some((kind, id.to_string()));
        }
    }
    None
}

/// Immediately updates `installed` entries for a completed queue item prior to full PM re-scan.
pub fn apply_completed_update_to_installed(
    installed: &mut [InstalledApp],
    package_id: &str,
    kind: QueueTaskKind,
) {
    for inst in installed {
        let matches = inst.effective_package_id().eq_ignore_ascii_case(package_id)
            || inst.id.eq_ignore_ascii_case(package_id);
        if matches {
            if kind == QueueTaskKind::Update
                && let Some(new_ver) = inst.available_version.take()
            {
                inst.installed_version = new_ver;
            } else {
                inst.available_version = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            progress: 0.0,
            speed_mbps: None,
            previous_version: None,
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
        let removed =
            prune_expired_queue_tasks(&mut q, 15, QueueAutoClearScope::CompletedOnly, now);
        assert_eq!(removed, 1);
        let ids: Vec<u64> = q.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![2, 3, 4]);

        let removed_all =
            prune_expired_queue_tasks(&mut q, 15, QueueAutoClearScope::AllFinished, now);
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
            winget_id: Some("Mozilla.Firefox".into()),
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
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
            winget_id: Some("Adobe.Acrobat.Reader.64-bit".into()),
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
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
            fallback_install_source_with_settings(&settings, &app, PackageSourceKind::GitHub)
                .unwrap();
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
            winget_id: Some("Vendor.One".into()),
            catalog_slug: Some("app-one".into()),
            install_location: None,
            uninstall_command: None,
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
}
