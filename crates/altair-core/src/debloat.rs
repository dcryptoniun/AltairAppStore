//! Pure declarative schemas, embedded TOML catalogs, and profile serialization for the
//! Altair Windows Debloater & Privacy Optimizer. Zero Win32, network, or process dependencies.

use crate::error::{AltairError, Result};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(RustEmbed)]
#[folder = "../../assets/debloat"]
struct EmbeddedDebloatAssets;

/// 3-tier safety classification modeled after O&O ShutUp10++.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RiskLevel {
    Safe,
    Moderate,
    Advanced,
}

impl RiskLevel {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Safe => "Safe",
            Self::Moderate => "Moderate",
            Self::Advanced => "Advanced",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Safe => {
                "Reversible UI, ad, and telemetry policies with zero risk to Windows Update, Store, or Gaming."
            }
            Self::Moderate => {
                "Trades optional convenience or cloud features (Bing search, Copilot UI, Widgets, Game DVR)."
            }
            Self::Advanced => {
                "Changes optional services, scheduled tasks, or OS payloads. Review impact before applying."
            }
        }
    }
}

/// Functional grouping for debloat tweaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TweakCategory {
    PrivacyTelemetry,
    WindowsAi,
    AdsSuggestions,
    StartTaskbar,
    FileExplorer,
    GamingPerformance,
    EdgeBrowser,
    SystemServices,
    ScheduledTasks,
}

impl TweakCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::PrivacyTelemetry => "Privacy & Telemetry",
            Self::WindowsAi => "Windows AI & Copilot",
            Self::AdsSuggestions => "Ads & Suggestions",
            Self::StartTaskbar => "Start Menu & Taskbar",
            Self::FileExplorer => "File Explorer",
            Self::GamingPerformance => "Gaming & Performance",
            Self::EdgeBrowser => "Microsoft Edge",
            Self::SystemServices => "Optional Services",
            Self::ScheduledTasks => "Scheduled Tasks",
        }
    }

    pub const fn is_privacy_ai_tab(self) -> bool {
        matches!(
            self,
            Self::PrivacyTelemetry | Self::WindowsAi | Self::AdsSuggestions
        )
    }

    pub const fn all() -> [Self; 9] {
        [
            Self::PrivacyTelemetry,
            Self::WindowsAi,
            Self::AdsSuggestions,
            Self::StartTaskbar,
            Self::FileExplorer,
            Self::GamingPerformance,
            Self::EdgeBrowser,
            Self::SystemServices,
            Self::ScheduledTasks,
        ]
    }
}

/// Privilege scope needed to apply a tweak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TweakScope {
    User,
    Machine,
    Mixed,
}

impl TweakScope {
    pub const fn requires_admin(self) -> bool {
        !matches!(self, Self::User)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::User => "User (No Admin)",
            Self::Machine => "System (Admin)",
            Self::Mixed => "Mixed (Admin)",
        }
    }
}

/// Contextual hardware, usage, or enterprise warning tags displayed inline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HardwareWarningTag {
    LaptopBattery,
    XboxGaming,
    Bluetooth,
    Printing,
    WindowsSearch,
    OneDrive,
    CloudSync,
    EnterprisePolicy,
}

impl HardwareWarningTag {
    pub const fn label(self) -> &'static str {
        match self {
            Self::LaptopBattery => "Laptop / battery impact",
            Self::XboxGaming => "Xbox / Game Pass impact",
            Self::Bluetooth => "Bluetooth device impact",
            Self::Printing => "Printing impact",
            Self::WindowsSearch => "Slower file search",
            Self::OneDrive => "OneDrive impact",
            Self::CloudSync => "Cloud sync impact",
            Self::EnterprisePolicy => "Managed by Policy / MDM",
        }
    }
}

/// Registry hive targeted by a declarative tweak operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RegHive {
    Hkcu,
    Hklm,
}

impl RegHive {
    pub const fn display_prefix(self) -> &'static str {
        match self {
            Self::Hkcu => "HKCU",
            Self::Hklm => "HKLM",
        }
    }

    pub const fn full_prefix(self) -> &'static str {
        match self {
            Self::Hkcu => "HKEY_CURRENT_USER",
            Self::Hklm => "HKEY_LOCAL_MACHINE",
        }
    }
}

