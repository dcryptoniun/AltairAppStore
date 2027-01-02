use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Trust & capability badges displayed on app cards and detail headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BadgeKind {
    Foss,
    Portable,
    Verified,
    NoTelemetry,
    SelfUpdating,
    #[serde(rename = "no-admin", alias = "no-admin-required")]
    NoAdminRequired,
}

impl BadgeKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Foss => "FOSS",
            Self::Portable => "Portable",
            Self::Verified => "Verified",
            Self::NoTelemetry => "No Telemetry",
            Self::SelfUpdating => "Self-Updating",
            Self::NoAdminRequired => "No Admin",
        }
    }
}

/// Capability matrix describing what each package provider supports across UI, Queue, and CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderCapabilities {
    pub is_dev_tool: bool,
    pub default_enabled: bool,
    pub supports_inventory: bool,
    pub supports_updates: bool,
    pub supports_live_search: bool,
    pub supports_exact_id_install: bool,
    pub supports_install: bool,
    pub supports_upgrade: bool,
    pub supports_uninstall: bool,
    pub supports_winget_export: bool,
    pub supports_toml_bundle: bool,
    pub supports_scope: bool,
}

/// Supported package manager backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageSourceKind {
    Winget,
    #[serde(alias = "microsoft-store")]
    MsStore,
    Scoop,
    Chocolatey,
    GitHub,
    Npm,
    Pipx,
    #[serde(alias = "uv", alias = "uv-tool")]
    UvTool,
    #[serde(alias = "dotnet-tool")]
    DotNet,
    Cargo,
    #[serde(alias = "psgallery", alias = "powershell")]
    PowerShellGallery,
    Bun,
    Pip,
    Vcpkg,
    Unknown,
}

