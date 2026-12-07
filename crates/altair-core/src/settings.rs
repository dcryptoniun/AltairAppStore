use crate::error::Result;
use crate::models::PackageSourceKind;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Preferred installation scope passed to WinGet / installers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallScope {
    #[default]
    User,
    Machine,
}

impl InstallScope {
    pub const fn as_winget_arg(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Machine => "machine",
        }
    }
}

/// Preferred CPU architecture for package installers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetArch {
    #[default]
    Auto,
    X64,
    Arm64,
    X86,
}

/// Policy governing how Altair checks, downloads, and prompts for updates to Altair itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SelfUpdateMode {
    Manual,
    Notify,
    #[default]
    AutoDownloadPrompt,
}

impl SelfUpdateMode {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Manual => "Manual Only",
            Self::Notify => "Notify Only",
            Self::AutoDownloadPrompt => "Auto-Download & Prompt",
        }
    }
}

/// Auto-update policy mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateMode {
    Manual,
    #[default]
    Notify,
    SilentAuto,
}

/// Update check schedule interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateSchedule {
    OnStartup,
    Every4Hours,
    #[default]
    Every6Hours,
    Every12Hours,
    Every24Hours,
}

impl UpdateSchedule {
    /// Human-readable display label for the update cadence.
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::OnStartup => "On Startup",
            Self::Every4Hours => "Every 4h",
            Self::Every6Hours => "Every 6h",
            Self::Every12Hours => "Every 12h",
            Self::Every24Hours => "Every 24h",
        }
    }

    /// Periodic interval in seconds (`None` for `OnStartup`).
    pub const fn interval_secs(self) -> Option<u64> {
        match self {
            Self::OnStartup => None,
            Self::Every4Hours => Some(4 * 3600),
            Self::Every6Hours => Some(6 * 3600),
            Self::Every12Hours => Some(12 * 3600),
            Self::Every24Hours => Some(24 * 3600),
        }
    }
}

/// Window backdrop surface mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackdropMode {
    #[default]
    Mica,
    Acrylic,
    Solid,
}

/// Card layout density preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardDensity {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

/// Width preset for the centered top TitleBar search input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SearchBarWidth {
    #[default]
    Compact,
    Comfortable,
    FullWidth,
}

impl SearchBarWidth {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Compact => "Compact (360px)",
            Self::Comfortable => "Comfortable (520px)",
            Self::FullWidth => "Full Width",
        }
    }
}

/// Screen corner or center-edge anchor for in-app toast notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationPlacement {
    #[default]
    TopRight,
    TopLeft,
    TopCenter,
    BottomRight,
    BottomLeft,
    BottomCenter,
}

impl NotificationPlacement {
    pub const fn all() -> [Self; 6] {
        [
            Self::TopLeft,
            Self::TopCenter,
            Self::TopRight,
            Self::BottomLeft,
            Self::BottomCenter,
            Self::BottomRight,
        ]
    }

    pub const fn display_label(self) -> &'static str {
        match self {
            Self::TopRight => "Top Right",
            Self::TopLeft => "Top Left",
            Self::TopCenter => "Top Center",
            Self::BottomRight => "Bottom Right",
            Self::BottomLeft => "Bottom Left",
            Self::BottomCenter => "Bottom Center",
        }
    }
}

/// Saved presentation mode of the main desktop window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowModeState {
    #[default]
    Windowed,
    Maximized,
    Fullscreen,
}

/// Last known non-minimized window bounds and mode persisted across runs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlacementState {
    #[serde(default)]
    pub mode: WindowModeState,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Returns `true` when compiled with Rust debug assertions (development build).
pub const fn is_debug_build() -> bool {
    cfg!(debug_assertions)
}

/// Short human-readable build channel tag (`"DEV"` or `"RELEASE"`).
pub const fn build_channel_label() -> &'static str {
    if cfg!(debug_assertions) {
        "DEV"
    } else {
        "RELEASE"
    }
}

/// Resolved filesystem paths for Altair (`%LocalAppData%\com.dc.Altair` or `AltairDev` in debug builds).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub is_portable: bool,
}

impl AppPaths {
    /// Resolves Altair directories, isolating Debug vs Release builds and honoring `altair.portable`.
    pub fn resolve() -> Result<Self> {
        Self::resolve_for_profile(is_debug_build())
    }

