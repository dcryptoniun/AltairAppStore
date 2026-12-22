//! Immutable safety denylists and strict input validators for Altair Debloater.
//! Enforced both in the planner/UI and re-enforced inside `altair-elevator.exe` (defense in depth).

use altair_core::{DebloatTweakDef, RegHive, TweakAction};
use anyhow::{Result, bail};

use crate::debloat::env::SystemEnvironment;

/// Critical Windows/runtime AppX packages that must NEVER be removed or offered for removal.
const PROTECTED_APPX_EXACT: &[&str] = &[
    "microsoft.windowsstore",
    "microsoft.desktopappinstaller",
    "microsoft.sechealthui",
    "microsoft.storepurchaseapp",
    "microsoft.windowsterminal",
    "windows.immersivecontrolpanel",
    "windows.cbsPreview",
    "microsoft.windows.shellexperiencehost",
    "microsoft.windows.startmenuexperiencehost",
    "microsoft.windows.search",
    "microsoft.windows.clouddexperiencehost",
    "microsoft.windows.oobepreview",
    "microsoft.windows.oobenetworkcaptiveportal",
    "microsoft.windows.oobenetworkconnectionflow",
    "microsoft.windows.contentdeliverymanager",
    "microsoft.windows.narratorquickstart",
    "microsoft.windows.capturepicker",
    "microsoft.windows.assignedaccesslockapp",
    "microsoft.windows.pinningconfirmationdialog",
    "microsoft.windows.xgpuejectdialog",
    "microsoft.lockapp",
    "microsoft.aad.brokerplugin",
    "microsoft.accountsControl",
    "microsoft.asynctextservice",
    "microsoft.creddialoghost",
    "microsoft.ecapp",
    "microsoft.win32webviewhost",
    "microsoft.edgewebview2runtime",
    "microsoft.microsoftedge.stable",
    "microsoft.microsoftedgedevtoolsclient",
    "microsoftwindows.client.cbs",
    "microsoftwindows.client.core",
    "microsoftwindows.undockeddevkit",
    "c5e2524a-ea46-4f67-841f-6a9465d9d515",
    "e2a4f912-2574-4a75-9bb0-0d023378592b",
    "f46d4000-fd22-4db4-ac8e-4e1ddde828fe",
    "1527c705-839a-4832-9118-54d4bd6a0c89",
    "altairappstore",
    "com.dc.altair",
    "com.dc.altairdev",
];

const PROTECTED_APPX_PREFIXES: &[&str] = &[
    "microsoft.vclibs.",
    "microsoft.ui.xaml.",
    "microsoft.net.native.",
    "microsoft.windowsappruntime.",
    "microsoft.windows.shell",
    "microsoft.directx",
    "microsoft.gamingservices",
    "altair",
];

/// Critical Windows services that must NEVER be disabled by Altair Debloater.
const PROTECTED_SERVICES: &[&str] = &[
    "windefend",
    "securityhealthservice",
    "wdnissvc",
    "sense",
    "wuauserv",
    "trustedinstaller",
    "usosvc",
    "waasmedicsvc",
    "bits",
    "cryptsvc",
    "installservice",
    "clipsvc",
    "appxsvc",
    "mpssvc",
    "bfe",
    "rpcss",
    "rpc ept mapper",
    "rpceptmapper",
    "dcomlaunch",
    "eventlog",
    "eventSystem",
    "plugplay",
    "power",
    "profsvc",
    "samss",
    "lsm",
    "lsass",
    "winmgmt",
    "wscsvc",
    "dhcp",
    "dnscache",
    "netman",
    "nsi",
    "wlansvc",
    "lanmanworkstation",
    "audiosrv",
    "audioendpointbuilder",
    "themes",
    "schedule",
    "tokenbroker",
    "wlidsvc",
    "bdesvc",
];

/// Explicit allowlist of non-critical telemetry/feedback scheduled tasks permitted for toggling.
const ALLOWED_SCHEDULED_TASKS: &[&str] = &[
    r"\microsoft\windows\application experience\microsoft compatibility appraiser",
    r"\microsoft\windows\application experience\programdataupdater",
    r"\microsoft\windows\application experience\startupapptask",
    r"\microsoft\windows\customer experience improvement program\consolidator",
    r"\microsoft\windows\customer experience improvement program\usbceip",
    r"\microsoft\windows\feedback\siuf\dmclient",
    r"\microsoft\windows\feedback\siuf\dmclientonscenariodownload",
    r"\microsoft\windows\autochk\proxy",
];

