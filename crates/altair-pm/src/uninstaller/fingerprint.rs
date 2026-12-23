use altair_core::PackageSourceKind;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Maximum bytes read from an uninstaller executable when probing framework markers.
const MAX_PE_PROBE_BYTES: usize = 4 * 1024 * 1024;

/// Detected installer/uninstaller framework technology (superset of `altair_core::InstallerTech`
/// matching BCUninstaller's `UninstallerType` plus modern Windows installers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum UninstallerKind {
    Msiexec,
    InnoSetup,
    Nsis,
    WixBurn,
    InstallShield,
    Squirrel,
    AdvancedInstaller,
    Steam,
    SdbInst,
    WindowsFeature,
    WindowsUpdate,
    StoreApp,
    PowerShell,
    Oculus,
    Scoop,
    Chocolatey,
    Winget,
    DevTool,
    SimpleDelete,
    #[default]
    Unknown,
}

impl UninstallerKind {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Msiexec => "MSI",
            Self::InnoSetup => "Inno Setup",
            Self::Nsis => "NSIS",
            Self::WixBurn => "WiX Burn",
            Self::InstallShield => "InstallShield",
            Self::Squirrel => "Squirrel",
            Self::AdvancedInstaller => "Advanced Installer",
            Self::Steam => "Steam",
            Self::SdbInst => "SdbInst",
            Self::WindowsFeature => "Windows Feature",
            Self::WindowsUpdate => "Windows Update",
            Self::StoreApp => "Microsoft Store",
            Self::PowerShell => "PowerShell",
            Self::Oculus => "Oculus",
            Self::Scoop => "Scoop",
            Self::Chocolatey => "Chocolatey",
            Self::Winget => "WinGet",
            Self::DevTool => "Dev Tool",
            Self::SimpleDelete => "Portable / Direct Delete",
            Self::Unknown => "Custom EXE",
        }
    }

    /// Returns `true` if this uninstaller must be serialized on the shared system/MSI mutex
    /// (matching BCUninstaller's `BulkUninstallTask.CheckForTypeCollisions`).
    pub const fn requires_system_mutex(self) -> bool {
        matches!(
            self,
            Self::Msiexec
                | Self::InstallShield
                | Self::WixBurn
                | Self::AdvancedInstaller
                | Self::SdbInst
                | Self::WindowsFeature
                | Self::WindowsUpdate
                | Self::Chocolatey
                | Self::PowerShell
                | Self::Unknown
        )
    }

    /// Returns `true` if this uninstaller type can safely run alongside other non-colliding
    /// uninstallers when publisher and install directory do not overlap.
    pub const fn can_run_concurrently(self) -> bool {
        !self.requires_system_mutex()
    }
}

/// Confidence level for running an uninstaller silently without hanging on a hidden prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SilentSupport {
    /// Explicit `QuietUninstallString` or deterministic silent flags (MSI, Inno, NSIS, WiX, Store).
    High,
    /// Framework supports silent flags in most cases, though some packages still show UI (InstallShield).
    Medium,
    /// No silent mode available — run interactively immediately.
    None,
    /// Custom/unknown uninstaller — do not inject speculative flags.
    Unknown,
}

/// Mode used when synthesizing `msiexec.exe` uninstall arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsiQuietMode {
    /// Completely unattended (`/qn`).
    Silent,
    /// Basic progress bar only (BCU's default `MsiUninstallModes.QuietUninstall` uses `/qb`).
    BasicUi,
    /// Full interactive wizard.
    Interactive,
}

/// Synthesized command representation (program + isolated arguments, never a shell string).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UninstallCommandSpec {
    pub program: String,
    pub args: Vec<String>,
}

/// Complete fingerprinting outcome for an installed application's uninstaller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UninstallFingerprint {
    pub kind: UninstallerKind,
    pub silent_support: SilentSupport,
    pub exe_path: Option<String>,
    pub silent_command: Option<UninstallCommandSpec>,
    pub interactive_command: Option<UninstallCommandSpec>,
    /// True when NSIS has no extra arguments and BCU's `%TEMP%\<rand>_uninst.exe _?=<dir>` trick applies.
    pub nsis_temp_copy_eligible: bool,
    pub requires_system_mutex: bool,
    pub bundle_provider_key: Option<String>,
    pub has_explicit_quiet_string: bool,
    pub warning: Option<String>,
}

