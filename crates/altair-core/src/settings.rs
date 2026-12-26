use crate::error::Result;
use crate::models::PackageSourceKind;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// User-curated favorite/bookmark app entry persisted independently of version pins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteAppEntry {
    /// Canonical normalized identity key (matches across WinGet/Scoop/Choco/GitHub/ARP).
    pub canonical_key: String,
    /// Human-readable display name cached for offline/uninstalled display.
    pub display_name: String,
    /// Optional catalog slug (for curated apps / `altair://app/<slug>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_slug: Option<String>,
    /// Preferred provider for 1-click reinstall from Favorites.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_source: Option<PackageSourceKind>,
    /// Provider package ID for 1-click reinstall from Favorites.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_id: Option<String>,
    /// UTC ISO-8601 timestamp when favorited.
    #[serde(default)]
    pub added_at_utc: String,
}

/// Custom user-specified executable overrides for Windows package managers & runtime tools.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolCustomPaths {
    pub winget: Option<String>,
    pub pwsh7: Option<String>,
    pub scoop: Option<String>,
    pub chocolatey: Option<String>,
    pub git: Option<String>,
    pub node: Option<String>,
    pub npm: Option<String>,
    pub pipx: Option<String>,
    pub uv: Option<String>,
    pub dotnet: Option<String>,
    pub cargo: Option<String>,
    pub bun: Option<String>,
    pub pip: Option<String>,
    pub vcpkg: Option<String>,
}

/// Policy controlling which drives are auto-scanned for installed & portable applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DriveScanMode {
    SystemOnly,
    #[default]
    AllFixedDrives,
    SelectedDrives,
    AllFixedAndRemovable,
}

impl DriveScanMode {
    pub const fn all() -> [Self; 4] {
        [
            Self::SystemOnly,
            Self::AllFixedDrives,
            Self::SelectedDrives,
            Self::AllFixedAndRemovable,
        ]
    }

    pub const fn display_label(self) -> &'static str {
        match self {
            Self::SystemOnly => "System Drive Only (C:)",
            Self::AllFixedDrives => "All Fixed Drives",
            Self::SelectedDrives => "Selected Drives",
            Self::AllFixedAndRemovable => "Fixed + Removable (USB)",
        }
    }
}

/// Policy controlling safety backups taken before updating portable apps in-place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PortableUpdateBackupMode {
    Off,
    #[default]
    DataOnly,
    FullSnapshot,
}

impl PortableUpdateBackupMode {
    pub const fn all() -> [Self; 3] {
        [Self::Off, Self::DataOnly, Self::FullSnapshot]
    }

    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::DataOnly => "User Data Only",
            Self::FullSnapshot => "Full Folder Snapshot",
        }
    }
}

fn default_scan_depth() -> u8 {
    2
}

/// User-configured custom folder root scanned for installed, portable, and orphaned apps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomScanFolder {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_scan_depth")]
    pub max_depth: u8,
    #[serde(default = "default_true")]
    pub scan_portable_apps: bool,
    #[serde(default = "default_true")]
    pub scan_install_receipts: bool,
    #[serde(default = "default_true")]
    pub scan_for_orphans: bool,
}

impl Default for CustomScanFolder {
    fn default() -> Self {
        Self {
            path: String::new(),
            label: None,
            enabled: true,
            max_depth: default_scan_depth(),
            scan_portable_apps: true,
            scan_install_receipts: true,
            scan_for_orphans: true,
        }
    }
}

impl CustomScanFolder {
    pub fn new(path: impl Into<String>, label: Option<String>) -> Self {
        Self {
            path: path.into().trim().to_string(),
            label: label
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            ..Self::default()
        }
    }

    pub fn sanitized_depth(&self) -> u8 {
        self.max_depth.clamp(1, 5)
    }
}

/// Manually registered application folder or portable executable pinned inside Library.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomAppEntry {
    pub id: String,
    pub name: String,
    pub install_location: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe_path: Option<String>,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub winget_id: Option<String>,
    #[serde(default)]
    pub preserve_data_patterns: Vec<String>,
    #[serde(default)]
    pub added_at_utc: String,
}

/// User-tracked external release entry (GitLab, Gitea/Forgejo/Codeberg, itch.io, or Dolphin).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackedExternalApp {
    pub id: String,
    pub name: String,
    /// Source slug: `"gitlab"`, `"gitea"`, `"itchio"`, or `"dolphin"`.
    pub source: String,
    pub target: String,
    #[serde(default)]
    pub installed_version: Option<String>,
    #[serde(default)]
    pub latest_version: Option<String>,
    #[serde(default)]
    pub latest_published_at: Option<String>,
    #[serde(default)]
    pub latest_page_url: Option<String>,
    #[serde(default)]
    pub latest_asset_name: Option<String>,
    #[serde(default)]
    pub latest_asset_url: Option<String>,
    #[serde(default)]
    pub latest_notes: Option<String>,
    #[serde(default)]
    pub preferred_asset_substr: Option<String>,
    #[serde(default)]
    pub install_location: Option<String>,
    #[serde(default)]
    pub browser_only: bool,
    #[serde(default)]
    pub last_checked_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

impl TrackedExternalApp {
    /// Returns `true` when a known `latest_version` differs from / exceeds `installed_version`.
    pub fn has_update(&self) -> bool {
        let Some(latest) = self
            .latest_version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return false;
        };
        let Some(inst) = self
            .installed_version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return false;
        };
        match crate::identity::compare_versions_clean(inst, latest) {
            crate::identity::VersionComparison::Newer => true,
            crate::identity::VersionComparison::Equal
            | crate::identity::VersionComparison::Older => false,
            crate::identity::VersionComparison::Incomparable => !inst.eq_ignore_ascii_case(latest),
        }
    }
}

/// Default relative folder/file patterns preserved untouched during in-place portable updates.
pub fn default_portable_preserve_patterns() -> Vec<String> {
    [
        "data",
        "config",
        "configs",
        "settings",
        "profiles",
        "profile",
        "user",
        "userdata",
        "plugins",
        "extensions",
        "themes",
        "saves",
        "backup",
        "backups",
        "*.ini",
        "*.cfg",
        "*.conf",
        "*.toml",
        "*.db",
        "*.sqlite",
        "*.sqlite3",
        "portable.txt",
        "portable.dat",
        "altair-portable.json",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

/// Persistent per-package install/upgrade overrides remembered across future updates.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PackageInstallOptions {
    pub preferred_source: Option<PackageSourceKind>,
    pub prefer_portable: bool,
    pub scope: Option<InstallScope>,
    pub arch: Option<TargetArch>,
    pub custom_location: Option<String>,
    pub custom_args: Option<String>,
    pub skip_hash_check: bool,
    pub no_desktop_shortcut: bool,
    pub no_start_menu_shortcuts: bool,
    pub interactive: bool,
    #[serde(default)]
    pub lock_location: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preserve_data_on_update: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portable_backup_mode: Option<PortableUpdateBackupMode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_preserve_patterns: Vec<String>,
}

impl PackageInstallOptions {
    /// Returns `true` when all fields match clean empty defaults (so an entry can be pruned).
    pub fn is_empty(&self) -> bool {
        self.preferred_source.is_none()
            && !self.prefer_portable
            && self.scope.is_none()
            && self.arch.is_none()
            && self
                .custom_location
                .as_deref()
                .map(str::trim)
                .is_none_or(str::is_empty)
            && self
                .custom_args
                .as_deref()
                .map(str::trim)
                .is_none_or(str::is_empty)
            && !self.skip_hash_check
            && !self.no_desktop_shortcut
            && !self.no_start_menu_shortcuts
            && !self.interactive
            && !self.lock_location
            && self.preserve_data_on_update.is_none()
            && self.portable_backup_mode.is_none()
            && self.extra_preserve_patterns.is_empty()
    }
}

/// Preferred installation scope passed to WinGet / installers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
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

/// Scheduled frequency for automated installed-app list backups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackupSchedule {
    OnStartup,
    #[default]
    Daily,
    Every3Days,
    Weekly,
}

impl BackupSchedule {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::OnStartup => "On Startup",
            Self::Daily => "Daily (24h)",
            Self::Every3Days => "Every 3 Days",
            Self::Weekly => "Weekly",
        }
    }

    pub const fn interval_secs(self) -> Option<u64> {
        match self {
            Self::OnStartup => None,
            Self::Daily => Some(24 * 3600),
            Self::Every3Days => Some(3 * 24 * 3600),
            Self::Weekly => Some(7 * 24 * 3600),
        }
    }
}

/// Output format for scheduled & manual installed-package backups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackupFormat {
    #[default]
    Toml,
    Ubundle,
    Both,
}