/// Explicit allowlist of Windows optional features permitted for toggling.
const ALLOWED_OPTIONAL_FEATURES: &[&str] = &["recall"];

/// Explicit allowlist of registry subtree prefixes safe for debloat policy/preference writes.
const ALLOWED_HKCU_PREFIXES: &[&str] = &[
    r"software\microsoft\windows\currentversion\advertisinginfo",
    r"software\microsoft\windows\currentversion\privacy",
    r"software\microsoft\windows\currentversion\contentdeliverymanager",
    r"software\microsoft\windows\currentversion\explorer",
    r"software\microsoft\windows\currentversion\search",
    r"software\microsoft\windows\currentversion\searchsettings",
    r"software\microsoft\windows\currentversion\userprofileengagement",
    r"software\microsoft\windows\currentversion\gamedvr",
    r"software\microsoft\siuf\rules",
    r"software\microsoft\input\tipc",
    r"software\microsoft\personalization\settings",
    r"software\microsoft\speech_onecore\settings\onlinespeechprivacy",
    r"software\microsoft\gamebar",
    r"software\policies\microsoft\windows\windowscopilot",
    r"software\policies\microsoft\windows\explorer",
    r"software\classes\clsid\{86ca1aa0-34aa-4e8b-a50f-50c9a3964536}",
    r"system\gameconfigstore",
    r"control panel\desktop",
];

const ALLOWED_HKLM_PREFIXES: &[&str] = &[
    r"software\policies\microsoft\windows\datacollection",
    r"software\policies\microsoft\windows\system",
    r"software\policies\microsoft\windows\cloudcontent",
    r"software\policies\microsoft\windows\handwritingerrorreports",
    r"software\policies\microsoft\windows\locationandsensors",
    r"software\policies\microsoft\windows\windowscopilot",
    r"software\policies\microsoft\windows\windowsai",
    r"software\policies\microsoft\windows\deliveryoptimization",
    r"software\policies\microsoft\dsh",
    r"software\policies\microsoft\edge",
    r"software\policies\windowsnotepad",
    r"software\microsoft\windows\currentversion\policies\paint",
    r"software\microsoft\windows\currentversion\device metadata",
    r"software\microsoft\windows\windows error reporting",
];

const DENIED_REGISTRY_SUBSTRINGS: &[&str] = &[
    "windows defender",
    "security center",
    "windefend",
    "deviceguard",
    "smartscreen",
    "windowsupdate",
    "au\\",
    "\\sam",
    "\\security\\",
    "currentcontrolset\\control\\session manager",
    "currentcontrolset\\control\\lsa",
    "image file execution options",
    "winlogon",
    "safeboot",
];

/// Returns `true` if `package_name` (or full name) matches a critical OS/Store/runtime package.
pub fn is_protected_appx(package_name: &str) -> bool {
    let lower = package_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    // Strip `_version_arch_...` if caller passed PackageFullName or PackageFamilyName.
    let short_name = lower.split('_').next().unwrap_or(&lower);
    if PROTECTED_APPX_EXACT
        .iter()
        .any(|p| short_name.eq_ignore_ascii_case(p))
    {
        return true;
    }
    PROTECTED_APPX_PREFIXES
        .iter()
        .any(|prefix| short_name.starts_with(prefix))
}

/// Returns `true` if `service_name` belongs to the immutable protected OS service denylist.
pub fn is_protected_service(service_name: &str) -> bool {
    let lower = service_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    PROTECTED_SERVICES
        .iter()
        .any(|s| lower.eq_ignore_ascii_case(s))
}

/// Returns `true` if a registry target is denied or outside the explicit safe policy allowlist.
pub fn is_protected_registry_target(hive: RegHive, path: &str, name: &str) -> bool {
    let norm_path = path
        .trim()
        .replace('/', "\\")
        .trim_matches('\\')
        .to_ascii_lowercase();
    if norm_path.is_empty()
        || norm_path.contains("..")
        || norm_path.contains('\0')
        || name.contains('\0')
    {
        return true;
    }
    if DENIED_REGISTRY_SUBSTRINGS
        .iter()
        .any(|needle| norm_path.contains(needle))
    {
        return true;
    }
    let prefixes = match hive {
        RegHive::Hkcu => ALLOWED_HKCU_PREFIXES,
        RegHive::Hklm => ALLOWED_HKLM_PREFIXES,
    };
    !prefixes
        .iter()
        .any(|p| norm_path == *p || norm_path.starts_with(&format!("{p}\\")))
}

