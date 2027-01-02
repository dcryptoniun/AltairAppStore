use super::matching::catalog_app_matches_installed;
use crate::toasts::ToastItem;
use altair_catalog::{CatalogDb, CatalogStats};
use altair_core::{
    AltairBundle, AltairSettings, AltairThemeDef, AppPaths, AuditCategory, AuditLevel,
    AuditLogEntry, BundleAppEntry, CatalogApp, CatalogSort, CatalogTaxonomy, InstalledApp,
    Localizer, PackageSourceKind, QueueTask, QueueTaskKind, StarterPack,
};
use altair_pm::{
    GitHubReleaseInfo, GuardStatus, LeftoverEntry, PackageUpdateInfo, SelfUpdateRelease,
};
use chrono::{DateTime, Utc};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Cached Discover storefront rail selections and installed-app index lookups.
#[derive(Debug, Clone, Default)]
pub struct DiscoverRailsCache {
    pub collections: Vec<(String, Vec<usize>)>,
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
    Cleaner,
    Debloater,
    Recovery,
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
    Backup,
    Shortcuts,
}

impl SettingsTab {
    pub const fn all() -> [Self; 7] {
        [
            Self::General,
            Self::Appearance,
            Self::UpdatesGuards,
            Self::PackagesHooks,
            Self::LogsQueue,
            Self::Backup,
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
                "WinGet/Scoop/Chocolatey status & installer, scope, catalog feeds, proxy, cache, and hooks"
            }
            Self::LogsQueue => {
                "Activity Queue auto-removal interval and persistent Audit Log controls"
            }
            Self::Backup => {
                "Scheduled backups, UniGetUI .ubundle export/restore, retention limits, and Gist sync"
            }
            Self::Shortcuts => "Custom keybindings and quick navigation reference",
        }
    }
}

/// Sub-filter for the canonical Ignore List view inside Library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IgnoreListFilter {
    #[default]
    All,
    IgnoredApps,
    SkippedVersions,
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

/// Semantic severity for the top workspace status banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BannerSeverity {
    #[default]
    Info,
    #[allow(dead_code)]
    Success,
    Warning,
    Error,
}

/// Optional contextual action button displayed on the top workspace status banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerAction {
    OpenQueue,
    RetryFailedAdmin,
}

/// Top workspace status banner with optional auto-dismiss timer, smooth hover pause,
/// and GPU-paced progress animation epoch.
#[derive(Debug, Clone)]
pub struct StatusBannerState {
    pub id: u64,
    pub message: String,
    pub severity: BannerSeverity,
    pub action: Option<BannerAction>,
    pub duration_secs: Option<u64>,
    pub hovered: bool,
    pub elapsed_accum: Duration,
    pub active_since: Option<Instant>,
    /// Incremented whenever the banner is created or unhovered so GPUI replays the
    /// smooth `with_animation` countdown bar from the exact remaining fraction.
    pub resume_epoch: u64,
}

impl StatusBannerState {
    #[cfg(test)]
    pub fn new(id: u64, message: String, duration_secs: Option<u64>, now: Instant) -> Self {
        Self::new_typed(id, message, BannerSeverity::Info, None, duration_secs, now)
    }

    pub fn new_typed(
        id: u64,
        message: String,
        severity: BannerSeverity,
        action: Option<BannerAction>,
        duration_secs: Option<u64>,
        now: Instant,
    ) -> Self {
        Self {
            id,
            message,
            severity,
            action,
            duration_secs,
            hovered: false,
            elapsed_accum: Duration::ZERO,
            active_since: duration_secs.map(|_| now),
            resume_epoch: 0,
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
            self.resume_epoch = self.resume_epoch.wrapping_add(1);
        }
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        self.elapsed_accum
            + self
                .active_since
                .map(|since| now.saturating_duration_since(since))
                .unwrap_or(Duration::ZERO)
    }

    /// Returns exact remaining duration before expiration, or `None` for pinned banners.
    pub fn remaining_duration(&self, now: Instant) -> Option<Duration> {
        let secs = self.duration_secs?;
        let total = Duration::from_secs(secs.max(1));
        Some(total.saturating_sub(self.elapsed(now)))
    }

