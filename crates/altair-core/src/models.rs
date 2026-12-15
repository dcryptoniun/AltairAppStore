use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;

/// The 16 primary curated software categories in the Altair catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    BrowsersPrivacy,
    DeveloperTerminal,
    MediaEntertainment,
    DesignCreativity,
    ProductivityNotes,
    SystemUtilities,
    CustomizationTheming,
    HardwareDrivers,
    GamingEmulators,
    SecurityNetworking,
    Communication,
    AiLocalModels,
    FileTransferCloud,
    EducationScience,
    FinanceCrypto,
    OpenSourceGems,
}

impl Category {
    /// Returns all 16 core categories in canonical display order.
    pub const fn all() -> &'static [Category] {
        &[
            Self::BrowsersPrivacy,
            Self::DeveloperTerminal,
            Self::MediaEntertainment,
            Self::DesignCreativity,
            Self::ProductivityNotes,
            Self::SystemUtilities,
            Self::CustomizationTheming,
            Self::HardwareDrivers,
            Self::GamingEmulators,
            Self::SecurityNetworking,
            Self::Communication,
            Self::AiLocalModels,
            Self::FileTransferCloud,
            Self::EducationScience,
            Self::FinanceCrypto,
            Self::OpenSourceGems,
        ]
    }

    /// Stable slug identifier used in `.toml` manifests and SQLite.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::BrowsersPrivacy => "browsers",
            Self::DeveloperTerminal => "developer",
            Self::MediaEntertainment => "media",
            Self::DesignCreativity => "design",
            Self::ProductivityNotes => "productivity",
            Self::SystemUtilities => "utilities",
            Self::CustomizationTheming => "customization",
            Self::HardwareDrivers => "hardware",
            Self::GamingEmulators => "gaming",
            Self::SecurityNetworking => "security",
            Self::Communication => "communication",
            Self::AiLocalModels => "ai",
            Self::FileTransferCloud => "cloud",
            Self::EducationScience => "education",
            Self::FinanceCrypto => "finance",
            Self::OpenSourceGems => "foss-gems",
        }
    }

    /// Human-readable category name for storefront headers and chips.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::BrowsersPrivacy => "Browsers & Privacy",
            Self::DeveloperTerminal => "Developer & Terminal",
            Self::MediaEntertainment => "Media & Entertainment",
            Self::DesignCreativity => "Design & Creativity",
            Self::ProductivityNotes => "Productivity & Notes",
            Self::SystemUtilities => "System & Utilities",
            Self::CustomizationTheming => "Customization & UI",
            Self::HardwareDrivers => "Hardware & Diagnostics",
            Self::GamingEmulators => "Gaming & Emulators",
            Self::SecurityNetworking => "Security & Networking",
            Self::Communication => "Communication",
            Self::AiLocalModels => "AI & Local Models",
            Self::FileTransferCloud => "File Transfer & Cloud",
            Self::EducationScience => "Education & Science",
            Self::FinanceCrypto => "Finance & Budgeting",
            Self::OpenSourceGems => "Open Source Gems",
        }
    }

    /// Short label for compact quick-filter chips.
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::BrowsersPrivacy => "Browsers",
            Self::DeveloperTerminal => "Dev",
            Self::MediaEntertainment => "Media",
            Self::DesignCreativity => "Design",
            Self::ProductivityNotes => "Productivity",
            Self::SystemUtilities => "Utilities",
            Self::CustomizationTheming => "Themes & UI",
            Self::HardwareDrivers => "Hardware",
            Self::GamingEmulators => "Gaming",
            Self::SecurityNetworking => "Security",
            Self::Communication => "Chat",
            Self::AiLocalModels => "AI",
            Self::FileTransferCloud => "Transfer",
            Self::EducationScience => "Education",
            Self::FinanceCrypto => "Finance",
            Self::OpenSourceGems => "FOSS Gems",
        }
    }

    /// Parses a category from its slug or legacy alias.
    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug.trim().to_ascii_lowercase().as_str() {
            "browsers" | "browsers-privacy" | "privacy" => Some(Self::BrowsersPrivacy),
            "developer" | "developer-terminal" | "dev" | "terminal" => {
                Some(Self::DeveloperTerminal)
            }
            "media" | "media-entertainment" | "video" | "audio" => Some(Self::MediaEntertainment),
            "design" | "design-creativity" | "creative" => Some(Self::DesignCreativity),
            "productivity" | "productivity-notes" | "notes" => Some(Self::ProductivityNotes),
            "utilities" | "system" | "system-utilities" => Some(Self::SystemUtilities),
            "customization" | "customization-theming" | "themes" | "ui" | "tweaks" => {
                Some(Self::CustomizationTheming)
            }
            "hardware" | "hardware-drivers" | "drivers" | "diagnostics" => {
                Some(Self::HardwareDrivers)
            }
            "gaming" | "gaming-emulators" | "games" => Some(Self::GamingEmulators),
            "security" | "security-networking" | "networking" => Some(Self::SecurityNetworking),
            "communication" | "chat" | "messaging" => Some(Self::Communication),
            "ai" | "ai-local-models" | "llm" => Some(Self::AiLocalModels),
            "cloud" | "file-transfer" | "file-transfer-cloud" => Some(Self::FileTransferCloud),
            "education" | "education-science" | "science" | "study" => Some(Self::EducationScience),
            "finance" | "finance-crypto" | "budgeting" | "money" | "crypto" => {
                Some(Self::FinanceCrypto)
            }
            "foss-gems" | "open-source-gems" | "foss" => Some(Self::OpenSourceGems),
            _ => None,
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// Trust & capability badges displayed on app cards and detail headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BadgeKind {
    Foss,
    Portable,
    Verified,
    NoTelemetry,
    SelfUpdating,
    #[serde(alias = "no-admin")]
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

/// Supported package manager backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageSourceKind {
    Winget,
    Scoop,
    Chocolatey,
    GitHub,
    Unknown,
}