impl PackageSourceKind {
    pub const fn all_manageable() -> &'static [Self] {
        &[
            Self::Winget,
            Self::MsStore,
            Self::Scoop,
            Self::Chocolatey,
            Self::GitHub,
            Self::Npm,
            Self::Pipx,
            Self::UvTool,
            Self::DotNet,
            Self::Cargo,
            Self::PowerShellGallery,
            Self::Bun,
            Self::Pip,
            Self::Vcpkg,
        ]
    }

    pub const fn dev_tool_sources() -> &'static [Self] {
        &[
            Self::Npm,
            Self::Pipx,
            Self::UvTool,
            Self::DotNet,
            Self::Cargo,
            Self::PowerShellGallery,
            Self::Bun,
            Self::Pip,
            Self::Vcpkg,
        ]
    }

    pub const fn is_dev_tool(self) -> bool {
        matches!(
            self,
            Self::Npm
                | Self::Pipx
                | Self::UvTool
                | Self::DotNet
                | Self::Cargo
                | Self::PowerShellGallery
                | Self::Bun
                | Self::Pip
                | Self::Vcpkg
        )
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Winget => "winget",
            Self::MsStore => "msstore",
            Self::Scoop => "scoop",
            Self::Chocolatey => "choco",
            Self::GitHub => "github",
            Self::Npm => "npm",
            Self::Pipx => "pipx",
            Self::UvTool => "uv",
            Self::DotNet => "dotnet",
            Self::Cargo => "cargo",
            Self::PowerShellGallery => "psgallery",
            Self::Bun => "bun",
            Self::Pip => "pip",
            Self::Vcpkg => "vcpkg",
            Self::Unknown => "unknown",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Winget => "WinGet",
            Self::MsStore => "Microsoft Store",
            Self::Scoop => "Scoop",
            Self::Chocolatey => "Chocolatey",
            Self::GitHub => "GitHub",
            Self::Npm => "npm",
            Self::Pipx => "pipx",
            Self::UvTool => "uv tool",
            Self::DotNet => ".NET Tools",
            Self::Cargo => "Cargo",
            Self::PowerShellGallery => "PSGallery",
            Self::Bun => "Bun",
            Self::Pip => "pip",
            Self::Vcpkg => "vcpkg",
            Self::Unknown => "Unmanaged",
        }
    }

    pub const fn capabilities(self) -> ProviderCapabilities {
        match self {
            Self::Winget => ProviderCapabilities {
                is_dev_tool: false,
                default_enabled: true,
                supports_inventory: true,
                supports_updates: true,
                supports_live_search: true,
                supports_exact_id_install: true,
                supports_install: true,
                supports_upgrade: true,
                supports_uninstall: true,
                supports_winget_export: true,
                supports_toml_bundle: true,
                supports_scope: true,
            },
            Self::MsStore => ProviderCapabilities {
                is_dev_tool: false,
                default_enabled: true,
                supports_inventory: true,
                supports_updates: true,
                supports_live_search: true,
                supports_exact_id_install: true,
                supports_install: true,
                supports_upgrade: true,
                supports_uninstall: true,
                supports_winget_export: false,
                supports_toml_bundle: true,
                supports_scope: false,
            },
            Self::Scoop => ProviderCapabilities {
                is_dev_tool: false,
                default_enabled: true,
                supports_inventory: true,
                supports_updates: true,
                supports_live_search: false,
                supports_exact_id_install: true,
                supports_install: true,
                supports_upgrade: true,
                supports_uninstall: true,
                supports_winget_export: false,
                supports_toml_bundle: true,
                supports_scope: false,
            },
            Self::Chocolatey => ProviderCapabilities {
                is_dev_tool: false,
                default_enabled: false,
                supports_inventory: true,
                supports_updates: true,
                supports_live_search: false,
                supports_exact_id_install: true,
                supports_install: true,
                supports_upgrade: true,
                supports_uninstall: true,
                supports_winget_export: false,
                supports_toml_bundle: true,
                supports_scope: false,
            },
            Self::GitHub => ProviderCapabilities {
                is_dev_tool: false,
                default_enabled: true,
                supports_inventory: true,
                supports_updates: true,
                supports_live_search: true,
                supports_exact_id_install: true,
                supports_install: true,
                supports_upgrade: true,
                supports_uninstall: true,
                supports_winget_export: false,
                supports_toml_bundle: true,
                supports_scope: false,
            },
            Self::Npm | Self::Cargo | Self::PowerShellGallery | Self::Bun => ProviderCapabilities {
                is_dev_tool: true,
                default_enabled: true,
                supports_inventory: true,
                supports_updates: true,
                supports_live_search: true,
                supports_exact_id_install: true,
                supports_install: true,
                supports_upgrade: true,
                supports_uninstall: true,
                supports_winget_export: false,
                supports_toml_bundle: true,
                supports_scope: false,
            },
            Self::Pipx | Self::UvTool => ProviderCapabilities {
                is_dev_tool: true,
                default_enabled: true,
                supports_inventory: true,
                supports_updates: true,
                supports_live_search: false,
                supports_exact_id_install: true,
                supports_install: true,
                supports_upgrade: true,
                supports_uninstall: true,
                supports_winget_export: false,
                supports_toml_bundle: true,
                supports_scope: false,
            },
            Self::DotNet => ProviderCapabilities {
                is_dev_tool: true,
                default_enabled: true,
                supports_inventory: true,
                supports_updates: true,
                supports_live_search: true,
                supports_exact_id_install: true,
                supports_install: true,
                supports_upgrade: true,
                supports_uninstall: true,
                supports_winget_export: false,
                supports_toml_bundle: true,
                supports_scope: false,
            },
            Self::Pip | Self::Vcpkg => ProviderCapabilities {
                is_dev_tool: true,
                default_enabled: false,
                supports_inventory: true,
                supports_updates: true,
                supports_live_search: true,
                supports_exact_id_install: true,
                supports_install: true,
                supports_upgrade: true,
                supports_uninstall: true,
                supports_winget_export: false,
                supports_toml_bundle: true,
                supports_scope: false,
            },
            Self::Unknown => ProviderCapabilities {
                is_dev_tool: false,
                default_enabled: false,
                supports_inventory: false,
                supports_updates: false,
                supports_live_search: false,
                supports_exact_id_install: false,
                supports_install: false,
                supports_upgrade: false,
                supports_uninstall: false,
                supports_winget_export: false,
                supports_toml_bundle: false,
                supports_scope: false,
            },
        }
    }
}