    /// Resolves directories explicitly for either Debug (`true`) or Release (`false`) profile.
    pub fn resolve_for_profile(debug_profile: bool) -> Result<Self> {
        if let Ok(exe_path) = std::env::current_exe()
            && let Some(exe_dir) = exe_path.parent()
            && exe_dir.join("altair.portable").exists()
        {
            let data_dir = exe_dir.join(if debug_profile { "data-dev" } else { "data" });
            let cache_dir = exe_dir.join(if debug_profile { "cache-dev" } else { "cache" });
            return Self::ensure_dirs(data_dir, cache_dir, true);
        }

        let qualifier_app = if debug_profile { "AltairDev" } else { "Altair" };
        let dirs = ProjectDirs::from("com", "dc", qualifier_app).ok_or_else(|| {
            crate::error::AltairError::Config(
                "Could not resolve Windows LocalAppData directory".into(),
            )
        })?;
        let data_dir = dirs.data_local_dir().to_path_buf();
        let cache_dir = dirs.cache_dir().to_path_buf();
        Self::ensure_dirs(data_dir, cache_dir, false)
    }

    /// Creates an isolated `AppPaths` rooted at a temporary or custom path (useful for tests).
    pub fn from_root(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref();
        Self::ensure_dirs(root.join("data"), root.join("cache"), true)
    }

    fn ensure_dirs(data_dir: PathBuf, cache_dir: PathBuf, is_portable: bool) -> Result<Self> {
        fs::create_dir_all(&data_dir)?;
        fs::create_dir_all(&cache_dir)?;
        fs::create_dir_all(cache_dir.join("icons"))?;
        fs::create_dir_all(cache_dir.join("screenshots"))?;
        fs::create_dir_all(data_dir.join("themes"))?;
        fs::create_dir_all(data_dir.join("packs"))?;
        fs::create_dir_all(data_dir.join("logs"))?;
        Ok(Self {
            data_dir,
            cache_dir,
            is_portable,
        })
    }

    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join("settings.toml")
    }

    pub fn catalog_db_path(&self) -> PathBuf {
        self.data_dir.join("catalog.sqlite")
    }

    pub fn winget_index_db_path(&self) -> PathBuf {
        self.cache_dir.join("winget_source2.db")
    }

    pub fn icons_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("icons")
    }

    pub fn screenshots_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("screenshots")
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.data_dir.join("themes")
    }

    pub fn packs_dir(&self) -> PathBuf {
        self.data_dir.join("packs")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    pub fn audit_log_path(&self) -> PathBuf {
        self.logs_dir().join("audit.jsonl")
    }

    pub fn self_update_dir(&self) -> PathBuf {
        self.cache_dir.join("self-update")
    }
}

/// Configurable global keyboard shortcuts persisted in `settings.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardShortcuts {
    pub command_palette: String,
    pub toggle_sidebar: String,
    pub refresh: String,
    pub focus_search: String,
}

impl Default for KeyboardShortcuts {
    fn default() -> Self {
        Self {
            command_palette: "ctrl+k".to_string(),
            toggle_sidebar: "ctrl+b".to_string(),
            refresh: "ctrl+r".to_string(),
            focus_search: "ctrl+f".to_string(),
        }
    }
}

impl KeyboardShortcuts {
    /// Checks whether a keystroke `(ctrl, shift, alt, key)` matches a shortcut binding like `"ctrl+b"` or `"f5"`.
    pub fn matches(binding: &str, ctrl: bool, shift: bool, alt: bool, key: &str) -> bool {
        let mut need_ctrl = false;
        let mut need_shift = false;
        let mut need_alt = false;
        let mut target_key: Option<&str> = None;

        for part in binding.split('+').map(str::trim).filter(|s| !s.is_empty()) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => need_ctrl = true,
                "shift" => need_shift = true,
                "alt" => need_alt = true,
                _ => target_key = Some(part),
            }
        }

        let Some(target) = target_key else {
            return false;
        };
        ctrl == need_ctrl
            && shift == need_shift
            && alt == need_alt
            && key.eq_ignore_ascii_case(target)
    }

    /// Matches a keybinding only when OS-reserved modifiers (`Win`/`Platform` and `Fn`) are not pressed.
    pub fn matches_unreserved(
        binding: &str,
        ctrl: bool,
        shift: bool,
        alt: bool,
        platform: bool,
        function: bool,
        key: &str,
    ) -> bool {
        if platform || function {
            return false;
        }
        Self::matches(binding, ctrl, shift, alt, key)
    }

    /// Formats a binding like `"ctrl+b"` into display casing `"Ctrl+B"`.
    pub fn format_display(binding: &str) -> String {
        binding
            .split('+')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|part| match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => "Ctrl".to_string(),
                "shift" => "Shift".to_string(),
                "alt" => "Alt".to_string(),
                other => other.to_ascii_uppercase(),
            })
            .collect::<Vec<_>>()
            .join("+")
    }
}