/// Concrete Windows Registry value representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "kebab-case")]
pub enum RegValue {
    Dword(u32),
    Qword(u64),
    Sz(String),
    ExpandSz(String),
    DeleteValue,
}

impl RegValue {
    pub fn display_short(&self) -> String {
        match self {
            Self::Dword(v) => format!("DWORD {v}"),
            Self::Qword(v) => format!("QWORD {v}"),
            Self::Sz(s) | Self::ExpandSz(s) => {
                if s.is_empty() {
                    "\"\"".to_string()
                } else {
                    format!("\"{s}\"")
                }
            }
            Self::DeleteValue => "(absent)".to_string(),
        }
    }
}

/// Declarative rollback instruction for a registry tweak action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "kebab-case")]
pub enum RegUndoSpec {
    RestorePrevious,
    Value(RegValue),
    DeleteValue,
}

/// Windows service startup type managed by optional service tweaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceStartMode {
    Automatic,
    Manual,
    Disabled,
}

impl ServiceStartMode {
    pub const fn to_reg_dword(self) -> u32 {
        match self {
            Self::Automatic => 2,
            Self::Manual => 3,
            Self::Disabled => 4,
        }
    }

    pub const fn from_reg_dword(val: u32) -> Option<Self> {
        match val {
            2 => Some(Self::Automatic),
            3 => Some(Self::Manual),
            4 => Some(Self::Disabled),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Manual => "Manual",
            Self::Disabled => "Disabled",
        }
    }
}

/// Single atomic operation defined inside a [`DebloatTweakDef`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum TweakAction {
    Registry {
        hive: RegHive,
        path: String,
        name: String,
        apply: RegValue,
        undo: RegUndoSpec,
    },
    Service {
        name: String,
        apply_start: ServiceStartMode,
        undo_start: ServiceStartMode,
    },
    ScheduledTask {
        task_path: String,
        apply_enabled: bool,
        undo_enabled: bool,
    },
    OptionalFeature {
        feature_name: String,
        apply_enabled: bool,
    },
}

impl TweakAction {
    pub fn requires_admin(&self) -> bool {
        match self {
            Self::Registry { hive, .. } => matches!(hive, RegHive::Hklm),
            Self::Service { .. } | Self::ScheduledTask { .. } | Self::OptionalFeature { .. } => {
                true
            }
        }
    }

    pub fn display_target(&self) -> String {
        match self {
            Self::Registry {
                hive, path, name, ..
            } => {
                let val_lbl = if name.is_empty() { "(Default)" } else { name };
                format!("{}\\{path} → {val_lbl}", hive.display_prefix())
            }
            Self::Service { name, .. } => format!("Service: {name}"),
            Self::ScheduledTask { task_path, .. } => format!("Task: {task_path}"),
            Self::OptionalFeature { feature_name, .. } => {
                format!("Windows Feature: {feature_name}")
            }
        }
    }
}

/// Complete declarative definition of a single debloat/privacy tweak.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebloatTweakDef {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub what_may_break: String,
    pub category: TweakCategory,
    pub risk: RiskLevel,
    pub scope: TweakScope,
    #[serde(default)]
    pub win11_only: bool,
    #[serde(default)]
    pub min_build: Option<u32>,
    #[serde(default)]
    pub max_build: Option<u32>,
    #[serde(default)]
    pub warnings: Vec<HardwareWarningTag>,
    #[serde(default)]
    pub restart_explorer: bool,
    #[serde(default)]
    pub reboot_recommended: bool,
    #[serde(default)]
    pub docs_url: Option<String>,
    pub actions: Vec<TweakAction>,
}

/// 3-way classification for AppX/MSIX packages (inspired by Bloatynosy Origin).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppClassification {
    BloatCandidate,
    OptionalChoice,
    GamingXbox,
    ProtectedSystem,
}