impl fmt::Display for PackageSourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// Optional exact or glob filename patterns for disambiguating GitHub Release assets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubAssetHints {
    #[serde(default)]
    pub setup_asset: Option<String>,
    #[serde(default)]
    pub portable_asset: Option<String>,
    #[serde(default)]
    pub arm64_asset: Option<String>,
}

/// Mapping of a canonical app to one or more package manager identifiers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageSources {
    pub winget: Option<String>,
    pub scoop: Option<String>,
    pub choco: Option<String>,
    pub github_repo: Option<String>,
    #[serde(default)]
    pub github_setup_asset: Option<String>,
    #[serde(default)]
    pub github_portable_asset: Option<String>,
    #[serde(default)]
    pub github_arm64_asset: Option<String>,
    #[serde(default)]
    pub portable_available: bool,
}

impl PackageSources {
    /// Returns optional GitHub asset filename hints if any hint field is populated.
    pub fn github_asset_hints(&self) -> Option<GitHubAssetHints> {
        if self.github_setup_asset.is_none()
            && self.github_portable_asset.is_none()
            && self.github_arm64_asset.is_none()
        {
            return None;
        }
        Some(GitHubAssetHints {
            setup_asset: self.github_setup_asset.clone(),
            portable_asset: self.github_portable_asset.clone(),
            arm64_asset: self.github_arm64_asset.clone(),
        })
    }
    /// Returns the preferred source kind and package identifier according to priority order.
    pub fn preferred(&self, priority: &[PackageSourceKind]) -> Option<(PackageSourceKind, &str)> {
        for &kind in priority {
            if let Some(id) = self.id_for(kind) {
                return Some((kind, id));
            }
        }
        for kind in [
            PackageSourceKind::Winget,
            PackageSourceKind::Scoop,
            PackageSourceKind::GitHub,
            PackageSourceKind::Chocolatey,
        ] {
            if let Some(id) = self.id_for(kind) {
                return Some((kind, id));
            }
        }
        None
    }

    /// Returns the package identifier for a specific source kind, if configured.
    pub fn id_for(&self, kind: PackageSourceKind) -> Option<&str> {
        match kind {
            PackageSourceKind::Winget => self.winget.as_deref(),
            PackageSourceKind::Scoop => self.scoop.as_deref(),
            PackageSourceKind::Chocolatey => self.choco.as_deref(),
            PackageSourceKind::GitHub => self.github_repo.as_deref(),
            PackageSourceKind::MsStore
            | PackageSourceKind::Npm
            | PackageSourceKind::Pipx
            | PackageSourceKind::UvTool
            | PackageSourceKind::DotNet
            | PackageSourceKind::Cargo
            | PackageSourceKind::PowerShellGallery
            | PackageSourceKind::Bun
            | PackageSourceKind::Pip
            | PackageSourceKind::Vcpkg
            | PackageSourceKind::Unknown => None,
        }
    }

    /// Returns all configured `(PackageSourceKind, identifier)` pairs in canonical order.
    pub fn all_entries(&self) -> Vec<(PackageSourceKind, &str)> {
        [
            PackageSourceKind::Winget,
            PackageSourceKind::Scoop,
            PackageSourceKind::GitHub,
            PackageSourceKind::Chocolatey,
        ]
        .into_iter()
        .filter_map(|kind| self.id_for(kind).map(|id| (kind, id)))
        .collect()
    }
}

/// Media paths or URLs associated with a curated app entry.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppMedia {
    pub icon: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<String>,
}