impl BackupFormat {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Toml => "Altair Bundle (.toml)",
            Self::Ubundle => "UniGetUI Compatible (.ubundle)",
            Self::Both => "Both (.toml + .ubundle)",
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
            let clean_dir = strip_verbatim_prefix(exe_dir);
            let data_dir = clean_dir.join(if debug_profile { "data-dev" } else { "data" });
            let cache_dir = clean_dir.join(if debug_profile { "cache-dev" } else { "cache" });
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
        fs::create_dir_all(data_dir.join("locales"))?;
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

    /// Device-local working theme file created when editing a locked preset.
    /// Kept outside `themes_dir()` and `settings.toml` backups so it stays local to this device.
    pub fn local_custom_theme_path(&self) -> PathBuf {
        self.data_dir.join("local-custom-theme.toml")
    }

    pub fn packs_dir(&self) -> PathBuf {
        self.data_dir.join("packs")
    }

    pub fn locales_dir(&self) -> PathBuf {
        self.data_dir.join("locales")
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

    pub fn quarantine_dir(&self) -> PathBuf {
        self.data_dir.join("Quarantine")
    }

    pub fn uninstall_backups_dir(&self) -> PathBuf {
        self.data_dir.join("Backups").join("Uninstall")
    }

    pub fn debloat_snapshots_dir(&self) -> PathBuf {
        self.data_dir.join("Debloat").join("snapshots")
    }

    /// Resolves a writable staging directory for downloaded GitHub release assets.
    /// In portable mode on read-only media/folders, falls back to `%TEMP%\altair-github-releases`
    /// so installs and updates still succeed instead of failing on `Access is denied`.
    pub fn resolve_github_stage_dir(&self) -> (PathBuf, bool) {
        let preferred = self.cache_dir.join("github-releases");
        if is_dir_writable(&preferred) {
            (preferred, false)
        } else {
            (std::env::temp_dir().join("altair-github-releases"), true)
        }
    }
}

/// Strips Windows extended-length verbatim prefixes (`\\?\` and `\\?\UNC\`) from a path.
pub fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw
        .strip_prefix(r"\\?\UNC\")
        .or_else(|| raw.strip_prefix(r"\\?\unc\"))
    {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

/// Creates `dir` if missing and probes actual write access with a unique temporary file.
pub fn is_dir_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let probe = dir.join(format!(".altair_write_{}_{nonce}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn default_navigate_back() -> String {
    "alt+left".to_string()
}

/// Configurable global keyboard shortcuts persisted in `settings.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardShortcuts {
    pub command_palette: String,
    pub toggle_sidebar: String,
    pub refresh: String,
    pub focus_search: String,
    #[serde(default = "default_navigate_back")]
    pub navigate_back: String,
}

impl Default for KeyboardShortcuts {
    fn default() -> Self {
        Self {
            command_palette: "ctrl+k".to_string(),
            toggle_sidebar: "ctrl+b".to_string(),
            refresh: "ctrl+r".to_string(),
            focus_search: "ctrl+f".to_string(),
            navigate_back: default_navigate_back(),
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
const fn default_quarantine_retention_days() -> u32 {
    14
}

const fn default_hook_timeout_secs() -> u64 {
    60
}

const fn default_true() -> bool {
    true
}

const fn default_notification_duration() -> u8 {
    5
}

const fn default_status_banner_duration() -> u8 {
    6
}

const fn default_audit_log_retention_days() -> u16 {
    15
}

const fn default_diagnostic_log_retention_days() -> u16 {
    14
}

const fn default_backup_retention_count() -> u16 {
    10
}

fn default_shortcut_overlay_key() -> String {
    "ctrl".to_string()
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
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default = "default_true")]
    pub show_installed_on_discover: bool,
    #[serde(default = "default_true")]
    pub show_installed_on_browse: bool,

    // Package Managers
    pub enable_winget: bool,
    #[serde(default = "default_true")]
    pub enable_msstore: bool,
    pub enable_scoop: bool,
    pub enable_chocolatey: bool,
    pub enable_github_releases: bool,
    #[serde(default = "default_true")]
    pub enable_npm: bool,
    #[serde(default = "default_true")]
    pub enable_pipx: bool,
    #[serde(default = "default_true")]
    pub enable_uv_tool: bool,
    #[serde(default = "default_true")]
    pub enable_dotnet_tools: bool,
    #[serde(default = "default_true")]
    pub enable_cargo: bool,
    #[serde(default = "default_true")]
    pub enable_psgallery: bool,
    #[serde(default = "default_true")]
    pub enable_bun: bool,
    #[serde(default)]
    pub enable_pip: bool,
    #[serde(default)]
    pub enable_vcpkg: bool,
    #[serde(default)]
    pub dev_tools_initialized: bool,
    #[serde(default)]
    pub dev_tools_v2_initialized: bool,
    pub source_priority: Vec<PackageSourceKind>,
    pub raw_search_all_sources: bool,
    #[serde(default)]
    pub tool_custom_paths: ToolCustomPaths,

    // Auto-Updates & Smart Guards
    pub update_mode: UpdateMode,
    #[serde(default)]
    pub auto_update_on_detection: bool,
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
    #[serde(default)]
    pub check_edge_updates: bool,
    #[serde(default)]
    pub update_policy_notice_dismissed: bool,

    // Install & Uninstall Defaults
    pub install_scope: InstallScope,
    pub target_arch: TargetArch,
    pub custom_install_dir: Option<String>,
    #[serde(default = "default_true")]
    pub custom_install_append_subfolder: bool,
    #[serde(default)]
    pub portable_custom_root: Option<String>,
    #[serde(default = "default_true")]
    pub preserve_custom_location_on_update: bool,
    #[serde(default = "default_true")]
    pub auto_remember_custom_location: bool,
    #[serde(default = "default_true")]
    pub prevent_duplicate_install_on_update: bool,
    #[serde(default)]
    pub portable_update_backup_mode: PortableUpdateBackupMode,
    #[serde(default = "default_portable_preserve_patterns")]
    pub portable_preserve_data_patterns: Vec<String>,
    #[serde(default)]
    pub drive_scan_mode: DriveScanMode,
    #[serde(default)]
    pub scanned_drives: Vec<String>,
    #[serde(default)]
    pub excluded_drives: Vec<String>,
    #[serde(default = "default_true")]
    pub scan_well_known_app_dirs: bool,
    #[serde(default = "default_true")]
    pub scan_custom_dir_subfolders: bool,
    #[serde(default = "default_true")]
    pub scan_include_unregistered_exes: bool,
    #[serde(default = "default_scan_depth")]
    pub scan_folder_max_depth: u8,
    #[serde(default)]
    pub custom_scan_folders: Vec<CustomScanFolder>,
    #[serde(default)]
    pub scan_exclude_patterns: Vec<String>,
    #[serde(default)]
    pub custom_apps: Vec<CustomAppEntry>,
    #[serde(default)]
    pub tracked_external_apps: Vec<TrackedExternalApp>,
    pub prefer_portable_scoop: bool,
    #[serde(default)]
    pub no_desktop_shortcut: bool,
    #[serde(default)]
    pub no_start_menu_shortcuts: bool,
    #[serde(default)]
    pub default_interactive_installs: bool,
    #[serde(default)]
    pub default_skip_hash_check: bool,
    pub clean_uninstall_scan: bool,
    #[serde(default = "default_true")]
    pub uninstall_create_restore_point: bool,
    #[serde(default = "default_true")]
    pub uninstall_silent_fallback_interactive: bool,
    #[serde(default = "default_true")]
    pub uninstall_close_running_auto: bool,
    #[serde(default = "default_quarantine_retention_days")]
    pub uninstall_quarantine_retention_days: u32,
    #[serde(default = "default_true")]
    pub debloat_create_restore_point: bool,
    #[serde(default)]
    pub debloat_active_profile_name: Option<String>,
    #[serde(default)]
    pub debloat_last_applied_tweak_ids: Vec<String>,
    #[serde(default)]
    pub debloat_hide_protected_apps: bool,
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
    #[serde(default = "default_true")]
    pub hook_on_install: bool,
    #[serde(default = "default_true")]
    pub hook_on_update: bool,
    #[serde(default)]
    pub hook_on_uninstall: bool,
    #[serde(default = "default_true")]
    pub hook_abort_on_pre_failure: bool,
    #[serde(default = "default_hook_timeout_secs")]
    pub hook_timeout_secs: u64,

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
    #[serde(default = "default_true")]
    pub use_official_catalog: bool,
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
    #[serde(default = "default_true")]
    pub desktop_notifications: bool,
    #[serde(default = "default_true")]
    pub in_app_notifications: bool,
    #[serde(default)]
    pub notification_split_migrated: bool,
    #[serde(default)]
    pub notification_placement: NotificationPlacement,
    #[serde(default = "default_notification_duration")]
    pub notification_duration_secs: u8,
    #[serde(default = "default_status_banner_duration")]
    pub status_banner_duration_secs: u8,
    #[serde(default = "default_true")]
    pub always_show_queue_terminal: bool,
    #[serde(default)]
    pub queue_auto_clear_minutes: u32,
    #[serde(default)]
    pub queue_auto_clear_scope: QueueAutoClearScope,
    #[serde(default = "default_audit_log_retention_days")]
    pub audit_log_retention_days: u16,
    #[serde(default = "default_diagnostic_log_retention_days")]
    pub diagnostic_log_retention_days: u16,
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
    #[serde(default)]
    pub package_options: BTreeMap<String, PackageInstallOptions>,
    #[serde(default)]
    pub installer_hosts: BTreeMap<String, String>,
    /// User-linked GitHub `owner/repo` overrides (e.g. for Unmanaged Registry apps or custom forks).
    #[serde(default)]
    pub custom_github_repos: BTreeMap<String, String>,
    /// User-pinned Windows Startup entry IDs kept prioritized at the top of the Startup screen.
    #[serde(default)]
    pub pinned_startup_ids: Vec<String>,
    /// User-curated favorite/bookmark apps shown across Discover, Browse, Library, and App Detail.
    #[serde(default)]
    pub favorite_apps: Vec<FavoriteAppEntry>,

    // Installed Package List Backup (Scheduled Local + Optional GitHub Gist Cloud Sync)
    #[serde(default)]
    pub backup_enabled: bool,
    #[serde(default)]
    pub backup_schedule: BackupSchedule,
    #[serde(default)]
    pub backup_dir: Option<String>,
    #[serde(default)]
    pub backup_format: BackupFormat,
    #[serde(default = "default_true")]
    pub backup_append_timestamp: bool,
    #[serde(default)]
    pub backup_filename_prefix: Option<String>,
    #[serde(default = "default_backup_retention_count")]
    pub backup_retention_count: u16,
    #[serde(default = "default_true")]
    pub backup_include_preferences: bool,
    #[serde(default)]
    pub backup_last_run_utc: Option<String>,
    #[serde(default)]
    pub backup_gist_enabled: bool,
    #[serde(default)]
    pub backup_gist_id: Option<String>,

    // Shortcut Overlay & Solo-Dev Donation Reminders
    #[serde(default = "default_shortcut_overlay_key")]
    pub shortcut_overlay_key: String,
    #[serde(default)]
    pub donation_reminder_disabled: bool,
    #[serde(default)]
    pub donation_reminder_last_dismissed: Option<String>,
    /// Last app version whose What's New / Changelog the user opened and read.
    #[serde(default)]
    pub last_seen_changelog_version: Option<String>,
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
            language: None,
            show_installed_on_discover: true,
            show_installed_on_browse: true,

            enable_winget: true,
            enable_msstore: true,
            enable_scoop: true,
            enable_chocolatey: false,
            enable_github_releases: true,
            enable_npm: true,
            enable_pipx: true,
            enable_uv_tool: true,
            enable_dotnet_tools: true,
            enable_cargo: true,
            enable_psgallery: true,
            enable_bun: true,
            enable_pip: false,
            enable_vcpkg: false,
            dev_tools_initialized: false,
            dev_tools_v2_initialized: false,
            source_priority: vec![
                PackageSourceKind::Winget,
                PackageSourceKind::Scoop,
                PackageSourceKind::GitHub,
                PackageSourceKind::Chocolatey,
            ],
            raw_search_all_sources: false,
            tool_custom_paths: ToolCustomPaths::default(),

            update_mode: UpdateMode::Notify,
            auto_update_on_detection: false,
            update_schedule: UpdateSchedule::Every6Hours,
            background_scheduler_enabled: false,
            pause_on_gaming_fullscreen: true,
            pause_on_metered_network: true,
            pause_on_low_battery: true,
            quiet_hours_enabled: false,
            quiet_hours_start: "23:00".to_string(),
            quiet_hours_end: "08:00".to_string(),
            auto_ignore_self_updaters: true,
            check_edge_updates: false,
            update_policy_notice_dismissed: false,

            install_scope: InstallScope::User,
            target_arch: TargetArch::Auto,
            custom_install_dir: None,
            custom_install_append_subfolder: true,
            portable_custom_root: None,
            preserve_custom_location_on_update: true,
            auto_remember_custom_location: true,
            prevent_duplicate_install_on_update: true,
            portable_update_backup_mode: PortableUpdateBackupMode::DataOnly,
            portable_preserve_data_patterns: default_portable_preserve_patterns(),
            drive_scan_mode: DriveScanMode::AllFixedDrives,
            scanned_drives: Vec::new(),
            excluded_drives: Vec::new(),
            scan_well_known_app_dirs: true,
            scan_custom_dir_subfolders: true,
            scan_include_unregistered_exes: true,
            scan_folder_max_depth: default_scan_depth(),
            custom_scan_folders: Vec::new(),
            scan_exclude_patterns: Vec::new(),
            custom_apps: Vec::new(),
            tracked_external_apps: Vec::new(),
            prefer_portable_scoop: false,
            no_desktop_shortcut: false,
            no_start_menu_shortcuts: false,
            default_interactive_installs: false,
            default_skip_hash_check: false,
            clean_uninstall_scan: true,
            uninstall_create_restore_point: true,
            uninstall_silent_fallback_interactive: true,
            uninstall_close_running_auto: true,
            uninstall_quarantine_retention_days: default_quarantine_retention_days(),
            debloat_create_restore_point: true,
            debloat_active_profile_name: None,
            debloat_last_applied_tweak_ids: Vec::new(),
            debloat_hide_protected_apps: false,
            auto_elevate_admin_packages: true,
            prefer_pwsh7: true,
            enable_install_hooks: false,
            pre_install_hook: None,
            post_install_hook: None,
            hook_on_install: true,
            hook_on_update: true,
            hook_on_uninstall: false,
            hook_abort_on_pre_failure: true,
            hook_timeout_secs: default_hook_timeout_secs(),

            max_parallel_downloads: 3,
            proxy_url: None,
            cache_limit_mb: 512,
            auto_fetch_icons: true,
            auto_fetch_screenshots: true,
            auto_sync_remote_catalog: true,
            use_official_catalog: true,
            catalog_manifest_url: None,
            synced_catalog_version: None,

            start_minimized_to_tray: false,
            minimize_to_tray_on_close: true,
            show_tray_status_badges: true,
            launch_at_login: true,
            toast_notifications: true,
            desktop_notifications: true,
            in_app_notifications: true,
            notification_split_migrated: true,
            notification_placement: NotificationPlacement::TopRight,
            notification_duration_secs: 5,
            status_banner_duration_secs: 6,
            always_show_queue_terminal: true,
            queue_auto_clear_minutes: 0,
            queue_auto_clear_scope: QueueAutoClearScope::CompletedOnly,
            audit_log_retention_days: default_audit_log_retention_days(),
            diagnostic_log_retention_days: default_diagnostic_log_retention_days(),
            self_update_mode: SelfUpdateMode::AutoDownloadPrompt,
            skipped_self_version: None,
            window_placement: None,
            shortcuts: KeyboardShortcuts::default(),

            pinned_packages: Vec::new(),
            ignored_packages: Vec::new(),
            skipped_versions: Vec::new(),
            package_options: BTreeMap::new(),
            installer_hosts: BTreeMap::new(),
            custom_github_repos: BTreeMap::new(),
            pinned_startup_ids: Vec::new(),
            favorite_apps: Vec::new(),

            backup_enabled: false,
            backup_schedule: BackupSchedule::Daily,
            backup_dir: None,
            backup_format: BackupFormat::Toml,
            backup_append_timestamp: true,
            backup_filename_prefix: None,
            backup_retention_count: default_backup_retention_count(),
            backup_include_preferences: true,
            backup_last_run_utc: None,
            backup_gist_enabled: false,
            backup_gist_id: None,

            shortcut_overlay_key: default_shortcut_overlay_key(),
            donation_reminder_disabled: false,
            donation_reminder_last_dismissed: None,
            last_seen_changelog_version: None,
        }
    }
}

impl AltairSettings {
    /// Returns `true` when the polite solo-dev donation banner should be shown
    /// (reminders enabled and either never dismissed or `>= 15` days since last dismiss).
    pub fn should_show_donation_banner(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        if self.donation_reminder_disabled {
            return false;
        }
        let Some(raw) = self.donation_reminder_last_dismissed.as_deref() else {
            return true;
        };
        let Ok(last) = chrono::DateTime::parse_from_rfc3339(raw) else {
            return true;
        };
        now.signed_duration_since(last.with_timezone(&chrono::Utc)) >= chrono::Duration::days(15)
    }

    /// Returns `true` when `current_version`'s What's New / Changelog has not yet been read.
    /// Automatically turns `true` again whenever the user updates to a newer version.
    pub fn has_unread_changelog(&self, current_version: &str) -> bool {
        let cur = current_version.trim().trim_start_matches(['v', 'V']);
        if cur.is_empty() {
            return false;
        }
        match self.last_seen_changelog_version.as_deref() {
            None => true,
            Some(seen) => !seen
                .trim()
                .trim_start_matches(['v', 'V'])
                .eq_ignore_ascii_case(cur),
        }
    }

    /// Records `current_version` as read; returns `true` if persisted state changed.
    pub fn mark_changelog_read(&mut self, current_version: &str) -> bool {
        let cur = current_version.trim().trim_start_matches(['v', 'V']);
        if cur.is_empty() || !self.has_unread_changelog(cur) {
            return false;
        }
        self.last_seen_changelog_version = Some(cur.to_string());
        true
    }

    /// Returns `true` when Altair should automatically install detected updates (respecting Smart Guards).
    pub fn is_auto_update_enabled(&self) -> bool {
        self.update_mode != UpdateMode::Manual
            && (self.update_mode == UpdateMode::SilentAuto || self.auto_update_on_detection)
    }

    /// Returns whether a given [`PackageSourceKind`] is enabled in Settings.
    pub const fn is_source_enabled(&self, source: PackageSourceKind) -> bool {
        match source {
            PackageSourceKind::Winget => self.enable_winget,
            PackageSourceKind::MsStore => self.enable_msstore,
            PackageSourceKind::Scoop => self.enable_scoop,
            PackageSourceKind::Chocolatey => self.enable_chocolatey,
            PackageSourceKind::GitHub => self.enable_github_releases,
            PackageSourceKind::Npm => self.enable_npm,
            PackageSourceKind::Pipx => self.enable_pipx,
            PackageSourceKind::UvTool => self.enable_uv_tool,
            PackageSourceKind::DotNet => self.enable_dotnet_tools,
            PackageSourceKind::Cargo => self.enable_cargo,
            PackageSourceKind::PowerShellGallery => self.enable_psgallery,
            PackageSourceKind::Bun => self.enable_bun,
            PackageSourceKind::Pip => self.enable_pip,
            PackageSourceKind::Vcpkg => self.enable_vcpkg,
            PackageSourceKind::Unknown => false,
        }
    }

    /// Updates the enablement flag for a given [`PackageSourceKind`].
    pub fn set_source_enabled(&mut self, source: PackageSourceKind, enabled: bool) {
        match source {
            PackageSourceKind::Winget => self.enable_winget = enabled,
            PackageSourceKind::MsStore => self.enable_msstore = enabled,
            PackageSourceKind::Scoop => self.enable_scoop = enabled,
            PackageSourceKind::Chocolatey => self.enable_chocolatey = enabled,
            PackageSourceKind::GitHub => self.enable_github_releases = enabled,
            PackageSourceKind::Npm => self.enable_npm = enabled,
            PackageSourceKind::Pipx => self.enable_pipx = enabled,
            PackageSourceKind::UvTool => self.enable_uv_tool = enabled,
            PackageSourceKind::DotNet => self.enable_dotnet_tools = enabled,
            PackageSourceKind::Cargo => self.enable_cargo = enabled,
            PackageSourceKind::PowerShellGallery => self.enable_psgallery = enabled,
            PackageSourceKind::Bun => self.enable_bun = enabled,
            PackageSourceKind::Pip => self.enable_pip = enabled,
            PackageSourceKind::Vcpkg => self.enable_vcpkg = enabled,
            PackageSourceKind::Unknown => {}
        }
    }

    /// Returns case-insensitive persisted install/update overrides for `package_id`.
    pub fn package_options_for(&self, package_id: &str) -> Option<&PackageInstallOptions> {
        let needle = package_id.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return None;
        }
        self.package_options
            .get(&needle)
            .or_else(|| self.package_options.get(package_id.trim()))
            .or_else(|| {
                self.package_options
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(&needle))
                    .map(|(_, v)| v)
            })
    }

    /// Saves or clears per-package custom install overrides normalized by lowercase ID.
    pub fn set_package_options(&mut self, package_id: &str, opts: PackageInstallOptions) {
        let key = package_id.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        if opts.is_empty() {
            self.package_options.remove(&key);
        } else {
            self.package_options.insert(key, opts);
        }
    }

    /// Merges global installation defaults with any per-package overrides for `package_id`.
    ///
    /// Note: `custom_location` stays strictly per-package here so updates never accidentally
    /// redirect an already-installed app into the bare global `custom_install_dir` root.
    /// Call [`Self::resolve_new_install_location`] for fresh installs or
    /// [`Self::resolve_effective_update_location`] for upgrades.
    pub fn effective_package_options(&self, package_id: &str) -> PackageInstallOptions {
        let saved = self.package_options_for(package_id);
        PackageInstallOptions {
            preferred_source: saved.and_then(|s| s.preferred_source),
            prefer_portable: saved.is_some_and(|s| s.prefer_portable),
            scope: saved.and_then(|s| s.scope).or(Some(self.install_scope)),
            arch: saved.and_then(|s| s.arch).or(Some(self.target_arch)),
            custom_location: saved.and_then(|s| {
                s.custom_location
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_string)
            }),
            custom_args: saved.and_then(|s| s.custom_args.clone()),
            skip_hash_check: saved
                .map(|s| s.skip_hash_check || self.default_skip_hash_check)
                .unwrap_or(self.default_skip_hash_check),
            no_desktop_shortcut: saved
                .map(|s| s.no_desktop_shortcut || self.no_desktop_shortcut)
                .unwrap_or(self.no_desktop_shortcut),
            no_start_menu_shortcuts: saved
                .map(|s| s.no_start_menu_shortcuts || self.no_start_menu_shortcuts)
                .unwrap_or(self.no_start_menu_shortcuts),
            interactive: saved
                .map(|s| s.interactive || self.default_interactive_installs)
                .unwrap_or(self.default_interactive_installs),
            lock_location: saved.is_some_and(|s| s.lock_location),
            preserve_data_on_update: saved
                .and_then(|s| s.preserve_data_on_update)
                .or(Some(self.preserve_custom_location_on_update)),
            portable_backup_mode: saved
                .and_then(|s| s.portable_backup_mode)
                .or(Some(self.portable_update_backup_mode)),
            extra_preserve_patterns: saved
                .map(|s| s.extra_preserve_patterns.clone())
                .unwrap_or_default(),
        }
    }

    /// Normalizes a drive identifier (`"d"`, `"D:"`, `"d:\\"`) into `"D:"`.
    pub fn normalize_drive_letter(raw: &str) -> Option<String> {
        let trimmed = raw.trim().trim_matches('"');
        let first = trimmed.chars().next()?;
        if !first.is_ascii_alphabetic() {
            return None;
        }
        let rest = &trimmed[first.len_utf8()..];
        if rest.is_empty()
            || rest == ":"
            || rest == ":\\"
            || rest == ":/"
            || rest.starts_with(":\\")
            || rest.starts_with(":/")
        {
            Some(format!("{}:", first.to_ascii_uppercase()))
        } else {
            None
        }
    }

    /// Returns the active Windows system drive letter (e.g. `"C:"`), falling back to `"C:"`.
    pub fn system_drive_letter() -> String {
        std::env::var("SystemDrive")
            .ok()
            .and_then(|s| Self::normalize_drive_letter(&s))
            .unwrap_or_else(|| "C:".to_string())
    }

    /// Cleans a Windows install location path by trimming whitespace/quotes, stripping `\\?\`
    /// verbatim prefixes, and removing redundant trailing slashes (keeping drive roots like `D:\`).
    pub fn normalize_location_path(raw: &str) -> Option<String> {
        let trimmed = raw.trim().trim_matches('"');
        if trimmed.is_empty() {
            return None;
        }
        let no_verb = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
        let stripped = no_verb.trim_end_matches(['\\', '/']);
        if stripped.is_empty() {
            return None;
        }
        // Keep bare drive root as "D:\" rather than "D:".
        if stripped.len() == 2
            && stripped.as_bytes()[0].is_ascii_alphabetic()
            && stripped.as_bytes()[1] == b':'
        {
            return Some(format!("{}\\", stripped.to_ascii_uppercase()));
        }
        Some(stripped.to_string())
    }

    /// Syntactically validates a custom path (works even when the target drive is currently disconnected).
    /// Rejects empty strings, control characters, relative paths, and `..` parent-directory components.
    pub fn is_valid_custom_path_syntax(raw: &str) -> bool {
        let trimmed = raw.trim().trim_matches('"');
        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
            return false;
        }
        let no_verb = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
        let p = Path::new(no_verb);
        let looks_windows_abs = no_verb.len() >= 3
            && no_verb.as_bytes()[0].is_ascii_alphabetic()
            && no_verb.as_bytes()[1] == b':'
            && matches!(no_verb.as_bytes()[2], b'\\' | b'/');
        if !p.is_absolute() && !looks_windows_abs {
            return false;
        }
        !no_verb.split(['\\', '/']).any(|seg| seg == "..")
    }