    /// Returns fraction remaining (`0.0..=1.0`) for visual countdown strip rendering.
    pub fn remaining_fraction(&self, now: Instant) -> Option<f32> {
        let secs = self.duration_secs?;
        let total = Duration::from_secs(secs.max(1)).as_secs_f32();
        let remaining = (1.0 - (self.elapsed(now).as_secs_f32() / total)).clamp(0.0, 1.0);
        Some(remaining)
    }

    /// Returns `true` when non-hovered banner lifetime has elapsed.
    #[cfg(test)]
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
    Favorites,
    Managed,
    Unmanaged,
    Pinned,
    Ignored,
    SelfUpdating,
    Duplicates,
    LargeCache,
}

/// Sort options for the Library (Installed Apps) screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySort {
    #[default]
    NameAsc,
    SizeDesc,
    SizeAsc,
    CacheDesc,
}

/// Ecosystem scope filter separating desktop/Store managers from global developer tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceScopeFilter {
    #[default]
    All,
    Desktop,
    DevTools,
}

impl SourceScopeFilter {
    pub fn matches(self, source: PackageSourceKind) -> bool {
        match self {
            Self::All => true,
            Self::Desktop => !source.is_dev_tool(),
            Self::DevTools => source.is_dev_tool(),
        }
    }
}

/// Filter chips on the Windows Startup Apps Manager screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartupFilter {
    #[default]
    All,
    Enabled,
    Disabled,
    Admin,
    Missing,
}

/// Primary sort column for the Windows Startup Apps Manager list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartupSortMode {
    #[default]
    Name,
    Status,
    Scope,
    Location,
}

impl StartupSortMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "Sort: Name",
            Self::Status => "Sort: Status",
            Self::Scope => "Sort: Scope",
            Self::Location => "Sort: Source",
        }
    }
}

/// Sort order for the Updates screen table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateSortMode {
    #[default]
    Priority,
    Name,
    SizeDesc,
    Source,
}

impl UpdateSortMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Priority => "Priority",
            Self::Name => "Name A–Z",
            Self::SizeDesc => "Size ↓",
            Self::Source => "Source",
        }
    }
}