/// Canonical application record stored in Altair's local SQLite catalog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogApp {
    pub slug: String,
    pub name: String,
    pub publisher: String,
    pub summary: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub badges: Vec<BadgeKind>,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub homepage: String,
    pub repository: Option<String>,
    #[serde(default)]
    pub version: String,
    pub size_mb: Option<f32>,
    #[serde(default)]
    pub installer_type: String,
    #[serde(default)]
    pub self_updating: bool,
    #[serde(default)]
    pub no_admin_required: bool,
    #[serde(default)]
    pub sources: PackageSources,
    #[serde(default)]
    pub media: AppMedia,
    #[serde(default = "default_true")]
    pub is_curated: bool,
    #[serde(default)]
    pub popularity_score: u32,
    pub updated_at: Option<String>,
}

const fn default_true() -> bool {
    true
}

impl CatalogApp {
    /// Returns true if the app carries a specific badge.
    pub fn has_badge(&self, badge: BadgeKind) -> bool {
        self.badges.contains(&badge)
    }

    /// Returns true if the app belongs to a given category slug (case-insensitive).
    pub fn in_category(&self, category_slug: &str) -> bool {
        let target = category_slug.trim();
        self.categories
            .iter()
            .any(|c| c.eq_ignore_ascii_case(target))
    }

    /// Returns deterministic monogram initials (1-2 chars) for icon fallbacks.
    pub fn monogram(&self) -> String {
        let mut chars = self
            .name
            .split_whitespace()
            .filter_map(|word| word.chars().next())
            .filter(|ch| ch.is_ascii_alphanumeric());
        let first = chars.next();
        let second = chars.next();
        match (first, second) {
            (Some(a), Some(b)) => format!("{}{}", a.to_ascii_uppercase(), b.to_ascii_uppercase()),
            (Some(a), None) => a.to_ascii_uppercase().to_string(),
            _ => "A".to_string(),
        }
    }

    /// Deterministic hue index `0..=7` for colorful squircle fallback icons.
    pub fn accent_bucket(&self) -> usize {
        self.slug.bytes().fold(0usize, |acc, b| {
            acc.wrapping_mul(31).wrapping_add(b as usize)
        }) % 8
    }
}

/// Curated one-click Starter Pack bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarterPack {
    pub slug: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub app_slugs: Vec<String>,
    pub accent_hex: String,
}

/// Software detected on the user's Windows machine via package providers or Registry ARP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub installed_version: String,
    pub available_version: Option<String>,
    pub source: PackageSourceKind,
    /// Optional provider delivering the pending update when distinct from `source`
    /// (e.g. a WinGet-installed app updated via a linked GitHub release fallback).
    #[serde(default)]
    pub update_source: Option<PackageSourceKind>,
    pub winget_id: Option<String>,
    pub catalog_slug: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_command: Option<String>,
    /// Explicit `QuietUninstallString` stored separately from raw `uninstall_command`
    /// so Silent -> Interactive fallback can always invoke the original wizard command.
    #[serde(default)]
    pub quiet_uninstall_command: Option<String>,
    /// Full ARP Registry key path (`HKEY_LOCAL_MACHINE\...` / `HKEY_CURRENT_USER\...`).
    #[serde(default)]
    pub registry_key_path: Option<String>,
    /// Normalized MSI ProductCode / `BundleProviderKey` GUID (when known).
    #[serde(default)]
    pub bundle_provider_key: Option<String>,
    /// `true` when ARP Registry marks `WindowsInstaller = 1`.
    #[serde(default)]
    pub windows_installer: bool,
    /// `true` when ARP Registry marks `NoRemove = 1` (protected from accidental deletion).
    #[serde(default)]
    pub no_remove: bool,
    /// `true` when ARP Registry marks an update/hotfix (`ParentKeyName` or `ReleaseType`).
    #[serde(default)]
    pub is_update: bool,
    /// Registry view bitness (`Some(true)` = 64-bit, `Some(false)` = WOW6432Node 32-bit).
    #[serde(default)]
    pub is_64bit: Option<bool>,
    #[serde(default)]
    pub install_scope: Option<crate::settings::InstallScope>,
    pub is_pinned: bool,
    pub is_ignored: bool,
    pub is_self_updating: bool,
    pub estimated_size_kb: Option<u64>,
    pub install_date: Option<String>,
}