    /// Returns `true` when the given drive letter (`"C:"`, `"D:"`, etc.) should be auto-scanned.
    pub fn is_drive_enabled_for_scan(&self, drive_letter: &str, is_removable: bool) -> bool {
        let Some(norm) = Self::normalize_drive_letter(drive_letter) else {
            return false;
        };
        if self
            .excluded_drives
            .iter()
            .any(|d| Self::normalize_drive_letter(d).as_deref() == Some(norm.as_str()))
        {
            return false;
        }
        let sys_drive = Self::system_drive_letter();
        let is_system = norm.eq_ignore_ascii_case(&sys_drive);
        match self.drive_scan_mode {
            DriveScanMode::SystemOnly => is_system,
            DriveScanMode::AllFixedDrives => !is_removable,
            DriveScanMode::AllFixedAndRemovable => true,
            DriveScanMode::SelectedDrives => {
                if self.scanned_drives.is_empty() {
                    !is_removable
                } else {
                    self.scanned_drives
                        .iter()
                        .any(|d| Self::normalize_drive_letter(d).as_deref() == Some(norm.as_str()))
                }
            }
        }
    }

    /// Returns sanitized scan depth clamped to `1..=5`.
    pub fn sanitized_scan_depth(&self) -> u8 {
        self.scan_folder_max_depth.clamp(1, 5)
    }