impl AppClassification {
    pub const fn label(self) -> &'static str {
        match self {
            Self::BloatCandidate => "Bloatware Candidate",
            Self::OptionalChoice => "Optional Choice",
            Self::GamingXbox => "Gaming / Xbox",
            Self::ProtectedSystem => "Protected System",
        }
    }
}

/// Curated rule classifying an installed AppX/MSIX package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloatAppRule {
    pub package_pattern: String,
    pub display_name: String,
    pub publisher: String,
    pub classification: AppClassification,
    pub risk: RiskLevel,
    pub summary: String,
    #[serde(default)]
    pub reinstall_winget_id: Option<String>,
    #[serde(default)]
    pub reinstall_msstore_id: Option<String>,
    #[serde(default)]
    pub default_checked_in_preset: bool,
}

impl BloatAppRule {
    /// Matches an Appx package `Name` (exact or trailing-dot prefix match, e.g., `king.com.`).
    pub fn matches_package_name(&self, name: &str) -> bool {
        let pat = self.package_pattern.trim().to_ascii_lowercase();
        let target = name.trim().to_ascii_lowercase();
        if pat.ends_with('.') {
            target.starts_with(&pat)
        } else {
            target == pat
        }
    }
}

/// One-click curated preset grouping tweaks and optional promo bloatware patterns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebloatPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub risk_ceiling: RiskLevel,
    #[serde(default)]
    pub tweak_ids: Vec<String>,
    #[serde(default)]
    pub bloat_app_patterns: Vec<String>,
}

/// Portable TOML profile exported/imported by the user across PCs or after Windows upgrades.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebloatProfile {
    pub schema_version: u32,
    pub name: String,
    pub created_at_utc: String,
    #[serde(default)]
    pub enabled_tweak_ids: Vec<String>,
    #[serde(default)]
    pub removed_app_patterns: Vec<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

impl DebloatProfile {
    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| AltairError::Config(e.to_string()))
    }

    pub fn from_toml(raw: &str) -> Result<Self> {
        let parsed: Self = toml::from_str(raw).map_err(|e| AltairError::Config(e.to_string()))?;
        if parsed.schema_version != 1 {
            return Err(AltairError::Config(format!(
                "Unsupported debloat profile schema_version {} (expected 1)",
                parsed.schema_version
            )));
        }
        Ok(parsed)
    }
}

/// Live evaluated OS state for a single tweak.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "reason", rename_all = "kebab-case")]
pub enum TweakState {
    Default,
    Applied,
    Partial,
    Unsupported(String),
    ManagedByPolicy,
    Unknown,
}

impl TweakState {
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Applied => "Applied",
            Self::Partial => "Partial",
            Self::Unsupported(_) => "Unsupported",
            Self::ManagedByPolicy => "Policy-Locked",
            Self::Unknown => "Unknown",
        }
    }

    pub const fn is_applied(&self) -> bool {
        matches!(self, Self::Applied)
    }

    pub const fn is_editable(&self) -> bool {
        !matches!(self, Self::Unsupported(_) | Self::ManagedByPolicy)
    }
}

#[derive(Debug, Deserialize)]
struct TweaksFile {
    schema_version: u32,
    tweaks: Vec<DebloatTweakDef>,
}

#[derive(Debug, Deserialize)]
struct BloatAppsFile {
    schema_version: u32,
    apps: Vec<BloatAppRule>,
}

#[derive(Debug, Deserialize)]
struct PresetsFile {
    schema_version: u32,
    presets: Vec<DebloatPreset>,
}

fn read_embedded_utf8(name: &str) -> Result<String> {
    let asset = EmbeddedDebloatAssets::get(name)
        .ok_or_else(|| AltairError::Config(format!("Missing embedded debloat asset: {name}")))?;
    std::str::from_utf8(asset.data.as_ref())
        .map(str::to_owned)
        .map_err(|e| AltairError::Config(format!("Invalid UTF-8 in {name}: {e}")))
}