/// Detected Windows installer packaging technology from Registry uninstall metadata or package source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InstallerTech {
    Msix,
    Msi,
    InnoSetup,
    Nsis,
    Portable,
    StandardExe,
}

impl InstallerTech {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Msix => "MSIX",
            Self::Msi => "MSI",
            Self::InnoSetup => "Inno Setup",
            Self::Nsis => "NSIS",
            Self::Portable => "Portable",
            Self::StandardExe => "EXE",
        }
    }
}

impl InstalledApp {
    /// Returns true if an update is available and the app is neither pinned nor ignored.
    pub fn has_pending_update(&self) -> bool {
        if self.is_pinned || self.is_ignored {
            return false;
        }
        match (&self.available_version, self.installed_version.as_str()) {
            (Some(avail), inst) => {
                !avail.trim().is_empty() && !crate::identity::versions_match_clean(inst, avail)
            }
            _ => false,
        }
    }

    /// Returns the provider responsible for executing the pending update (falling back to `source`).
    pub fn effective_update_source(&self) -> PackageSourceKind {
        self.update_source.unwrap_or(self.source)
    }

    /// Returns a collision-free identity key for UI selections, pins, ignores, and alias lookups.
    pub fn unique_identity_key(&self) -> String {
        crate::identity::namespaced_package_id(self.source, self.effective_package_id())
    }

    /// Returns `true` when Registry uninstall metadata indicates an MSI / Windows Installer package.
    pub fn is_msi(&self) -> bool {
        self.uninstall_command
            .as_deref()
            .is_some_and(|cmd| cmd.to_ascii_lowercase().contains("msiexec"))
    }

    /// Classifies the underlying Windows installer technology for trust & scope diagnostics.
    pub fn installer_tech(&self) -> InstallerTech {
        if self.source == PackageSourceKind::Scoop {
            return InstallerTech::Portable;
        }
        let cmd = self
            .uninstall_command
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let loc = self
            .install_location
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if cmd.contains("msiexec") {
            InstallerTech::Msi
        } else if cmd.contains("unins0") {
            InstallerTech::InnoSetup
        } else if loc.contains("windowsapps") || cmd.contains("msix") {
            InstallerTech::Msix
        } else if cmd.contains("uninstall.exe") || cmd.contains("nsis") {
            InstallerTech::Nsis
        } else if loc.contains("portable")
            || loc.contains("\\scoop\\")
            || (self.source == PackageSourceKind::GitHub && cmd.is_empty() && !loc.is_empty())
        {
            InstallerTech::Portable
        } else {
            InstallerTech::StandardExe
        }
    }

    /// Returns `true` when upgrading silently in per-machine mode requires Administrator privileges.
    pub fn requires_admin_msi_upgrade(&self) -> bool {
        self.install_scope == Some(crate::settings::InstallScope::Machine) && self.is_msi()
    }

    /// Returns `true` when installing/updating this app is expected to require UAC Administrator elevation.
    pub fn likely_requires_admin(&self) -> bool {
        if matches!(
            self.source,
            PackageSourceKind::Scoop
                | PackageSourceKind::Pipx
                | PackageSourceKind::UvTool
                | PackageSourceKind::DotNet
        ) {
            return false;
        }
        if self.effective_update_source() == PackageSourceKind::GitHub
            && self.install_scope != Some(crate::settings::InstallScope::Machine)
            && self.installer_tech() == InstallerTech::Portable
        {
            return false;
        }
        if self.source == PackageSourceKind::Chocolatey
            || self.install_scope == Some(crate::settings::InstallScope::Machine)
        {
            return true;
        }
        if let Some(loc) = self.install_location.as_deref() {
            let lower = loc.to_ascii_lowercase();
            if lower.contains("\\program files\\") || lower.contains("\\program files (x86)\\") {
                return true;
            }
        }
        false
    }