    /// Adds or updates a custom scan folder deduplicated case-insensitively.
    pub fn add_custom_scan_folder(&mut self, folder: CustomScanFolder) -> bool {
        let Some(trimmed) = Self::normalize_location_path(&folder.path) else {
            return false;
        };
        if !Self::is_valid_custom_path_syntax(&trimmed) {
            return false;
        }
        let cmp_key = trimmed.trim_end_matches(['\\', '/']);
        let depth = folder.sanitized_depth();
        if let Some(existing) = self.custom_scan_folders.iter_mut().find(|f| {
            f.path
                .trim()
                .trim_end_matches(['\\', '/'])
                .eq_ignore_ascii_case(cmp_key)
        }) {
            existing.enabled = true;
            if folder.label.is_some() {
                existing.label = folder.label;
            }
            existing.max_depth = depth;
            existing.scan_portable_apps = folder.scan_portable_apps;
            existing.scan_install_receipts = folder.scan_install_receipts;
            existing.scan_for_orphans = folder.scan_for_orphans;
            return false;
        }
        let mut clean = folder;
        clean.path = trimmed;
        clean.max_depth = depth;
        self.custom_scan_folders.push(clean);
        true
    }

    /// Removes a custom scan folder matching `path` (case-insensitive).
    pub fn remove_custom_scan_folder(&mut self, path: &str) -> bool {
        let needle = path.trim().trim_end_matches(['\\', '/']);
        let before = self.custom_scan_folders.len();
        self.custom_scan_folders.retain(|f| {
            !f.path
                .trim()
                .trim_end_matches(['\\', '/'])
                .eq_ignore_ascii_case(needle)
        });
        self.custom_scan_folders.len() != before
    }