/// Interactive UAC elevation filter toggled from the Updates summary strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateElevationFilter {
    #[default]
    All,
    SilentOnly,
    AdminOnly,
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
    pub update_source: PackageSourceKind,
    pub installed_version: String,
    pub available_version: String,
    pub scope: Option<altair_core::InstallScope>,
    pub target_location: Option<String>,
    pub location_preserved: bool,
    pub location_locked: bool,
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
    NavigateBack,
    OverlayHoldKey,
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
    pub spotlight_paused: bool,
    pub spotlight_manual_interaction_at: Option<std::time::Instant>,
    pub spotlight_slide_dir: i8,
    pub spotlight_anim_gen: u64,
    pub active_pack_preview_slug: Option<String>,
    pub pack_preview_selected: HashSet<String>,
    pub shortcut_overlay_active: bool,
    pub donation_banner_dismissed_session: bool,
    pub command_palette_open: bool,
    pub onboarding_open: bool,
    pub onboarding_step: u8,
    pub terminal_drawer_open: bool,
    pub terminal_task_filter: Option<u64>,
    pub queue_filter: QueueFilter,
    pub discover_refresh_seed: u64,

    // Browse filters
    pub browse_category: Option<String>,
    pub filter_foss: bool,
    pub filter_portable: bool,
    pub filter_no_admin: bool,
    pub filter_verified: bool,
    pub filter_no_telemetry: bool,
    pub filter_self_updating: bool,
    pub browse_install_filter: BrowseInstallFilter,
    pub browse_favorites_only: bool,
    pub favorites_first: bool,
    pub discover_favorites_collapsed: bool,
    pub browse_source: Option<PackageSourceKind>,
    pub browse_sort: CatalogSort,
    pub browse_raw_sources: bool,
    pub update_provider_filter: Option<PackageSourceKind>,
    pub update_scope_filter: SourceScopeFilter,
    pub update_elevation_filter: UpdateElevationFilter,
    pub update_sort_mode: UpdateSortMode,
    pub updates_filter_text: String,

    // App Detail & Updates UI state
    pub detail_tab: AppDetailTab,
    pub release_notes: HashMap<String, GitHubReleaseInfo>,
    pub release_notes_errors: HashMap<String, String>,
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
    pub taxonomy: CatalogTaxonomy,
    pub curated_apps: Vec<CatalogApp>,
    pub browse_results: Vec<CatalogApp>,
    pub browse_catalog_failed: bool,
    pub browse_filter_seq: u64,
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
    pub prefetching_icons: bool,
    pub failed_icon_slugs: HashSet<String>,
    pub cached_screenshots: HashMap<String, Vec<std::path::PathBuf>>,
    pub loading_screenshots: Option<String>,
    pub fetched_descriptions: HashMap<String, String>,
    pub readme_descriptions: HashMap<String, String>,
    pub discovered_github_repos: HashMap<String, String>,
    pub loading_descriptions: HashSet<String>,
    pub category_counts: HashMap<String, usize>,
    pub catalog_stats: CatalogStats,
    pub installed: Vec<InstalledApp>,
    pub updates: Vec<PackageUpdateInfo>,
    pub scan_report: altair_pm::InventoryScanReport,
    pub provider_partitions: HashMap<PackageSourceKind, altair_pm::ProviderScanPartition>,
    pub retrying_provider: Option<PackageSourceKind>,
    pub inventory_scan_gen: u64,
    pub checking_all_github_repos: bool,
    pub github_token_configured: bool,
    pub backup_gist_token_configured: bool,
    pub github_rate_limit_info: Option<String>,
    pub pending_update_plan: Option<Vec<UpdatePlanEntry>>,
    pub guard_status: GuardStatus,
    pub offline_override: bool,
    pub running_processes: HashSet<String>,
    pub running_app_keys: HashSet<(PackageSourceKind, String)>,
    pub startup_apps: Vec<altair_pm::StartupAppEntry>,
    pub startup_filter: StartupFilter,
    pub startup_sort: StartupSortMode,
    pub startup_sort_desc: bool,
    pub startup_show_hidden: bool,
    pub loading_startup_apps: bool,
    pub confirm_delete_startup: Option<altair_pm::StartupAppEntry>,
    pub confirm_delete_startup_batch: Option<(String, Vec<altair_pm::StartupAppEntry>)>,
    pub auto_update_startup_done: bool,
    pub last_auto_check_at: Option<DateTime<Utc>>,
    pub library_filter: LibraryFilter,
    pub library_scope_filter: SourceScopeFilter,
    pub library_drive_filter: Option<String>,
    pub library_folders_panel_open: bool,
    pub library_external_panel_open: bool,
    pub external_source_selected: altair_pm::ExternalReleaseSource,
    pub external_busy_ids: HashSet<String>,
    pub external_adding: bool,
    pub detected_drives: Vec<altair_pm::DetectedDrive>,
    pub drive_scan_summary: Option<altair_pm::DriveScanSummary>,
    pub library_show_all: bool,
    pub library_show_uninstalled_favorites: bool,
    pub favorite_keys: HashSet<String>,
    pub ignore_list_filter: IgnoreListFilter,
    pub updates_health_expanded: bool,
    pub expanded_queue_errors: HashSet<u64>,
    pub duplicate_groups: Vec<altair_pm::DuplicateAppGroup>,
    pub duplicate_preserve_appdata: bool,
    pub dismissed_duplicate_groups: HashSet<String>,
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
    pub live_search_generation: Arc<()>,
    pub searching_github: bool,
    pub live_github_query: String,
    pub live_github_results: Vec<CatalogApp>,
    pub live_github_error: Option<String>,
    pub github_search_generation: Arc<()>,
    pub searching_dev_tools: bool,
    pub live_dev_tool_query: String,
    pub live_dev_tool_results: Vec<CatalogApp>,
    pub live_dev_tool_error: Option<String>,
    pub dev_tool_search_generation: Arc<()>,
    pub registry_github_hints: HashMap<String, String>,
    pub github_repo_statuses: HashMap<String, String>,
    pub checking_github_repo: Option<String>,
    pub support_faq_expanded: Option<usize>,
    pub last_refresh_at: Option<String>,
    pub capturing_shortcut: Option<ShortcutAction>,
    pub settings_tab: SettingsTab,
    pub settings_search_query: String,
    pub show_all_runtime_paths: bool,
    pub show_pat_setup_guide: bool,
    pub cache_usage_bytes: Option<u64>,
    pub testing_hook: bool,
    pub hook_test_output: Option<(bool, String)>,
    pub settings_recovery_warning: Option<String>,
    pub settings_save_error: Mutex<Option<String>>,
    pub dismissed_dep_banners: HashSet<String>,
    pub status_banner: Option<StatusBannerState>,
    pub next_banner_id: u64,
    pub cleanup_preview: Option<(String, Vec<LeftoverEntry>)>,
    pub uninstall_confirm_prompt: Option<UninstallConfirmPrompt>,
    pub deep_cleanup_preview: Option<altair_pm::uninstaller::DeepUninstallScanResult>,
    pub show_risky_leftovers: bool,
    pub interactive_fallback_queue: Vec<InteractiveFallbackItem>,
    pub uninstall_backup_sessions: Vec<altair_pm::uninstaller::UninstallBackupSession>,
    pub scanning_program_orphans: bool,
    pub program_files_orphans: Vec<altair_pm::uninstaller::OrphanProgramDir>,
    pub program_files_orphans_open: bool,
    pub restore_points_status: Option<altair_pm::uninstaller::SystemRestoreStatus>,
    pub loading_restore_points: bool,
    pub creating_restore_point: bool,
    pub deleting_restore_point: Option<u32>,
    pub confirm_delete_rp: Option<u32>,
    pub debloat: DebloatUiState,
    pub cleaner: CleanerUiState,
    pub library_sort: LibrarySort,
    pub footprint_cache: HashMap<String, altair_core::AppFootprint>,
    pub footprint_scanning: bool,
    pub footprint_progress: (usize, usize),
    pub footprint_drawer_app_id: Option<String>,
    pub footprint_cleaning_app_id: Option<String>,
    pub footprint_auto_started: bool,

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
    pub pending_self_update_after_queue: bool,
    pub remote_changelog: Option<String>,
    pub github_contributors: Vec<altair_core::GitHubContributor>,
    pub loading_contributors: bool,
    pub contributors_error: Option<String>,
    pub about_changelog_expanded: bool,
    pub about_libraries_expanded: bool,
    pub syncing_remote_catalog: bool,
    pub backing_up_now: bool,
    pub uploading_backup_gist: bool,
    pub synthesized_detail_apps: HashMap<String, CatalogApp>,
    pub screen_anim_gen: u64,
    pub os_reduced_motion: bool,
    pub toasts: Vec<ToastItem>,
    pub next_toast_id: u64,

    // Queue & logs
    pub queue: Vec<QueueTask>,
    pub queue_history: Vec<QueueTask>,
    pub queue_history_expanded: bool,
    pub next_task_id: u64,
    pub queue_paused: bool,
    pub queue_gate: Arc<QueueConcurrencyGate>,
    pub terminal_auto_scroll: bool,
    pub terminal_active_only: bool,
    pub terminal_errors_only: bool,
    pub terminal_search_text: String,
    pub terminal_scope_selected: bool,
    pub terminal_resize_drag_start: Option<(f32, f32)>,
}