    /// Returns the package identifier appropriate for this entry's native `source`.
    ///
    /// Scoop, Chocolatey, GitHub portable, and dev-tool entries must always use their native ID,
    /// never an adopted `winget_id`. WinGet/Registry entries prefer `winget_id` when present.
    pub fn effective_package_id(&self) -> &str {
        match self.source {
            PackageSourceKind::MsStore
            | PackageSourceKind::Scoop
            | PackageSourceKind::Chocolatey
            | PackageSourceKind::GitHub
            | PackageSourceKind::Npm
            | PackageSourceKind::Pipx
            | PackageSourceKind::UvTool
            | PackageSourceKind::DotNet
            | PackageSourceKind::Cargo
            | PackageSourceKind::PowerShellGallery
            | PackageSourceKind::Bun
            | PackageSourceKind::Pip
            | PackageSourceKind::Vcpkg => &self.id,
            PackageSourceKind::Winget | PackageSourceKind::Unknown => {
                self.winget_id.as_deref().unwrap_or(&self.id)
            }
        }
    }

    /// Returns the normalized uppercase drive prefix (e.g. `"C:"`, `"D:"`) from `install_location`, if present.
    pub fn drive_letter(&self) -> Option<String> {
        self.install_location
            .as_deref()
            .and_then(crate::settings::AltairSettings::normalize_drive_letter)
    }

    /// Returns `true` when this app is installed on a non-system drive (anything other than `SystemDrive`, default `C:`).
    pub fn is_non_system_drive(&self) -> bool {
        let sys = crate::settings::AltairSettings::system_drive_letter();
        self.drive_letter()
            .is_some_and(|d| !d.eq_ignore_ascii_case(&sys))
    }

    /// Best-effort discovery provenance inferred from source, registry key, and folder metadata.
    pub fn detection_origin(&self) -> DetectionOrigin {
        if self.registry_key_path.is_some() {
            return DetectionOrigin::Registry;
        }
        if self.source == PackageSourceKind::GitHub && self.id.contains('/') {
            return DetectionOrigin::AltairReceipt;
        }
        if self.id.starts_with("folder::") {
            if self.publisher.eq_ignore_ascii_case("portableapps") {
                return DetectionOrigin::PortableAppsMetadata;
            }
            if self.publisher.eq_ignore_ascii_case("custom folder") {
                return DetectionOrigin::ManualRegistration;
            }
            return DetectionOrigin::CustomFolderHeuristic;
        }
        if self.source != PackageSourceKind::Unknown {
            return DetectionOrigin::PackageManager;
        }
        DetectionOrigin::Registry
    }

    /// Evidence-based confidence classification for this installed record.
    pub fn detection_confidence(&self) -> DetectionConfidence {
        match self.detection_origin() {
            DetectionOrigin::Registry
            | DetectionOrigin::PackageManager
            | DetectionOrigin::AltairReceipt
            | DetectionOrigin::PortableAppsMetadata
            | DetectionOrigin::ManualRegistration => DetectionConfidence::High,
            DetectionOrigin::CustomFolderHeuristic => {
                if !self.installed_version.trim().is_empty()
                    || self.publisher.eq_ignore_ascii_case("custom install")
                {
                    DetectionConfidence::Medium
                } else {
                    DetectionConfidence::Low
                }
            }
        }
    }

    /// Returns `true` when this record came only from loose executable folder heuristics.
    pub fn is_heuristic_discovery(&self) -> bool {
        self.detection_origin() == DetectionOrigin::CustomFolderHeuristic
    }

    /// Returns `true` when this installed record represents Altair App Store itself
    /// across WinGet (`Mayank.Altair`, legacy `dcryptoniun.AltairAppStore`), Scoop (`altair`),
    /// or Registry ARP entries (`Altair App Store`).
    pub fn is_altair_app(&self) -> bool {
        self.name.trim().eq_ignore_ascii_case("altair app store")
            || is_altair_target(Some(self.source), &self.id)
            || self.winget_id.as_deref().is_some_and(is_altair_package_id)
    }
}

/// Origin from which an installed application entry was discovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DetectionOrigin {
    #[default]
    Registry,
    PackageManager,
    AltairReceipt,
    PortableAppsMetadata,
    CustomFolderHeuristic,
    ManualRegistration,
}