/// Returns `true` if `task_path` is NOT inside the explicit non-critical telemetry task allowlist.
pub fn is_protected_scheduled_task(task_path: &str) -> bool {
    let norm = task_path.trim().replace('/', "\\").to_ascii_lowercase();
    !ALLOWED_SCHEDULED_TASKS.iter().any(|t| norm == *t)
}

/// Validates an AppX package name / PackageFullName / PackageFamilyName against injection.
pub fn validate_appx_package_name(name: &str) -> Result<()> {
    let trimmed = name.trim();
    if trimmed.len() < 3 || trimmed.len() > 220 {
        bail!("Invalid AppX package identifier length: '{trimmed}'");
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        bail!("AppX package identifier contains disallowed characters: '{trimmed}'");
    }
    if is_protected_appx(trimmed) {
        bail!("Refusing to remove protected Windows component: '{trimmed}'");
    }
    Ok(())
}

/// Validates a Windows service name against shell/path injection and protected denylist.
pub fn validate_service_name(name: &str) -> Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        bail!("Invalid Windows service name: '{trimmed}'");
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        bail!("Windows service name contains disallowed characters: '{trimmed}'");
    }
    if is_protected_service(trimmed) {
        bail!("Refusing to modify protected Windows service: '{trimmed}'");
    }
    Ok(())
}

/// Validates a scheduled task path against the explicit safe allowlist.
pub fn validate_scheduled_task_path(task_path: &str) -> Result<()> {
    let trimmed = task_path.trim();
    if trimmed.is_empty() || trimmed.contains(['\0', '\r', '\n', '"', ';', '&', '|', '`']) {
        bail!("Invalid scheduled task path: '{trimmed}'");
    }
    if is_protected_scheduled_task(trimmed) {
        bail!("Refusing to modify non-allowlisted scheduled task: '{trimmed}'");
    }
    Ok(())
}

/// Validates an optional Windows feature name against the explicit safe allowlist.
pub fn validate_optional_feature_name(feature_name: &str) -> Result<()> {
    let lower = feature_name.trim().to_ascii_lowercase();
    if !ALLOWED_OPTIONAL_FEATURES.iter().any(|f| lower == *f) {
        bail!("Refusing to modify non-allowlisted Windows feature: '{feature_name}'");
    }
    Ok(())
}

/// Validates a single [`TweakAction`] unconditionally against all immutable denylists.
pub fn validate_tweak_action(action: &TweakAction) -> Result<()> {
    match action {
        TweakAction::Registry {
            hive, path, name, ..
        } => {
            if is_protected_registry_target(*hive, path, name) {
                bail!(
                    "Refusing protected or non-allowlisted registry target: {}\\{path} ({name})",
                    hive.display_prefix()
                );
            }
            Ok(())
        }
        TweakAction::Service { name, .. } => validate_service_name(name),
        TweakAction::ScheduledTask { task_path, .. } => validate_scheduled_task_path(task_path),
        TweakAction::OptionalFeature { feature_name, .. } => {
            validate_optional_feature_name(feature_name)
        }
    }
}

/// Checks OS build requirements, MDM/enterprise locks, and safety rules for a tweak.
pub fn check_tweak_compatibility(
    tweak: &DebloatTweakDef,
    env: &SystemEnvironment,
) -> std::result::Result<(), String> {
    if tweak.win11_only && !env.is_windows_11() {
        return Err("Windows 11 only".to_string());
    }
    if let Some(min_b) = tweak.min_build
        && env.os_build > 0
        && env.os_build < min_b
    {
        return Err(format!("Requires Windows build {min_b}+"));
    }
    if let Some(max_b) = tweak.max_build
        && env.os_build > 0
        && env.os_build > max_b
    {
        return Err(format!("Applies only up to build {max_b}"));
    }
    Ok(())
}

/// Full execution validation combining immutable denylist checks and OS/MDM constraints.
pub fn validate_tweak_for_execution(
    tweak: &DebloatTweakDef,
    env: &SystemEnvironment,
) -> Result<()> {
    if let Err(reason) = check_tweak_compatibility(tweak, env) {
        bail!("Tweak '{}' is unsupported: {reason}", tweak.id);
    }
    if env.is_mdm_or_domain_managed
        && tweak
            .warnings
            .contains(&altair_core::HardwareWarningTag::EnterprisePolicy)
    {
        bail!(
            "Tweak '{}' is locked because this device is domain-joined or MDM-managed",
            tweak.id
        );
    }
    for action in &tweak.actions {
        validate_tweak_action(action)?;
    }
    Ok(())
}