#[derive(Debug)]
struct GateInner {
    limit: usize,
    active: usize,
}

/// Dynamic concurrency gate shared by all Activity Queue workers (both normal and elevated batches).
#[derive(Debug)]
pub struct QueueConcurrencyGate {
    inner: std::sync::Mutex<GateInner>,
    watch_tx: tokio::sync::watch::Sender<u64>,
}

/// RAII permit held while a queue task or elevated batch executes.
#[derive(Debug)]
pub struct QueuePermit {
    gate: Arc<QueueConcurrencyGate>,
}

impl Drop for QueuePermit {
    fn drop(&mut self) {
        {
            let mut g = self.gate.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.active = g.active.saturating_sub(1);
        }
        self.gate.watch_tx.send_modify(|v| *v = v.wrapping_add(1));
    }
}

impl QueueConcurrencyGate {
    pub fn new(limit: u8) -> Arc<Self> {
        let (watch_tx, _) = tokio::sync::watch::channel(0u64);
        Arc::new(Self {
            inner: std::sync::Mutex::new(GateInner {
                limit: limit.clamp(1, 5) as usize,
                active: 0,
            }),
            watch_tx,
        })
    }

    pub fn set_limit(&self, limit: u8) {
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.limit = limit.clamp(1, 5) as usize;
        }
        self.watch_tx.send_modify(|v| *v = v.wrapping_add(1));
    }

    pub fn wake_waiters(&self) {
        self.watch_tx.send_modify(|v| *v = v.wrapping_add(1));
    }

    #[cfg(test)]
    pub fn limit(&self) -> usize {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).limit
    }

    #[cfg(test)]
    pub fn active(&self) -> usize {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).active
    }

    pub async fn acquire_with_flags(
        self: &Arc<Self>,
        paused_flag: &std::sync::atomic::AtomicBool,
        cancel_flag: Option<&std::sync::atomic::AtomicBool>,
    ) -> Option<QueuePermit> {
        let mut rx = self.watch_tx.subscribe();
        loop {
            if cancel_flag.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
                return None;
            }
            if paused_flag.load(std::sync::atomic::Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(150)).await;
                continue;
            }
            {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if g.active < g.limit {
                    g.active += 1;
                    return Some(QueuePermit {
                        gate: Arc::clone(self),
                    });
                }
            }
            tokio::select! {
                _ = rx.changed() => {}
                _ = tokio::time::sleep(Duration::from_millis(150)) => {}
            }
        }
    }
}