impl PackageSourceKind {
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Winget => "WinGet",
            Self::Scoop => "Scoop",
            Self::Chocolatey => "Chocolatey",
            Self::GitHub => "GitHub",
            Self::Unknown => "Unmanaged",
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
            PackageSourceKind::Unknown => None,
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

    /// Returns true if the app belongs to a given category slug.
    pub fn in_category(&self, category: Category) -> bool {
        let target = category.slug();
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

/// Software detected on the user's Windows machine via WinGet or Registry ARP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub installed_version: String,
    pub available_version: Option<String>,
    pub source: PackageSourceKind,
    pub winget_id: Option<String>,
    pub catalog_slug: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_command: Option<String>,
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
            (Some(avail), inst) => !avail.is_empty() && avail != inst,
            _ => false,
        }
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
        if self.source == PackageSourceKind::Scoop {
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
    /// Scoop, Chocolatey, and GitHub portable entries must always use their native ID,
    /// never an adopted `winget_id`. WinGet/Registry entries prefer `winget_id` when present.
    pub fn effective_package_id(&self) -> &str {
        match self.source {
            PackageSourceKind::Scoop
            | PackageSourceKind::Chocolatey
            | PackageSourceKind::GitHub => &self.id,
            PackageSourceKind::Winget | PackageSourceKind::Unknown => {
                self.winget_id.as_deref().unwrap_or(&self.id)
            }
        }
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

/// Returns `true` when an identifier belongs to Altair App Store (`Mayank.Altair` or legacy/bucket IDs).
pub fn is_altair_package_id(package_id: &str) -> bool {
    let lower = package_id.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "mayank.altair" | "dcryptoniun.altairappstore" | "altair.altair"
    ) || lower.ends_with("/altair")
        && (lower.starts_with("dcryptoniun") || lower.starts_with("altair"))
}

/// Source-aware variant of [`is_altair_package_id`] that also matches Scoop's short `"altair"` manifest.
pub fn is_altair_target(source: Option<PackageSourceKind>, package_id: &str) -> bool {
    if is_altair_package_id(package_id) {
        return true;
    }
    matches!(source, Some(PackageSourceKind::Scoop))
        && package_id.trim().eq_ignore_ascii_case("altair")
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
    pub category: Option<Category>,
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