    /// Adds or updates a manually registered custom app folder entry.
    pub fn upsert_custom_app(&mut self, mut entry: CustomAppEntry) -> bool {
        let Some(loc_clean) = Self::normalize_location_path(&entry.install_location) else {
            return false;
        };
        if !Self::is_valid_custom_path_syntax(&loc_clean) {
            return false;
        }
        let cmp_key = loc_clean.trim_end_matches(['\\', '/']);
        if entry.id.trim().is_empty() {
            entry.id = format!(
                "folder::{}",
                cmp_key.replace('/', "\\").to_ascii_lowercase()
            );
        }
        if let Some(existing) = self.custom_apps.iter_mut().find(|a| {
            a.id.eq_ignore_ascii_case(&entry.id)
                || a.install_location
                    .trim()
                    .trim_end_matches(['\\', '/'])
                    .eq_ignore_ascii_case(cmp_key)
        }) {
            entry.install_location = loc_clean;
            *existing = entry;
            return false;
        }
        entry.install_location = loc_clean;
        self.custom_apps.push(entry);
        true
    }

    /// Removes a manually registered custom app entry by ID or install location.
    pub fn remove_custom_app(&mut self, id_or_path: &str) -> bool {
        let needle = id_or_path.trim().trim_end_matches(['\\', '/']);
        let before = self.custom_apps.len();
        self.custom_apps.retain(|a| {
            !a.id.eq_ignore_ascii_case(needle)
                && !a
                    .install_location
                    .trim()
                    .trim_end_matches(['\\', '/'])
                    .eq_ignore_ascii_case(needle)
        });
        self.custom_apps.len() != before
    }

    /// Inserts or updates a tracked external release entry (GitLab, Gitea/Codeberg, itch.io, Dolphin).
    /// Returns `true` if a new entry was added, `false` if an existing one was updated.
    pub fn upsert_tracked_external_app(&mut self, entry: TrackedExternalApp) -> bool {
        if let Some(existing) = self
            .tracked_external_apps
            .iter_mut()
            .find(|e| e.id.eq_ignore_ascii_case(&entry.id))
        {
            *existing = entry;
            return false;
        }
        self.tracked_external_apps.push(entry);
        true
    }

    /// Removes a tracked external release entry by ID (never deletes files on disk).
    pub fn remove_tracked_external_app(&mut self, id: &str) -> bool {
        let before = self.tracked_external_apps.len();
        self.tracked_external_apps
            .retain(|e| !e.id.eq_ignore_ascii_case(id));
        self.tracked_external_apps.len() != before
    }

    /// Returns the optional user-configured override root for Altair-managed portable apps.
    pub fn resolve_portable_root_override(&self) -> Option<PathBuf> {
        self.portable_custom_root
            .as_deref()
            .and_then(Self::normalize_location_path)
            .filter(|s| Self::is_valid_custom_path_syntax(s))
            .map(PathBuf::from)
    }

    /// Sanitizes an app display name or slug into a safe Windows subfolder name.
    pub fn sanitize_app_subfolder(name: &str) -> String {
        let cleaned: String = name
            .trim()
            .chars()
            .map(|c| {
                if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                    || c.is_control()
                {
                    '-'
                } else {
                    c
                }
            })
            .collect();
        let trimmed = cleaned.trim().trim_matches(['.', '-', ' ']);
        if trimmed.is_empty() {
            "App".to_string()
        } else {
            trimmed.to_string()
        }
    }

    /// Resolves the target directory for a **fresh install** (never used blindly for updates):
    /// 1. Explicit per-app `custom_location` (verbatim)
    /// 2. Global `custom_install_dir` (with `<app-subfolder>` appended when `custom_install_append_subfolder` is enabled)
    pub fn resolve_new_install_location(
        &self,
        package_id: &str,
        app_slug: Option<&str>,
        app_folder_name: &str,
    ) -> Option<String> {
        if let Some(loc) = self
            .package_options_for(package_id)
            .or_else(|| app_slug.and_then(|s| self.package_options_for(s)))
            .and_then(|o| o.custom_location.as_deref())
            .and_then(Self::normalize_location_path)
        {
            return Some(loc);
        }
        let global = self
            .custom_install_dir
            .as_deref()
            .and_then(Self::normalize_location_path)?;
        if self.custom_install_append_subfolder {
            let sub = Self::sanitize_app_subfolder(app_folder_name);
            Some(
                PathBuf::from(global)
                    .join(sub)
                    .to_string_lossy()
                    .into_owned(),
            )
        } else {
            Some(global)
        }
    }

    /// Resolves the location to preserve when **updating** an existing installation.
    /// Returns `(location, was_preserved_from_detected)`:
    /// 1. Explicit per-package saved `custom_location` (highest priority — locked or remembered)
    /// 2. Detected `installed_location` when `preserve_custom_location_on_update` is enabled
    /// 3. `None` (never redirects an update into the bare global `custom_install_dir` root!)
    pub fn resolve_effective_update_location(
        &self,
        package_id: &str,
        app_slug: Option<&str>,
        detected_location: Option<&str>,
    ) -> (Option<String>, bool) {
        if let Some(saved) = self
            .package_options_for(package_id)
            .or_else(|| app_slug.and_then(|s| self.package_options_for(s)))
            .and_then(|o| o.custom_location.as_deref())
            .and_then(Self::normalize_location_path)
        {
            return (Some(saved), true);
        }
        if self.preserve_custom_location_on_update
            && let Some(det) = detected_location.and_then(Self::normalize_location_path)
        {
            return (Some(det), true);
        }
        (None, false)
    }