/// Source of an Authenticode signature lookup, ordered per BCUninstaller's `CertificateGetter.cs`
/// (app executables first, because signatures inside the MSI cache are modified and fail verification).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertLookupCandidate {
    AppExecutable(PathBuf),
    UninstallerExecutable(PathBuf),
    MsiProductGuid(String),
}

/// Builds the preferred certificate-verification candidate order:
/// primary app executables → uninstaller binary → MSI store product code last.
pub fn authenticode_candidate_order(
    app_executables: &[PathBuf],
    uninstaller_exe: Option<&Path>,
    bundle_provider_key: Option<&str>,
) -> Vec<CertLookupCandidate> {
    let mut out = Vec::new();
    for exe in app_executables.iter().take(2) {
        out.push(CertLookupCandidate::AppExecutable(exe.clone()));
    }
    if let Some(u) = uninstaller_exe {
        let name = u
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name != "msiexec.exe" && name != "msiexec" {
            out.push(CertLookupCandidate::UninstallerExecutable(u.to_path_buf()));
        }
    }
    if let Some(guid) = bundle_provider_key.and_then(extract_guid) {
        out.push(CertLookupCandidate::MsiProductGuid(guid));
    }
    out
}

/// Extracts a `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}` GUID from text (normalized uppercase with braces).
pub fn extract_guid(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    for (start, &b) in bytes.iter().enumerate() {
        if b != b'{' || start + 38 > bytes.len() {
            continue;
        }
        let Some(slice) = raw.get(start..start + 38) else {
            continue;
        };
        if !slice.ends_with('}') {
            continue;
        }
        let inner = &slice[1..37];
        if is_hyphenated_uuid(inner) {
            return Some(format!("{{{}}}", inner.to_ascii_uppercase()));
        }
    }
    None
}