/// Default helper returning `true` for newly introduced opt-out boolean settings.
const fn default_true() -> bool {
    true
}

const fn default_notification_duration() -> u8 {
    5
}

const fn default_status_banner_duration() -> u8 {
    6
}

/// Which finished Activity Queue entries are eligible for automatic interval removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueueAutoClearScope {
    #[default]
    CompletedOnly,
    AllFinished,
}

impl QueueAutoClearScope {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::CompletedOnly => "Completed Only",
            Self::AllFinished => "All Finished (Incl. Failed/Cancelled)",
        }
    }
}

/// Complete user configuration persisted in `settings.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AltairSettings {
    // Appearance & Themes
    pub theme_name: String,
    pub backdrop: BackdropMode,
    pub sync_windows_accent: bool,
    pub custom_accent_hex: Option<String>,
    pub card_density: CardDensity,
    pub font_scale: f32,
    pub reduced_motion: bool,
    #[serde(default = "default_true")]
    pub respect_os_reduced_motion: bool,
    pub sidebar_collapsed: bool,
    #[serde(default)]
    pub search_bar_width: SearchBarWidth,

    // Package Managers
    pub enable_winget: bool,
    pub enable_scoop: bool,
    pub enable_chocolatey: bool,
    pub enable_github_releases: bool,
    pub source_priority: Vec<PackageSourceKind>,
    pub raw_search_all_sources: bool,

    // Auto-Updates & Smart Guards
    pub update_mode: UpdateMode,
    pub update_schedule: UpdateSchedule,
    #[serde(default)]
    pub background_scheduler_enabled: bool,
    pub pause_on_gaming_fullscreen: bool,
    pub pause_on_metered_network: bool,
    pub pause_on_low_battery: bool,
    pub quiet_hours_enabled: bool,
    pub quiet_hours_start: String,
    pub quiet_hours_end: String,
    pub auto_ignore_self_updaters: bool,

    // Install & Uninstall Defaults
    pub install_scope: InstallScope,
    pub target_arch: TargetArch,
    pub custom_install_dir: Option<String>,
    pub prefer_portable_scoop: bool,
    pub clean_uninstall_scan: bool,
    #[serde(default = "default_true")]
    pub auto_elevate_admin_packages: bool,
    #[serde(default = "default_true")]
    pub prefer_pwsh7: bool,
    #[serde(default)]
    pub enable_install_hooks: bool,
    #[serde(default)]
    pub pre_install_hook: Option<String>,
    #[serde(default)]
    pub post_install_hook: Option<String>,

    // Network, Catalog Sync & Performance
    pub max_parallel_downloads: u8,
    pub proxy_url: Option<String>,
    pub cache_limit_mb: u32,
    #[serde(default = "default_true")]
    pub auto_fetch_icons: bool,
    #[serde(default = "default_true")]
    pub auto_fetch_screenshots: bool,
    #[serde(default = "default_true")]
    pub auto_sync_remote_catalog: bool,
    #[serde(default)]
    pub catalog_manifest_url: Option<String>,
    #[serde(default)]
    pub synced_catalog_version: Option<String>,

    // System Integration & Window State
    pub start_minimized_to_tray: bool,
    pub minimize_to_tray_on_close: bool,
    #[serde(default = "default_true")]
    pub show_tray_status_badges: bool,
    pub launch_at_login: bool,
    pub toast_notifications: bool,
    #[serde(default)]
    pub notification_placement: NotificationPlacement,
    #[serde(default = "default_notification_duration")]
    pub notification_duration_secs: u8,
    #[serde(default = "default_status_banner_duration")]
    pub status_banner_duration_secs: u8,
    #[serde(default)]
    pub queue_auto_clear_minutes: u32,
    #[serde(default)]
    pub queue_auto_clear_scope: QueueAutoClearScope,
    #[serde(default)]
    pub self_update_mode: SelfUpdateMode,
    #[serde(default)]
    pub skipped_self_version: Option<String>,
    #[serde(default)]
    pub window_placement: Option<WindowPlacementState>,
    pub shortcuts: KeyboardShortcuts,

    // User state lists
    pub pinned_packages: Vec<String>,
    pub ignored_packages: Vec<String>,
    pub skipped_versions: Vec<(String, String)>,
}