/// Loads all built-in declarative debloat tweaks from `assets/debloat/tweaks.toml`.
pub fn load_embedded_tweaks() -> Result<Vec<DebloatTweakDef>> {
    let raw = read_embedded_utf8("tweaks.toml")?;
    let file: TweaksFile = toml::from_str(&raw).map_err(|e| AltairError::Config(e.to_string()))?;
    if file.schema_version != 1 {
        return Err(AltairError::Config(format!(
            "Unsupported tweaks.toml schema_version {}",
            file.schema_version
        )));
    }
    Ok(file.tweaks)
}

/// Loads all 3-way classified AppX/MSIX bloatware rules from `assets/debloat/bloat_apps.toml`.
pub fn load_embedded_bloat_rules() -> Result<Vec<BloatAppRule>> {
    let raw = read_embedded_utf8("bloat_apps.toml")?;
    let file: BloatAppsFile =
        toml::from_str(&raw).map_err(|e| AltairError::Config(e.to_string()))?;
    if file.schema_version != 1 {
        return Err(AltairError::Config(format!(
            "Unsupported bloat_apps.toml schema_version {}",
            file.schema_version
        )));
    }
    Ok(file.apps)
}

/// Loads all curated debloat presets from `assets/debloat/presets.toml`.
pub fn load_embedded_presets() -> Result<Vec<DebloatPreset>> {
    let raw = read_embedded_utf8("presets.toml")?;
    let file: PresetsFile = toml::from_str(&raw).map_err(|e| AltairError::Config(e.to_string()))?;
    if file.schema_version != 1 {
        return Err(AltairError::Config(format!(
            "Unsupported presets.toml schema_version {}",
            file.schema_version
        )));
    }
    Ok(file.presets)
}