fn is_hyphenated_uuid(s: &str) -> bool {
    if s.len() != 36 {
        return false;
    }
    for (idx, b) in s.bytes().enumerate() {
        if matches!(idx, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

/// Builds isolated `msiexec.exe` uninstall arguments without shell interpolation.
pub fn build_msi_uninstall_args(
    guid: &str,
    mode: MsiQuietMode,
    norestart: bool,
) -> Option<UninstallCommandSpec> {
    let normalized = extract_guid(guid).or_else(|| {
        let trimmed = guid.trim();
        is_hyphenated_uuid(trimmed).then(|| format!("{{{}}}", trimmed.to_ascii_uppercase()))
    })?;
    let mut args = vec![format!("/X{normalized}")];
    match mode {
        MsiQuietMode::Silent => {
            args.push("/qn".to_string());
            args.push("REBOOT=ReallySuppress".to_string());
        }
        MsiQuietMode::BasicUi => {
            args.push("/qb".to_string());
            args.push("REBOOT=ReallySuppress".to_string());
        }
        MsiQuietMode::Interactive => {}
    }
    if norestart && mode != MsiQuietMode::Interactive {
        args.push("/norestart".to_string());
    }
    Some(UninstallCommandSpec {
        program: "msiexec.exe".to_string(),
        args,
    })
}

/// Checks if a filename stem matches Inno Setup's `uninsNNN` convention.
pub fn is_inno_filename(exe_path: &str) -> bool {
    let stem = Path::new(exe_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if let Some(rest) = stem.strip_prefix("unins") {
        return rest.len() == 3 && rest.bytes().all(|b| b.is_ascii_digit());
    }
    false
}

/// Builds the companion Inno Setup `.dat` uninstall log path (e.g. `unins000.exe` → `unins000.dat`).
pub fn inno_dat_companion_path(exe_path: &Path) -> PathBuf {
    exe_path.with_extension("dat")
}

/// Implements BCUninstaller's NSIS synchronous `_?=` temp-copy strategy.
/// Copying `uninstall.exe` into `%TEMP%` and passing `_?=<OriginalDir>` keeps NSIS in-process
/// so Altair receives its real exit code instead of exiting immediately after spawning `~nsu.tmp`.
pub fn build_nsis_temp_copy_command(
    original_exe: &Path,
    temp_dir: &Path,
    nonce: &str,
    silent: bool,
) -> Option<(PathBuf, UninstallCommandSpec)> {
    let file_name = original_exe.file_name()?.to_str()?;
    let orig_dir = original_exe.parent()?;
    let orig_dir_str = orig_dir
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_string();
    if orig_dir_str.is_empty() {
        return None;
    }
    let clean_nonce: String = nonce
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let temp_exe = temp_dir.join(format!("altair_nsis_{clean_nonce}_{file_name}"));
    let mut args = Vec::new();
    if silent {
        args.push("/S".to_string());
    }
    // NSIS requires `_?=` to be the LAST argument without surrounding quotes around the value.
    args.push(format!("_?={orig_dir_str}"));
    Some((
        temp_exe.clone(),
        UninstallCommandSpec {
            program: temp_exe.to_string_lossy().into_owned(),
            args,
        },
    ))
}

/// Optional metadata context passed into [`fingerprint_uninstaller`].
#[derive(Debug, Clone)]
pub struct FingerprintInput<'a> {
    pub raw_uninstall_string: Option<&'a str>,
    pub quiet_uninstall_string: Option<&'a str>,
    pub install_location: Option<&'a str>,
    pub registry_key_name: Option<&'a str>,
    pub registry_value_names: &'a [String],
    pub bundle_provider_key: Option<&'a str>,
    pub windows_installer: bool,
    pub source: PackageSourceKind,
    /// When `true`, probes the uninstaller executable bytes & companion `.dat` file on disk.
    pub probe_filesystem: bool,
    pub msi_quiet_mode: Option<MsiQuietMode>,
}

impl Default for FingerprintInput<'_> {
    fn default() -> Self {
        Self {
            raw_uninstall_string: None,
            quiet_uninstall_string: None,
            install_location: None,
            registry_key_name: None,
            registry_value_names: &[],
            bundle_provider_key: None,
            windows_installer: false,
            source: PackageSourceKind::Unknown,
            probe_filesystem: false,
            msi_quiet_mode: None,
        }
    }
}

/// Fingerprints an application's uninstaller using registry metadata, command-line heuristics,
/// and (when `probe_filesystem` is true) bounded binary/companion-file checks.
pub fn fingerprint_uninstaller(input: &FingerprintInput<'_>) -> UninstallFingerprint {
    let raw_parsed = input
        .raw_uninstall_string
        .and_then(crate::registry::parse_windows_command_line);
    let quiet_parsed = input
        .quiet_uninstall_string
        .and_then(crate::registry::parse_windows_command_line);

    let exe_path = raw_parsed
        .as_ref()
        .map(|(p, _)| p.clone())
        .or_else(|| quiet_parsed.as_ref().map(|(p, _)| p.clone()));

    let combined_raw = input
        .raw_uninstall_string
        .or(input.quiet_uninstall_string)
        .unwrap_or_default();
    let combined_lower = combined_raw.to_ascii_lowercase();

    let bundle_guid = input
        .bundle_provider_key
        .and_then(extract_guid)
        .or_else(|| input.registry_key_name.and_then(extract_guid))
        .or_else(|| extract_guid(combined_raw));

    // 1. Source-managed providers
    let source_kind = match input.source {
        PackageSourceKind::Scoop => Some(UninstallerKind::Scoop),
        PackageSourceKind::Chocolatey => Some(UninstallerKind::Chocolatey),
        PackageSourceKind::MsStore => Some(UninstallerKind::StoreApp),
        PackageSourceKind::Winget => Some(UninstallerKind::Winget),
        s if s.is_dev_tool() => Some(UninstallerKind::DevTool),
        _ => None,
    };

    // 2. Determine underlying native uninstaller framework
    let detected_native = detect_kind_internal(input, &combined_lower, exe_path.as_deref());

    // Prefer native framework for ARP/Unknown/GitHub; keep provider kind when managed by package manager
    // unless raw command tells us the underlying tech isn't overridden.
    let kind = match source_kind {
        Some(sk)
            if matches!(
                input.source,
                PackageSourceKind::Scoop | PackageSourceKind::MsStore
            ) || input.source.is_dev_tool() =>
        {
            sk
        }
        Some(sk) if detected_native == UninstallerKind::Unknown => sk,
        Some(sk) => {
            // WinGet/Chocolatey packages still benefit from knowing if the underlying EXE is MSI/Inno/etc.
            let _ = sk;
            detected_native
        }
        None => detected_native,
    };

    let msi_mode = input.msi_quiet_mode.unwrap_or(MsiQuietMode::Silent);

    let (silent_command, interactive_command, silent_support, nsis_temp_copy_eligible, warning) =
        if let Some((q_exe, q_args)) = quiet_parsed.clone() {
            let interactive =
                build_interactive_command(kind, raw_parsed.as_ref(), bundle_guid.as_deref());
            (
                Some(UninstallCommandSpec {
                    program: q_exe,
                    args: q_args,
                }),
                interactive,
                SilentSupport::High,
                false,
                None,
            )
        } else {
            synthesize_commands(kind, raw_parsed.as_ref(), bundle_guid.as_deref(), msi_mode)
        };

    UninstallFingerprint {
        kind,
        silent_support,
        exe_path,
        silent_command,
        interactive_command,
        nsis_temp_copy_eligible,
        requires_system_mutex: kind.requires_system_mutex(),
        bundle_provider_key: bundle_guid,
        has_explicit_quiet_string: quiet_parsed.is_some(),
        warning,
    }
}

fn detect_kind_internal(
    input: &FingerprintInput<'_>,
    combined_lower: &str,
    exe_path: Option<&str>,
) -> UninstallerKind {
    // Steam
    if input
        .registry_key_name
        .is_some_and(|k| k.starts_with("Steam App "))
    {
        return UninstallerKind::Steam;
    }

    // MSI / Windows Installer (incl. Package Cache Burn-like entries)
    if input.windows_installer
        || combined_lower.contains("msiexec")
        || (combined_lower.contains("\\package cache\\{") && combined_lower.contains(".exe"))
    {
        if combined_lower.contains("\\package cache\\{") && !combined_lower.contains("msiexec") {
            return UninstallerKind::WixBurn;
        }
        return UninstallerKind::Msiexec;
    }

    // Inno Setup via registry value names ("Inno Setup: ...")
    if input
        .registry_value_names
        .iter()
        .any(|v| v.contains("Inno Setup:"))
    {
        return UninstallerKind::InnoSetup;
    }

    // SdbInst
    if combined_lower.contains("sdbinst") && combined_lower.contains(".sdb") {
        return UninstallerKind::SdbInst;
    }

    // InstallShield
    if combined_lower.contains("installshield installation information\\{")
        || combined_lower.contains("installshield")
    {
        return UninstallerKind::InstallShield;
    }

    // Squirrel / Velopack
    if let Some(exe) = exe_path {
        let base = Path::new(exe)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if base == "update.exe" && combined_lower.contains("--uninstall") {
            return UninstallerKind::Squirrel;
        }
    }

    // PowerShell scripts
    if combined_lower.contains("powershell.exe")
        || combined_lower.contains("pwsh.exe")
        || combined_lower.contains(".ps1")
    {
        return UninstallerKind::PowerShell;
    }

    // Inno filename + optional companion .dat check
    if let Some(exe) = exe_path
        && is_inno_filename(exe)
        && (!input.probe_filesystem || inno_dat_companion_path(Path::new(exe)).is_file())
    {
        return UninstallerKind::InnoSetup;
    }

    // Bounded PE binary signature probe
    if input.probe_filesystem
        && let Some(exe) = exe_path
        && let Some(probed) = probe_executable_framework(Path::new(exe))
    {
        return probed;
    }

    if combined_lower.is_empty() && input.install_location.is_some_and(|l| !l.trim().is_empty()) {
        return UninstallerKind::SimpleDelete;
    }

    UninstallerKind::Unknown
}

fn probe_executable_framework(path: &Path) -> Option<UninstallerKind> {
    if !path.is_file() {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    file.by_ref()
        .take(MAX_PE_PROBE_BYTES as u64)
        .read_to_end(&mut buf)
        .ok()?;
    classify_binary_markers(&buf)
}

/// Detects installer framework markers inside a PE binary byte slice.
pub fn classify_binary_markers(bytes: &[u8]) -> Option<UninstallerKind> {
    if contains_bytes(bytes, b".wixburn") {
        return Some(UninstallerKind::WixBurn);
    }
    if contains_bytes(bytes, b"NullsoftInst") || contains_bytes(bytes, b"Nullsoft.NSIS") {
        return Some(UninstallerKind::Nsis);
    }
    if contains_bytes(bytes, b"Inno Setup") || contains_bytes(bytes, b"JR.Inno.Setup") {
        return Some(UninstallerKind::InnoSetup);
    }
    if contains_bytes(bytes, b"InstallShield") || contains_bytes(bytes, b"ISSetup") {
        return Some(UninstallerKind::InstallShield);
    }
    if contains_bytes(bytes, b"AdvancedInstaller") || contains_bytes(bytes, b"Advanced Installer") {
        return Some(UninstallerKind::AdvancedInstaller);
    }
    None
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn build_interactive_command(
    kind: UninstallerKind,
    raw_parsed: Option<&(String, Vec<String>)>,
    bundle_guid: Option<&str>,
) -> Option<UninstallCommandSpec> {
    if kind == UninstallerKind::Msiexec
        && let Some(guid) = bundle_guid
    {
        return build_msi_uninstall_args(guid, MsiQuietMode::Interactive, false);
    }
    raw_parsed.map(|(p, a)| UninstallCommandSpec {
        program: p.clone(),
        args: a.clone(),
    })
}

fn synthesize_commands(
    kind: UninstallerKind,
    raw_parsed: Option<&(String, Vec<String>)>,
    bundle_guid: Option<&str>,
    msi_mode: MsiQuietMode,
) -> (
    Option<UninstallCommandSpec>,
    Option<UninstallCommandSpec>,
    SilentSupport,
    bool,
    Option<String>,
) {
    let interactive = build_interactive_command(kind, raw_parsed, bundle_guid);

    match kind {
        UninstallerKind::Msiexec => {
            if let Some(guid) = bundle_guid {
                let silent = build_msi_uninstall_args(guid, msi_mode, true);
                return (silent, interactive, SilentSupport::High, false, None);
            }
            if let Some((exe, args)) = raw_parsed {
                let mut q_args = args.clone();
                for arg in &mut q_args {
                    if let Some(rest) = arg.strip_prefix("/I").or_else(|| arg.strip_prefix("/i")) {
                        *arg = format!("/X{rest}");
                    } else if arg.eq_ignore_ascii_case("/I") {
                        *arg = "/X".to_string();
                    }
                }
                if !q_args
                    .iter()
                    .any(|a| a.to_ascii_lowercase().starts_with("/q") || a.eq_ignore_ascii_case("/passive"))
                {
                    q_args.push(match msi_mode {
                        MsiQuietMode::Silent => "/qn".to_string(),
                        MsiQuietMode::BasicUi => "/qb".to_string(),
                        MsiQuietMode::Interactive => "/passive".to_string(),
                    });
                }
                if !q_args.iter().any(|a| a.eq_ignore_ascii_case("/norestart")) {
                    q_args.push("/norestart".to_string());
                }
                return (
                    Some(UninstallCommandSpec {
                        program: exe.clone(),
                        args: q_args,
                    }),
                    interactive,
                    SilentSupport::High,
                    false,
                    None,
                );
            }
            (None, None, SilentSupport::None, false, None)
        }
        UninstallerKind::InnoSetup => {
            let Some((exe, mut args)) = raw_parsed.cloned() else {
                return (None, None, SilentSupport::None, false, None);
            };
            for flag in ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"] {
                if !args.iter().any(|a| a.eq_ignore_ascii_case(flag)) {
                    args.push(flag.to_string());
                }
            }
            (
                Some(UninstallCommandSpec { program: exe, args }),
                interactive,
                SilentSupport::High,
                false,
                None,
            )
        }
        UninstallerKind::Nsis => {
            let Some((exe, mut args)) = raw_parsed.cloned() else {
                return (None, None, SilentSupport::None, false, None);
            };
            let had_no_args = args.is_empty();
            let stem_lower = Path::new(&exe)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            // NSIS `/S` is case-sensitive.
            if !args.iter().any(|a| a == "/S") {
                args.push("/S".to_string());
            }
            (
                Some(UninstallCommandSpec { program: exe, args }),
                interactive,
                SilentSupport::High,
                had_no_args && stem_lower.contains("uninst"),
                None,
            )
        }
        UninstallerKind::WixBurn => {
            let Some((exe, mut args)) = raw_parsed.cloned() else {
                return (None, None, SilentSupport::None, false, None);
            };
            for flag in ["/uninstall", "/quiet", "/norestart"] {
                if !args.iter().any(|a| a.eq_ignore_ascii_case(flag)) {
                    args.push(flag.to_string());
                }
            }
            (
                Some(UninstallCommandSpec { program: exe, args }),
                interactive,
                SilentSupport::High,
                false,
                None,
            )
        }
        UninstallerKind::Squirrel => {
            let Some((exe, mut args)) = raw_parsed.cloned() else {
                return (None, None, SilentSupport::None, false, None);
            };
            if !args.iter().any(|a| a.eq_ignore_ascii_case("--uninstall")) {
                args.push("--uninstall".to_string());
            }
            if !args.iter().any(|a| a == "-s" || a.eq_ignore_ascii_case("--silent")) {
                args.push("-s".to_string());
            }
            (
                Some(UninstallCommandSpec { program: exe, args }),
                interactive,
                SilentSupport::High,
                false,
                None,
            )
        }
        UninstallerKind::InstallShield => {
            let Some((exe, mut args)) = raw_parsed.cloned() else {
                return (None, None, SilentSupport::None, false, None);
            };
            if !args.iter().any(|a| a.eq_ignore_ascii_case("/s")) {
                args.push("/s".to_string());
                args.push(r#"/v"/qn /norestart""#.to_string());
            }
            (
                Some(UninstallCommandSpec { program: exe, args }),
                interactive,
                SilentSupport::Medium,
                false,
                Some("InstallShield uninstallers may require a response file or interactive fallback if silent mode stalls.".to_string()),
            )
        }
        UninstallerKind::AdvancedInstaller => {
            let Some((exe, mut args)) = raw_parsed.cloned() else {
                return (None, None, SilentSupport::None, false, None);
            };
            for flag in ["/exenoui", "/qn", "/norestart"] {
                if !args.iter().any(|a| a.eq_ignore_ascii_case(flag)) {
                    args.push(flag.to_string());
                }
            }
            (
                Some(UninstallCommandSpec { program: exe, args }),
                interactive,
                SilentSupport::Medium,
                false,
                None,
            )
        }
        UninstallerKind::SdbInst => {
            let Some((exe, mut args)) = raw_parsed.cloned() else {
                return (None, None, SilentSupport::None, false, None);
            };
            if !args.iter().any(|a| a.eq_ignore_ascii_case("-q")) {
                args.insert(0, "-q".to_string());
            }
            (
                Some(UninstallCommandSpec { program: exe, args }),
                interactive,
                SilentSupport::High,
                false,
                None,
            )
        }
        UninstallerKind::Steam
        | UninstallerKind::WindowsFeature
        | UninstallerKind::WindowsUpdate
        | UninstallerKind::StoreApp
        | UninstallerKind::Oculus
        | UninstallerKind::Scoop
        | UninstallerKind::Chocolatey
        | UninstallerKind::Winget
        | UninstallerKind::DevTool
        | UninstallerKind::SimpleDelete => (None, interactive, SilentSupport::High, false, None),
        UninstallerKind::PowerShell | UninstallerKind::Unknown => (
            None,
            interactive,
            SilentSupport::Unknown,
            false,
            Some("Unknown or custom uninstaller — run interactively instead of guessing silent flags.".to_string()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_guid_and_builds_msi_modes() {
        let g = extract_guid("MsiExec.exe /I{12345678-1234-abcd-1234-1234567890ef}").unwrap();
        assert_eq!(g, "{12345678-1234-ABCD-1234-1234567890EF}");

        let silent = build_msi_uninstall_args(&g, MsiQuietMode::Silent, true).unwrap();
        assert_eq!(silent.program, "msiexec.exe");
        assert_eq!(
            silent.args,
            vec![
                "/X{12345678-1234-ABCD-1234-1234567890EF}",
                "/qn",
                "REBOOT=ReallySuppress",
                "/norestart"
            ]
        );

        let basic = build_msi_uninstall_args(&g, MsiQuietMode::BasicUi, true).unwrap();
        assert!(basic.args.contains(&"/qb".to_string()));
    }

    #[test]
    fn detects_inno_wix_squirrel_and_preserves_interactive_fallback() {
        let inno = fingerprint_uninstaller(&FingerprintInput {
            raw_uninstall_string: Some(r#""C:\Apps\Demo\unins000.exe""#),
            registry_value_names: &["Inno Setup: App Path".to_string()],
            ..Default::default()
        });
        assert_eq!(inno.kind, UninstallerKind::InnoSetup);
        assert_eq!(inno.silent_support, SilentSupport::High);
        assert!(!inno.requires_system_mutex);
        assert!(
            inno.silent_command
                .as_ref()
                .unwrap()
                .args
                .contains(&"/VERYSILENT".to_string())
        );
        assert!(inno.interactive_command.as_ref().unwrap().args.is_empty());

        let wix = fingerprint_uninstaller(&FingerprintInput {
            raw_uninstall_string: Some(
                r#""C:\ProgramData\Package Cache\{33D1FD90-4274-48A1-9BC1-97E33D9C2D6F}\vcredist_x64.exe" /uninstall"#,
            ),
            ..Default::default()
        });
        assert_eq!(wix.kind, UninstallerKind::WixBurn);
        assert!(wix.requires_system_mutex);

        let squirrel = fingerprint_uninstaller(&FingerprintInput {
            raw_uninstall_string: Some(r#""C:\Users\u\AppData\Local\App\Update.exe" --uninstall"#),
            ..Default::default()
        });
        assert_eq!(squirrel.kind, UninstallerKind::Squirrel);
        assert!(
            squirrel
                .silent_command
                .as_ref()
                .unwrap()
                .args
                .contains(&"-s".to_string())
        );
    }

    #[test]
    fn keeps_raw_interactive_string_when_quiet_string_present() {
        let fp = fingerprint_uninstaller(&FingerprintInput {
            raw_uninstall_string: Some(r#""C:\App\uninstall.exe""#),
            quiet_uninstall_string: Some(r#""C:\App\uninstall.exe" /S"#),
            ..Default::default()
        });
        assert!(fp.has_explicit_quiet_string);
        assert_eq!(fp.silent_command.as_ref().unwrap().args, vec!["/S"]);
        assert!(fp.interactive_command.as_ref().unwrap().args.is_empty());
    }

    #[test]
    fn probes_binary_markers_and_builds_nsis_temp_copy_command() {
        assert_eq!(
            classify_binary_markers(b"MZ...NullsoftInst..."),
            Some(UninstallerKind::Nsis)
        );
        assert_eq!(
            classify_binary_markers(b"MZ....wixburn..."),
            Some(UninstallerKind::WixBurn)
        );
        assert_eq!(
            classify_binary_markers(b"MZ...InstallShield..."),
            Some(UninstallerKind::InstallShield)
        );
        assert_eq!(classify_binary_markers(b"MZ...plain binary..."), None);

        let (temp_exe, cmd) = build_nsis_temp_copy_command(
            Path::new(r"C:\Program Files\Demo\uninstall.exe"),
            Path::new(r"C:\Temp"),
            "abc123",
            true,
        )
        .unwrap();
        assert!(
            temp_exe
                .to_string_lossy()
                .ends_with("altair_nsis_abc123_uninstall.exe")
        );
        assert_eq!(cmd.args, vec!["/S", r"_?=C:\Program Files\Demo"]);
    }

    #[test]
    fn orders_authenticode_candidates_exes_before_msi_store() {
        let ordered = authenticode_candidate_order(
            &[PathBuf::from(r"C:\App\main.exe")],
            Some(Path::new(r"C:\Windows\System32\msiexec.exe")),
            Some("{12345678-1234-1234-1234-1234567890AB}"),
        );
        assert!(matches!(ordered[0], CertLookupCandidate::AppExecutable(_)));
        assert!(matches!(ordered[1], CertLookupCandidate::MsiProductGuid(_)));
        assert_eq!(ordered.len(), 2);
    }
}