impl DetectionOrigin {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Registry => "Windows Registry",
            Self::PackageManager => "Package Manager",
            Self::AltairReceipt => "Altair Receipt",
            Self::PortableAppsMetadata => "PortableApps Metadata",
            Self::CustomFolderHeuristic => "Folder Heuristic",
            Self::ManualRegistration => "Pinned Folder",
        }
    }

    pub const fn as_cli_value(self) -> &'static str {
        match self {
            Self::Registry => "registry",
            Self::PackageManager => "package-manager",
            Self::AltairReceipt => "altair-receipt",
            Self::PortableAppsMetadata => "portableapps-metadata",
            Self::CustomFolderHeuristic => "folder-heuristic",
            Self::ManualRegistration => "manual-registration",
        }
    }
}

/// Evidence-based confidence level assigned to a discovered application record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DetectionConfidence {
    #[default]
    High,
    Medium,
    Low,
}

impl DetectionConfidence {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
        }
    }

    pub const fn as_cli_value(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}

/// Returns `true` when an identifier belongs to Altair App Store (`Mayank.Altair` or legacy/bucket IDs).
pub fn is_altair_package_id(package_id: &str) -> bool {
    let lower = package_id.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "mayank.altair" | "dcryptoniun.altairappstore" | "altair.altair"
    ) || lower.ends_with("/altair")
        && (lower.starts_with("dcryptoniun") || lower.starts_with("altair"))
}

/// Source-aware variant of [`is_altair_package_id`] that also matches Scoop's `"altair-app-store"`
/// (Extras bucket) and `"altair"` (custom bucket) manifests.
pub fn is_altair_target(source: Option<PackageSourceKind>, package_id: &str) -> bool {
    if is_altair_package_id(package_id) {
        return true;
    }
    if matches!(source, Some(PackageSourceKind::Scoop)) {
        let lower = package_id.trim().to_ascii_lowercase();
        return matches!(lower.as_str(), "altair" | "altair-app-store")
            || lower.ends_with("/altair-app-store");
    }
    false
}

/// Type of package operation in the activity queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueTaskKind {
    Install,
    Update,
    Uninstall,
    Adopt,
}

impl QueueTaskKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Install => "Install",
            Self::Update => "Update",
            Self::Uninstall => "Uninstall",
            Self::Adopt => "Adopt",
        }
    }
}

/// Execution state of a queued package operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueTaskStatus {
    Queued,
    Downloading,
    Installing,
    Completed,
    Failed,
    Cancelled,
}

impl QueueTaskStatus {
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::Downloading | Self::Installing)
    }
}

/// A single install, update, or uninstall task tracked in the activity queue and audit history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueueTask {
    pub id: u64,
    pub app_slug: Option<String>,
    pub app_name: String,
    pub package_id: String,
    pub source: PackageSourceKind,
    pub kind: QueueTaskKind,
    pub status: QueueTaskStatus,
    #[serde(default)]
    pub cancelling: bool,
    pub progress: f32,
    pub speed_mbps: Option<f32>,
    #[serde(default)]
    pub previous_version: Option<String>,
    #[serde(default)]
    pub target_version: Option<String>,
    pub logs: Vec<String>,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

/// Sort order for Browse/Categories view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CatalogSort {
    #[default]
    Popular,
    Alphabetical,
    RecentlyUpdated,
}

/// Search and filter criteria for querying the local SQLite catalog.
#[derive(Debug, Clone, Default)]
pub struct CatalogQuery {
    pub text: String,
    pub category: Option<String>,
    pub foss_only: bool,
    pub portable_only: bool,
    pub no_admin_only: bool,
    pub verified_only: bool,
    pub no_telemetry_only: bool,
    pub self_updating_only: bool,
    pub include_raw_sources: bool,
    pub source_filter: Option<PackageSourceKind>,
    pub sort: CatalogSort,
    pub limit: usize,
    pub offset: usize,
}
