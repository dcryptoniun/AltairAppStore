use super::default_true;
use crate::models::PackageSourceKind;
use serde::{Deserialize, Serialize};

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

pub(super) fn default_scan_depth() -> u8 {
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