impl Default for AltairSettings {
    fn default() -> Self {
        Self {
            theme_name: "Altair Midnight (OLED)".to_string(),
            backdrop: BackdropMode::Mica,
            sync_windows_accent: false,
            custom_accent_hex: None,
            card_density: CardDensity::Comfortable,
            font_scale: 1.0,
            reduced_motion: false,
            respect_os_reduced_motion: true,
            sidebar_collapsed: false,
            search_bar_width: SearchBarWidth::Compact,

            enable_winget: true,
            enable_scoop: true,
            enable_chocolatey: false,
            enable_github_releases: true,
            source_priority: vec![
                PackageSourceKind::Winget,
                PackageSourceKind::Scoop,
                PackageSourceKind::GitHub,
                PackageSourceKind::Chocolatey,
            ],
            raw_search_all_sources: false,

            update_mode: UpdateMode::Notify,
            update_schedule: UpdateSchedule::Every6Hours,
            background_scheduler_enabled: false,
            pause_on_gaming_fullscreen: true,
            pause_on_metered_network: true,
            pause_on_low_battery: true,
            quiet_hours_enabled: false,
            quiet_hours_start: "23:00".to_string(),
            quiet_hours_end: "08:00".to_string(),
            auto_ignore_self_updaters: true,

            install_scope: InstallScope::User,
            target_arch: TargetArch::Auto,
            custom_install_dir: None,
            prefer_portable_scoop: false,
            clean_uninstall_scan: true,
            auto_elevate_admin_packages: true,
            prefer_pwsh7: true,
            enable_install_hooks: false,
            pre_install_hook: None,
            post_install_hook: None,

            max_parallel_downloads: 3,
            proxy_url: None,
            cache_limit_mb: 512,
            auto_fetch_icons: true,
            auto_fetch_screenshots: true,
            auto_sync_remote_catalog: true,
            catalog_manifest_url: None,
            synced_catalog_version: None,

            start_minimized_to_tray: false,
            minimize_to_tray_on_close: true,
            show_tray_status_badges: true,
            launch_at_login: true,
            toast_notifications: true,
            notification_placement: NotificationPlacement::TopRight,
            notification_duration_secs: 5,
            status_banner_duration_secs: 6,
            queue_auto_clear_minutes: 0,
            queue_auto_clear_scope: QueueAutoClearScope::CompletedOnly,
            self_update_mode: SelfUpdateMode::AutoDownloadPrompt,
            skipped_self_version: None,
            window_placement: None,
            shortcuts: KeyboardShortcuts::default(),

            pinned_packages: Vec::new(),
            ignored_packages: Vec::new(),
            skipped_versions: Vec::new(),
        }
    }
}

impl AltairSettings {
    /// Returns `font_scale` safely clamped to the supported UI range (`0.90..=1.15`).
    pub fn sanitized_font_scale(&self) -> f32 {
        if self.font_scale.is_finite() {
            self.font_scale.clamp(0.90, 1.15)
        } else {
            1.0
        }
    }

    /// Returns toast auto-hide duration in seconds (`2..=15`).
    pub fn sanitized_notification_duration(&self) -> u64 {
        u64::from(self.notification_duration_secs.clamp(2, 15))
    }

    /// Returns top status banner auto-dismiss duration (`None` = stay until dismissed manually).
    pub fn sanitized_status_banner_duration(&self) -> Option<u64> {
        if self.status_banner_duration_secs == 0 {
            None
        } else {
            Some(u64::from(self.status_banner_duration_secs.clamp(2, 30)))
        }
    }

    /// Loads settings from `path`, returning defaults if the file does not exist yet.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            let defaults = Self::default();
            defaults.save(path)?;
            return Ok(defaults);
        }
        let raw = fs::read_to_string(path)?;
        Ok(toml::from_str(&raw)?)
    }

    /// Saves settings atomically via a temporary file rename.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("toml.tmp");
        fs::write(&tmp_path, serialized)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }
}