/// Builds a shared `reqwest::Client`, honoring optional user HTTP(S)/SOCKS proxy configuration
/// and blocking HTTP redirects to loopback, link-local, or private IP targets (SSRF protection).
pub fn build_http_client(proxy_url: Option<&str>) -> reqwest::Client {
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 10 {
            return attempt.error("too many redirects");
        }
        if crate::media::validate_remote_fetch_url(attempt.url().as_str(), false).is_none() {
            return attempt.error("redirect blocked by URL safety policy");
        }
        attempt.follow()
    });
    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .redirect(redirect_policy)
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
            && entry.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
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
    Completed,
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

/// Pending user decision when manually installing, updating, or uninstalling an app that is currently running.
#[derive(Debug, Clone)]
pub struct RunningAppPrompt {
    pub app_slug: Option<String>,
    pub app_name: String,
    pub package_id: String,
    pub source: PackageSourceKind,
    pub kind: QueueTaskKind,
    pub process_names: Vec<String>,
    pub interactive: bool,
    pub version: Option<String>,
    pub override_location: Option<String>,
    pub custom_args: Option<String>,
    pub preserve_appdata: bool,
    pub bulk_uninstall_targets: Vec<(Option<String>, String, String, PackageSourceKind)>,
}

/// Pre-uninstall confirmation dialog state supporting restore point, silent fallback,
/// running-process closure, leftover scan, dry-run simulation, and Force Uninstall.
#[derive(Debug, Clone)]
pub struct UninstallConfirmPrompt {
    pub targets: Vec<altair_core::InstalledApp>,
    pub total_size_kb: u64,
    pub shared_runtime_names: Vec<String>,
    pub no_remove_names: Vec<String>,
    pub create_restore_point: bool,
    pub silent_with_interactive_fallback: bool,
    pub close_running_processes: bool,
    pub scan_leftovers: bool,
    pub dry_run: bool,
    pub force_uninstall: bool,
}