    /// Returns the combined list of relative folder/file patterns to preserve during in-place portable updates.
    pub fn effective_preserve_patterns(
        &self,
        package_id: &str,
        app_slug: Option<&str>,
    ) -> Vec<String> {
        let opts = self
            .package_options_for(package_id)
            .or_else(|| app_slug.and_then(|s| self.package_options_for(s)));
        if opts.and_then(|o| o.preserve_data_on_update) == Some(false) {
            return Vec::new();
        }
        let mut patterns = self.portable_preserve_data_patterns.clone();
        if let Some(o) = opts {
            for pat in &o.extra_preserve_patterns {
                let p = pat.trim();
                if !p.is_empty() && !patterns.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                    patterns.push(p.to_string());
                }
            }
        }
        if let Some(custom) = self.custom_apps.iter().find(|a| {
            a.id.eq_ignore_ascii_case(package_id)
                || a.winget_id
                    .as_deref()
                    .is_some_and(|w| w.eq_ignore_ascii_case(package_id))
        }) {
            for pat in &custom.preserve_data_patterns {
                let p = pat.trim();
                if !p.is_empty() && !patterns.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                    patterns.push(p.to_string());
                }
            }
        }
        patterns
    }

    /// Records a package's custom location into `package_options` (preserving existing flags).
    pub fn remember_package_location(&mut self, package_id: &str, location: &str, lock: bool) {
        let Some(clean) = Self::normalize_location_path(location) else {
            return;
        };
        if package_id.trim().is_empty() || !Self::is_valid_custom_path_syntax(&clean) {
            return;
        }
        let mut opts = self
            .package_options_for(package_id)
            .cloned()
            .unwrap_or_default();
        opts.custom_location = Some(clean);
        if lock {
            opts.lock_location = true;
        }
        self.set_package_options(package_id, opts);
    }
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
    /// Clamps hook execution timeout to a safe operational range (`5..=300` seconds).
    pub fn sanitized_hook_timeout_secs(&self) -> u64 {
        self.hook_timeout_secs.clamp(5, 300)
    }

    pub fn sanitized_status_banner_duration(&self) -> Option<u64> {
        if self.status_banner_duration_secs == 0 {
            None
        } else {
            Some(u64::from(self.status_banner_duration_secs.clamp(2, 30)))
        }
    }

    /// Migrates the legacy single `toast_notifications` flag to separate Desktop and In-App flags:
    /// previously enabled -> both enabled; previously disabled -> Desktop disabled, In-App kept enabled.
    pub fn migrate_legacy_notifications(&mut self) {
        if !self.notification_split_migrated {
            if self.toast_notifications {
                self.desktop_notifications = true;
                self.in_app_notifications = true;
            } else {
                self.desktop_notifications = false;
                self.in_app_notifications = true;
            }
            self.notification_split_migrated = true;
        }
    }

    /// Loads settings cleanly, returning defaults only when missing; preserves corrupt/unreadable
    /// files on disk with a timestamped backup and returns a visible recovery warning.
    pub fn load_with_recovery(path: &Path) -> SettingsLoadOutcome {
        match fs::read_to_string(path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let defaults = Self::default();
                let _ = defaults.save(path);
                SettingsLoadOutcome {
                    settings: defaults,
                    recovery_warning: None,
                    backup_path: None,
                }
            }
            Err(err) => SettingsLoadOutcome {
                settings: Self::default(),
                recovery_warning: Some(format!(
                    "Could not read settings file ({err}); using temporary defaults without overwriting the original file."
                )),
                backup_path: None,
            },
            Ok(raw) => match toml::from_str::<Self>(&raw) {
                Ok(mut parsed) => {
                    parsed.migrate_legacy_notifications();
                    SettingsLoadOutcome {
                        settings: parsed,
                        recovery_warning: None,
                        backup_path: None,
                    }
                }
                Err(err) => {
                    let backup = preserve_corrupt_settings_copy(path, raw.as_bytes());
                    let detail = match &backup {
                        Some(b) => format!(
                            "Settings file contained invalid syntax ({err}). Preserved original bytes at '{}' and loaded safe defaults.",
                            b.display()
                        ),
                        None => format!(
                            "Settings file contained invalid syntax ({err}). Loaded safe defaults without overwriting original."
                        ),
                    };
                    SettingsLoadOutcome {
                        settings: Self::default(),
                        recovery_warning: Some(detail),
                        backup_path: backup,
                    }
                }
            },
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
        let mut parsed: Self = toml::from_str(&raw)?;
        parsed.migrate_legacy_notifications();
        Ok(parsed)
    }

    /// Parses & normalizes a GitHub `owner/repo` slug or GitHub URL (`https://github.com/owner/repo`).
    pub fn parse_github_repo_slug(raw: &str) -> Option<String> {
        let mut s = raw.trim();
        if s.is_empty() {
            return None;
        }
        for prefix in [
            "https://github.com/",
            "http://github.com/",
            "github.com/",
            "https://www.github.com/",
            "http://www.github.com/",
        ] {
            if let Some(rest) = s
                .get(..prefix.len())
                .filter(|p| p.eq_ignore_ascii_case(prefix))
                .map(|_| &s[prefix.len()..])
            {
                s = rest;
                break;
            }
        }
        let s = s.trim_start_matches('/').trim_end_matches('/');
        let mut parts = s.split('/');
        let owner = parts.next()?.trim();
        let repo_raw = parts.next()?.trim();
        let repo = repo_raw.strip_suffix(".git").unwrap_or(repo_raw);
        let valid_seg = |seg: &str| {
            !seg.is_empty()
                && seg != "."
                && seg != ".."
                && seg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        if !valid_seg(owner) || !valid_seg(repo) {
            return None;
        }
        Some(format!("{owner}/{repo}"))
    }

    /// Returns custom GitHub `owner/repo` override linked for `package_id` (case-insensitive).
    pub fn custom_github_repo_for(&self, package_id: &str) -> Option<&str> {
        let needle = package_id.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return None;
        }
        self.custom_github_repos
            .get(&needle)
            .map(String::as_str)
            .or_else(|| {
                self.custom_github_repos
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(&needle))
                    .map(|(_, v)| v.as_str())
            })
    }

    /// Resolves a linked GitHub `owner/repo` across an ordered list of package identity aliases.
    pub fn custom_github_repo_for_aliases<'a>(&'a self, aliases: &[String]) -> Option<&'a str> {
        for alias in aliases {
            if let Some(repo) = self.custom_github_repo_for(alias) {
                return Some(repo);
            }
        }
        None
    }

    /// Links or removes a custom GitHub `owner/repo` override for `package_id`.
    pub fn set_custom_github_repo(
        &mut self,
        package_id: &str,
        raw_repo: Option<&str>,
    ) -> std::result::Result<Option<String>, &'static str> {
        let key = package_id.trim().to_ascii_lowercase();
        if key.is_empty() {
            return Err("Invalid package identifier");
        }
        let Some(raw) = raw_repo.map(str::trim).filter(|s| !s.is_empty()) else {
            self.custom_github_repos.remove(&key);
            return Ok(None);
        };
        let normalized = Self::parse_github_repo_slug(raw).ok_or(
            "Enter a valid GitHub repo like 'owner/repo' or 'https://github.com/owner/repo'",
        )?;
        self.custom_github_repos.insert(key, normalized.clone());
        Ok(Some(normalized))
    }

    /// Serializes settings into pretty TOML (does not include Credential Manager tokens/PATs).
    pub fn to_toml_string(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Parses settings from TOML and applies backwards-compatible migrations.
    pub fn from_toml_str(raw: &str) -> Result<Self> {
        let mut parsed: Self = toml::from_str(raw)?;
        parsed.migrate_legacy_notifications();
        Ok(parsed)
    }

    /// Writes a timestamped snapshot copy (`altair-settings-YYYY-MM-DD-HH-MM-SS.toml`) inside `backup_dir`.
    pub fn backup_settings_snapshot(&self, backup_dir: &Path) -> Result<PathBuf> {
        fs::create_dir_all(backup_dir)?;
        let stamp = chrono::Local::now().format("%Y-%m-%d-%H-%M-%S");
        for suffix in 0..32u32 {
            let name = if suffix == 0 {
                format!("altair-settings-{stamp}.toml")
            } else {
                format!("altair-settings-{stamp}-{suffix}.toml")
            };
            let dest = backup_dir.join(name);
            if !dest.exists() {
                self.save(&dest)?;
                return Ok(dest);
            }
        }
        Err(crate::error::AltairError::Config(
            "Could not allocate a unique settings backup filename.".to_string(),
        ))
    }

    /// Saves settings atomically via a temporary file rename.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("toml.tmp");
        {
            use std::io::Write;
            let mut file = fs::File::create(&tmp_path)?;
            file.write_all(serialized.as_bytes())?;
            file.sync_all()?;
        }
        if let Err(err) = crate::audit::atomic_replace_file(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }
        Ok(())
    }
}