/// Strictly validates the entire declarative catalog for uniqueness, completeness, build bounds,
/// and cross-file references.
pub fn validate_debloat_catalog(
    tweaks: &[DebloatTweakDef],
    apps: &[BloatAppRule],
    presets: &[DebloatPreset],
) -> Result<()> {
    let mut tweak_by_id: BTreeMap<&str, &DebloatTweakDef> = BTreeMap::new();
    for t in tweaks {
        if t.id.trim().is_empty()
            || !t
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(AltairError::Config(format!("Invalid tweak id '{}'", t.id)));
        }
        if t.title.trim().is_empty()
            || t.summary.trim().len() < 10
            || t.what_may_break.trim().is_empty()
        {
            return Err(AltairError::Config(format!(
                "Tweak '{}' is missing title, summary, or what_may_break copy",
                t.id
            )));
        }
        if t.actions.is_empty() {
            return Err(AltairError::Config(format!(
                "Tweak '{}' defines zero actions",
                t.id
            )));
        }
        if let (Some(min_b), Some(max_b)) = (t.min_build, t.max_build)
            && min_b > max_b
        {
            return Err(AltairError::Config(format!(
                "Tweak '{}' has min_build ({min_b}) > max_build ({max_b})",
                t.id
            )));
        }
        if tweak_by_id.insert(t.id.as_str(), t).is_some() {
            return Err(AltairError::Config(format!(
                "Duplicate tweak id '{}'",
                t.id
            )));
        }
    }

    let mut seen_patterns = HashSet::new();
    for a in apps {
        if a.package_pattern.trim().is_empty() || a.display_name.trim().is_empty() {
            return Err(AltairError::Config(
                "Bloat app rule has empty pattern or display_name".into(),
            ));
        }
        if !seen_patterns.insert(a.package_pattern.to_ascii_lowercase()) {
            return Err(AltairError::Config(format!(
                "Duplicate bloat app pattern '{}'",
                a.package_pattern
            )));
        }
        if matches!(
            a.classification,
            AppClassification::ProtectedSystem
                | AppClassification::OptionalChoice
                | AppClassification::GamingXbox
        ) && a.default_checked_in_preset
        {
            return Err(AltairError::Config(format!(
                "App rule '{}' ({:?}) must never have default_checked_in_preset = true",
                a.package_pattern, a.classification
            )));
        }
    }

    let mut seen_presets = HashSet::new();
    for p in presets {
        if !seen_presets.insert(p.id.as_str()) {
            return Err(AltairError::Config(format!(
                "Duplicate preset id '{}'",
                p.id
            )));
        }
        for tid in &p.tweak_ids {
            let Some(t) = tweak_by_id.get(tid.as_str()) else {
                return Err(AltairError::Config(format!(
                    "Preset '{}' references unknown tweak '{}'",
                    p.id, tid
                )));
            };
            if t.risk > p.risk_ceiling {
                return Err(AltairError::Config(format!(
                    "Preset '{}' (ceiling {:?}) includes higher-risk tweak '{}' ({:?})",
                    p.id, p.risk_ceiling, t.id, t.risk
                )));
            }
        }
        for pat in &p.bloat_app_patterns {
            let Some(rule) = apps
                .iter()
                .find(|a| a.package_pattern.eq_ignore_ascii_case(pat))
            else {
                return Err(AltairError::Config(format!(
                    "Preset '{}' references unknown app pattern '{}'",
                    p.id, pat
                )));
            };
            if rule.classification != AppClassification::BloatCandidate {
                return Err(AltairError::Config(format!(
                    "Preset '{}' must not include non-bloat app '{}'",
                    p.id, pat
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_debloat_catalog_is_valid_and_safe() {
        let tweaks = load_embedded_tweaks().expect("tweaks.toml must parse");
        let apps = load_embedded_bloat_rules().expect("bloat_apps.toml must parse");
        let presets = load_embedded_presets().expect("presets.toml must parse");

        validate_debloat_catalog(&tweaks, &apps, &presets).expect("catalog validation must pass");
        assert!(tweaks.len() >= 35, "expected rich tweak library");
        assert!(apps.len() >= 25, "expected comprehensive bloat rules");
        assert_eq!(presets.len(), 4);

        let safe = presets
            .iter()
            .find(|p| p.id == "safe-recommended")
            .expect("safe-recommended preset missing");
        assert_eq!(safe.risk_ceiling, RiskLevel::Safe);
        assert!(
            safe.bloat_app_patterns.is_empty(),
            "safe preset must not remove apps"
        );
        for tid in &safe.tweak_ids {
            let t = tweaks.iter().find(|t| t.id == *tid).unwrap();
            assert_eq!(t.risk, RiskLevel::Safe);
            assert!(
                !matches!(
                    t.category,
                    TweakCategory::SystemServices | TweakCategory::ScheduledTasks
                ),
                "safe preset must never disable services or scheduled tasks: {}",
                t.id
            );
        }
    }

    #[test]
    fn debloat_profile_roundtrip_and_version_check() {
        let profile = DebloatProfile {
            schema_version: 1,
            name: "My Clean PC".into(),
            created_at_utc: "2026-12-22T15:00:00Z".into(),
            enabled_tweak_ids: vec!["privacy-advertising-id".into()],
            removed_app_patterns: vec!["Clipchamp.Clipchamp".into()],
            notes: Some("Clean gaming setup".into()),
        };
        let encoded = profile.to_toml().unwrap();
        let decoded = DebloatProfile::from_toml(&encoded).unwrap();
        assert_eq!(decoded, profile);

        let bad = "schema_version = 99\nname = 'x'\ncreated_at_utc = ''\n";
        assert!(DebloatProfile::from_toml(bad).is_err());
    }

    #[test]
    fn bloat_pattern_matching_handles_exact_and_prefix() {
        let exact = BloatAppRule {
            package_pattern: "Clipchamp.Clipchamp".into(),
            display_name: "Clipchamp".into(),
            publisher: "Microsoft".into(),
            classification: AppClassification::BloatCandidate,
            risk: RiskLevel::Safe,
            summary: "Video editor app.".into(),
            reinstall_winget_id: None,
            reinstall_msstore_id: None,
            default_checked_in_preset: true,
        };
        assert!(exact.matches_package_name("clipchamp.clipchamp"));
        assert!(!exact.matches_package_name("Clipchamp.ClipchampBeta"));

        let prefix = BloatAppRule {
            package_pattern: "king.com.".into(),
            ..exact
        };
        assert!(prefix.matches_package_name("king.com.CandyCrushSaga"));
        assert!(!prefix.matches_package_name("king.games.other"));
    }
}