/// Queued entry for an uninstall whose silent execution failed and needs interactive fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteractiveFallbackItem {
    pub app_slug: Option<String>,
    pub app_name: String,
    pub package_id: String,
    pub source: PackageSourceKind,
    pub reason: String,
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
        if !dir_entry.file_type().is_ok_and(|kind| kind.is_dir()) {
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
            .filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.len() >= 4096))
            .map(|e| e.path())
            .collect();
        files.sort();
        if !files.is_empty() {
            map.insert(slug, files);
        }
    }
    map
}

/// Focused tabs inside the Windows Debloater & Privacy Optimizer screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebloaterTab {
    #[default]
    Overview,
    Apps,
    PrivacyAi,
    SystemUi,
    Snapshots,
}

impl DebloaterTab {
    pub const fn all() -> [Self; 5] {
        [
            Self::Overview,
            Self::Apps,
            Self::PrivacyAi,
            Self::SystemUi,
            Self::Snapshots,
        ]
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview & Presets",
            Self::Apps => "Bloatware Apps",
            Self::PrivacyAi => "Privacy & AI",
            Self::SystemUi => "System & UI",
            Self::Snapshots => "Snapshots & Rollback",
        }
    }
}

/// Risk-tier filter for tweak tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebloatRiskFilter {
    #[default]
    All,
    Safe,
    Moderate,
    Advanced,
}

/// 3-way app classification filter for the Bloatware Apps tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebloatAppFilter {
    #[default]
    BloatOnly,
    Optional,
    GamingXbox,
    Protected,
    All,
}

/// Transient UI and staging state for Altair's Windows Debloater.
#[derive(Debug, Clone, Default)]
pub struct DebloatUiState {
    pub active_tab: DebloaterTab,
    pub scanning: bool,
    pub applying: bool,
    pub rolling_back_id: Option<String>,
    pub scan: Option<altair_pm::debloat::DebloatScanResult>,
    pub snapshots: Vec<altair_pm::debloat::DebloatSnapshotSummary>,
    pub drift_items: Vec<altair_pm::debloat::DriftItem>,
    pub staged_tweaks: std::collections::BTreeMap<String, bool>,
    pub staged_appx_full_names: std::collections::BTreeSet<String>,
    pub remove_all_users: bool,
    pub risk_filter: DebloatRiskFilter,
    pub app_filter: DebloatAppFilter,
    pub search_query: String,
    pub expanded_tweak_ids: std::collections::HashSet<String>,
    pub preview_plan: Option<altair_pm::debloat::DebloatExecutionPlan>,
    pub advanced_ack: bool,
    pub create_restore_point: bool,
    pub last_report: Option<altair_pm::debloat::DebloatApplyReport>,
    pub show_result_modal: bool,
    pub explorer_restart_needed: bool,
    pub active_preset_label: Option<String>,
}

impl DebloatUiState {
    pub fn staged_count(&self) -> usize {
        self.staged_tweaks.len() + self.staged_appx_full_names.len()
    }
}

/// Active tab inside the Storage & Maintenance Cleaner screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CleanerTab {
    #[default]
    Tier1PackageStore,
    Tier2WindowsJunk,
    Tier3PowerUser,
    Receipts,
}

/// Transient UI state for Altair's manual, preview-first Storage & Maintenance Cleaner.
#[derive(Debug, Clone, Default)]
pub struct CleanerUiState {
    pub active_tab: CleanerTab,
    pub scanning: bool,
    pub cleaning: bool,
    pub scan: Option<altair_core::CleanerScanReport>,
    pub expanded_categories: std::collections::HashSet<altair_core::CleanerCategoryId>,
    pub confirm_modal_open: bool,
    pub last_receipt: Option<altair_core::CleanerReceipt>,
    pub last_receipt_path: Option<std::path::PathBuf>,
    pub show_result_modal: bool,
    pub receipts: Vec<altair_core::CleanerReceipt>,
    pub expanded_receipt_ids: std::collections::HashSet<String>,
    pub age_filter_hours: u64,
}

impl CleanerUiState {
    pub fn effective_age_hours(&self) -> u64 {
        if self.age_filter_hours == 0 {
            altair_core::DEFAULT_CLEANER_AGE_HOURS
        } else {
            self.age_filter_hours
        }
    }
}