/// Outcome of loading [`AltairSettings`] with corrupt-file preservation.
#[derive(Debug, Clone)]
pub struct SettingsLoadOutcome {
    pub settings: AltairSettings,
    pub recovery_warning: Option<String>,
    pub backup_path: Option<PathBuf>,
}

fn preserve_corrupt_settings_copy(path: &Path, bytes: &[u8]) -> Option<PathBuf> {
    let parent = path.parent()?;
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("settings.toml");
    for suffix in 0..32u32 {
        let candidate_name = if suffix == 0 {
            format!("{fname}.corrupt-{stamp}")
        } else {
            format!("{fname}.corrupt-{stamp}-{suffix}")
        };
        let dest = parent.join(candidate_name);
        if dest.exists() {
            continue;
        }
        if fs::write(&dest, bytes).is_ok() {
            return Some(dest);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_options_case_insensitive_upsert_and_merge() {
        let mut settings = AltairSettings {
            no_desktop_shortcut: true,
            default_skip_hash_check: false,
            ..AltairSettings::default()
        };

        settings.set_package_options(
            "Mozilla.Firefox",
            PackageInstallOptions {
                preferred_source: Some(PackageSourceKind::Winget),
                prefer_portable: false,
                scope: Some(InstallScope::Machine),
                arch: Some(TargetArch::X64),
                custom_location: Some(r"D:\Apps\Firefox".to_string()),
                custom_args: Some("--silent".to_string()),
                skip_hash_check: true,
                no_desktop_shortcut: false,
                no_start_menu_shortcuts: true,
                interactive: false,
                lock_location: true,
                preserve_data_on_update: Some(true),
                portable_backup_mode: Some(PortableUpdateBackupMode::DataOnly),
                extra_preserve_patterns: vec!["bookmarks".to_string()],
            },
        );

        let effective = settings.effective_package_options("mozilla.firefox");
        assert_eq!(effective.scope, Some(InstallScope::Machine));
        assert_eq!(effective.arch, Some(TargetArch::X64));
        assert_eq!(
            effective.custom_location.as_deref(),
            Some(r"D:\Apps\Firefox")
        );
        assert_eq!(effective.custom_args.as_deref(), Some("--silent"));
        assert!(effective.skip_hash_check);
        assert!(effective.no_desktop_shortcut);
        assert!(effective.no_start_menu_shortcuts);

        settings.set_package_options("MOZILLA.FIREFOX", PackageInstallOptions::default());
        assert!(settings.package_options_for("Mozilla.Firefox").is_none());
    }

    #[test]
    fn corrupt_settings_file_creates_non_clobbering_backup_and_preserves_original() {
        let dir =
            std::env::temp_dir().join(format!("altair-settings-recovery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("settings.toml");
        let corrupt_bytes = b"not = [valid toml\n";
        fs::write(&cfg, corrupt_bytes).unwrap();

        let outcome = AltairSettings::load_with_recovery(&cfg);
        assert!(outcome.recovery_warning.is_some());
        let backup = outcome.backup_path.expect("backup path created");
        assert!(backup.is_file());
        assert_eq!(fs::read(&backup).unwrap(), corrupt_bytes);
        assert_eq!(fs::read(&cfg).unwrap(), corrupt_bytes);

        // Second corrupt recovery creates a distinct copy without clobbering the first backup.
        let outcome2 = AltairSettings::load_with_recovery(&cfg);
        let backup2 = outcome2.backup_path.expect("second backup created");
        assert_ne!(backup, backup2);
        assert!(backup.is_file());
        assert!(backup2.is_file());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_notification_toggle_migrates_to_split_desktop_and_in_app_flags() {
        let dir =
            std::env::temp_dir().join(format!("altair-settings-notif-mig-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // Previously enabled -> both desktop & in-app enabled.
        let cfg_on = dir.join("on.toml");
        let base_toml = toml::to_string(&AltairSettings::default()).unwrap();
        let legacy_on = base_toml
            .lines()
            .filter(|l| {
                !l.starts_with("desktop_notifications")
                    && !l.starts_with("in_app_notifications")
                    && !l.starts_with("notification_split_migrated")
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&cfg_on, legacy_on).unwrap();
        let loaded_on = AltairSettings::load(&cfg_on).unwrap();
        assert!(loaded_on.desktop_notifications);
        assert!(loaded_on.in_app_notifications);
        assert!(loaded_on.notification_split_migrated);

        // Previously disabled -> desktop disabled, in-app kept enabled.
        let cfg_off = dir.join("off.toml");
        let legacy_disabled = AltairSettings {
            toast_notifications: false,
            ..AltairSettings::default()
        };
        let legacy_off_toml = toml::to_string(&legacy_disabled)
            .unwrap()
            .lines()
            .filter(|l| {
                !l.starts_with("desktop_notifications")
                    && !l.starts_with("in_app_notifications")
                    && !l.starts_with("notification_split_migrated")
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&cfg_off, legacy_off_toml).unwrap();
        let loaded_off = AltairSettings::load_with_recovery(&cfg_off).settings;
        assert!(!loaded_off.desktop_notifications);
        assert!(loaded_off.in_app_notifications);
        assert!(loaded_off.notification_split_migrated);

        // Explicit post-migration values stay untouched.
        let cfg_custom = dir.join("custom.toml");
        let custom = AltairSettings {
            toast_notifications: true,
            desktop_notifications: true,
            in_app_notifications: false,
            notification_split_migrated: true,
            ..AltairSettings::default()
        };
        custom.save(&cfg_custom).unwrap();
        let loaded_custom = AltairSettings::load(&cfg_custom).unwrap();
        assert!(loaded_custom.desktop_notifications);
        assert!(!loaded_custom.in_app_notifications);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fresh_install_defaults_to_notify_without_auto_update_and_preserves_existing_choices() {
        let dir = std::env::temp_dir().join(format!(
            "altair-settings-update-defaults-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // Fresh install: no settings.toml on disk -> Notify Me + auto_update_on_detection = false.
        let fresh_path = dir.join("fresh.toml");
        let fresh = AltairSettings::load_with_recovery(&fresh_path).settings;
        assert_eq!(fresh.update_mode, UpdateMode::Notify);
        assert!(!fresh.auto_update_on_detection);
        assert!(!fresh.is_auto_update_enabled());
        assert!(fresh_path.is_file());

        // Existing user who already had SilentAuto + auto_update_on_detection = true keeps it.
        let silent_path = dir.join("existing_silent.toml");
        let existing_silent = AltairSettings {
            update_mode: UpdateMode::SilentAuto,
            auto_update_on_detection: true,
            ..AltairSettings::default()
        };
        existing_silent.save(&silent_path).unwrap();
        let loaded_silent = AltairSettings::load_with_recovery(&silent_path).settings;
        assert_eq!(loaded_silent.update_mode, UpdateMode::SilentAuto);
        assert!(loaded_silent.auto_update_on_detection);
        assert!(loaded_silent.is_auto_update_enabled());

        // Existing user who chose Manual keeps Manual.
        let manual_path = dir.join("existing_manual.toml");
        let existing_manual = AltairSettings {
            update_mode: UpdateMode::Manual,
            auto_update_on_detection: false,
            ..AltairSettings::default()
        };
        existing_manual.save(&manual_path).unwrap();
        let loaded_manual = AltairSettings::load(&manual_path).unwrap();
        assert_eq!(loaded_manual.update_mode, UpdateMode::Manual);
        assert!(!loaded_manual.auto_update_on_detection);
        assert!(!loaded_manual.is_auto_update_enabled());

        // Legacy settings.toml without auto_update_on_detection still honors persisted update_mode.
        let legacy_silent_path = dir.join("legacy_silent.toml");
        fs::write(&legacy_silent_path, "update_mode = \"silent-auto\"\n").unwrap();
        let loaded_legacy_silent = AltairSettings::load(&legacy_silent_path).unwrap();
        assert_eq!(loaded_legacy_silent.update_mode, UpdateMode::SilentAuto);
        assert!(loaded_legacy_silent.is_auto_update_enabled());

        let legacy_notify_path = dir.join("legacy_notify.toml");
        fs::write(&legacy_notify_path, "update_mode = \"notify\"\n").unwrap();
        let loaded_legacy_notify = AltairSettings::load(&legacy_notify_path).unwrap();
        assert_eq!(loaded_legacy_notify.update_mode, UpdateMode::Notify);
        assert!(!loaded_legacy_notify.auto_update_on_detection);
        assert!(!loaded_legacy_notify.is_auto_update_enabled());
        assert!(!loaded_legacy_notify.update_policy_notice_dismissed);

        let notice_path = dir.join("notice_dismissed.toml");
        let dismissed = AltairSettings {
            update_policy_notice_dismissed: true,
            ..AltairSettings::default()
        };
        dismissed.save(&notice_path).unwrap();
        let loaded_dismissed = AltairSettings::load(&notice_path).unwrap();
        assert!(loaded_dismissed.update_policy_notice_dismissed);

        let exported = dismissed.to_toml_string().unwrap();
        let reimported = AltairSettings::from_toml_str(&exported).unwrap();
        assert!(reimported.update_policy_notice_dismissed);
        let snap = reimported.backup_settings_snapshot(&dir).unwrap();
        assert!(snap.exists());
        assert!(
            snap.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("altair-settings-") && n.ends_with(".toml"))
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn donation_reminder_and_shortcut_overlay_defaults() {
        let mut s = AltairSettings::default();
        assert_eq!(s.shortcut_overlay_key, "ctrl");
        assert!(!s.donation_reminder_disabled);

        let now = chrono::Utc::now();
        assert!(s.should_show_donation_banner(now));

        // Dismissed 10 days ago -> stay hidden
        s.donation_reminder_last_dismissed = Some((now - chrono::Duration::days(10)).to_rfc3339());
        assert!(!s.should_show_donation_banner(now));

        // Dismissed 15 days ago -> remind again
        s.donation_reminder_last_dismissed = Some((now - chrono::Duration::days(15)).to_rfc3339());
        assert!(s.should_show_donation_banner(now));

        // Permanently disabled -> never remind
        s.donation_reminder_disabled = true;
        assert!(!s.should_show_donation_banner(now));
    }

    #[test]
    fn storage_drive_and_location_preservation_rules() {
        let mut s = AltairSettings::default();
        assert_eq!(s.drive_scan_mode, DriveScanMode::AllFixedDrives);
        assert!(s.preserve_custom_location_on_update);
        assert!(s.auto_remember_custom_location);
        assert!(s.custom_install_append_subfolder);
        assert_eq!(
            s.portable_update_backup_mode,
            PortableUpdateBackupMode::DataOnly
        );

        assert_eq!(
            AltairSettings::normalize_drive_letter("d").as_deref(),
            Some("D:")
        );
        assert_eq!(
            AltairSettings::normalize_drive_letter(r"e:\Apps\Tool").as_deref(),
            Some("E:")
        );
        assert!(s.is_drive_enabled_for_scan("C:", false));
        assert!(s.is_drive_enabled_for_scan("D:", false));
        assert!(!s.is_drive_enabled_for_scan("F:", true));

        s.drive_scan_mode = DriveScanMode::SystemOnly;
        assert!(s.is_drive_enabled_for_scan("C:", false));
        assert!(!s.is_drive_enabled_for_scan("D:", false));

        s.drive_scan_mode = DriveScanMode::SelectedDrives;
        s.scanned_drives = vec!["D:".into(), "E:".into()];
        s.excluded_drives = vec!["E:".into()];
        assert!(!s.is_drive_enabled_for_scan("C:", false));
        assert!(s.is_drive_enabled_for_scan("D:", false));
        assert!(!s.is_drive_enabled_for_scan("E:", false));

        // Global custom_install_dir derives per-app subfolder for fresh installs, never leaks bare root into updates.
        s.custom_install_dir = Some(r"D:\Apps".into());
        let resolved_new = s
            .resolve_new_install_location("Vendor.App", Some("app"), "My App")
            .unwrap();
        assert_eq!(resolved_new.replace('/', "\\"), r"D:\Apps\My App");
        assert_eq!(
            s.resolve_effective_update_location("Vendor.App", Some("app"), None),
            (None, false)
        );
        assert_eq!(
            s.resolve_effective_update_location(
                "Vendor.App",
                Some("app"),
                Some(r"E:\Portable\VendorApp")
            ),
            (Some(r"E:\Portable\VendorApp".into()), true)
        );

        // Locked/remembered per-app location wins over detected location.
        s.remember_package_location("Vendor.App", r"F:\Custom\App", true);
        assert_eq!(
            s.resolve_effective_update_location(
                "Vendor.App",
                Some("app"),
                Some(r"E:\Portable\VendorApp")
            ),
            (Some(r"F:\Custom\App".into()), true)
        );
        assert!(s.effective_package_options("Vendor.App").lock_location);

        // Custom scan folders deduplicate cleanly.
        assert!(
            s.add_custom_scan_folder(CustomScanFolder::new(r"D:\Portable\", Some("Port".into())))
        );
        assert!(!s.add_custom_scan_folder(CustomScanFolder::new(
            r"d:\portable",
            Some("Updated".into())
        )));
        assert_eq!(s.custom_scan_folders.len(), 1);
        assert_eq!(s.custom_scan_folders[0].label.as_deref(), Some("Updated"));
        assert!(s.remove_custom_scan_folder(r"D:\PORTABLE"));
        assert!(s.custom_scan_folders.is_empty());

        // Custom apps upsert/remove cleanly.
        assert!(s.upsert_custom_app(CustomAppEntry {
            name: "MyTool".into(),
            install_location: r"E:\Tools\MyTool\".into(),
            ..Default::default()
        }));
        assert_eq!(s.custom_apps.len(), 1);
        assert!(s.custom_apps[0].id.starts_with("folder::"));
        assert!(s.remove_custom_app(r"e:\tools\mytool"));
        assert!(s.custom_apps.is_empty());

        // Path normalization & traversal hardening.
        assert_eq!(
            AltairSettings::normalize_location_path(r"\\?\D:\Apps\Tool\").as_deref(),
            Some(r"D:\Apps\Tool")
        );
        assert_eq!(
            AltairSettings::normalize_location_path(r"d:/").as_deref(),
            Some(r"D:\")
        );
        assert!(AltairSettings::is_valid_custom_path_syntax(
            r"D:\Apps\My..App"
        ));
        assert!(!AltairSettings::is_valid_custom_path_syntax(
            r"D:\Apps\..\Windows"
        ));
        assert!(!AltairSettings::is_valid_custom_path_syntax(
            "D:\\Apps\\Bad\nPath"
        ));
        assert!(!AltairSettings::is_valid_custom_path_syntax(
            r"relative\dir"
        ));
        assert!(!s.add_custom_scan_folder(CustomScanFolder::new(r"D:\Apps\..\Windows", None)));
        assert!(!s.upsert_custom_app(CustomAppEntry {
            name: "Escape".into(),
            install_location: r"D:\Apps\..\System32".into(),
            ..Default::default()
        }));
    }

    #[test]
    fn changelog_unread_and_mark_read_across_versions() {
        let mut s = AltairSettings::default();
        assert!(s.has_unread_changelog("0.7.0"));
        assert!(s.mark_changelog_read("v0.7.0"));
        assert!(!s.has_unread_changelog("0.7.0"));
        assert!(!s.mark_changelog_read("0.7.0"));
        // Next update automatically marks changelog unread again.
        assert!(s.has_unread_changelog("0.7.1"));
        assert!(s.has_unread_changelog("0.8.0"));
        assert!(s.mark_changelog_read("0.8.0"));
        assert!(!s.has_unread_changelog("v0.8.0"));
    }

    #[test]
    fn tracked_external_apps_upsert_update_and_remove() {
        let mut s = AltairSettings::default();
        let entry = TrackedExternalApp {
            id: "gitlab::gitlab.com/org/app".into(),
            name: "My App".into(),
            source: "gitlab".into(),
            target: "gitlab.com/org/app".into(),
            installed_version: Some("1.0.0".into()),
            latest_version: Some("1.2.0".into()),
            latest_published_at: None,
            latest_page_url: None,
            latest_asset_name: None,
            latest_asset_url: None,
            latest_notes: None,
            preferred_asset_substr: None,
            install_location: None,
            browser_only: false,
            last_checked_at: None,
            last_error: None,
        };
        assert!(entry.has_update());
        assert!(s.upsert_tracked_external_app(entry.clone()));
        assert!(!s.upsert_tracked_external_app(TrackedExternalApp {
            installed_version: Some("1.2.0".into()),
            ..entry
        }));
        assert_eq!(s.tracked_external_apps.len(), 1);
        assert!(!s.tracked_external_apps[0].has_update());
        assert!(s.remove_tracked_external_app("GITLAB::GITLAB.COM/ORG/APP"));
        assert!(s.tracked_external_apps.is_empty());
    }

    #[test]
    fn strip_verbatim_prefix_and_stage_dir_work_cleanly() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\D:\Apps\Altair")),
            PathBuf::from(r"D:\Apps\Altair")
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\UNC\server\share\Altair")),
            PathBuf::from(r"\\server\share\Altair")
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"C:\Apps\Altair")),
            PathBuf::from(r"C:\Apps\Altair")
        );

        let root = std::env::temp_dir().join(format!(
            "altair_paths_stage_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let paths = AppPaths::from_root(&root).unwrap();
        let (stage, used_temp) = paths.resolve_github_stage_dir();
        assert!(!used_temp);
        assert_eq!(stage, paths.cache_dir.join("github-releases"));
        let _ = fs::remove_dir_all(&root);
    }
}
