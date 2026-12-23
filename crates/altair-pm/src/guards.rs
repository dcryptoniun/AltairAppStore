use altair_core::{AltairSettings, InstalledApp};
use chrono::{Local, Timelike as _};
use std::collections::HashSet;

/// Reason why background auto-updates are currently paused by a Smart Guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardBlock {
    GamingOrFullscreen,
    MeteredNetwork,
    LowBattery(Option<u8>),
    QuietHours { start: String, end: String },
}

/// Live Windows internet connectivity level reported by `NetworkInformation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectivityState {
    #[default]
    Online,
    Constrained,
    Offline,
}

impl ConnectivityState {
    /// Returns `true` when general internet connectivity is available.
    pub const fn is_online(self) -> bool {
        matches!(self, Self::Online)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Online => "Online",
            Self::Constrained => "Limited / Captive Portal",
            Self::Offline => "Offline",
        }
    }
}

impl GuardBlock {
    /// Human-readable description for UI banners and logs.
    pub fn label(&self) -> String {
        match self {
            Self::GamingOrFullscreen => "Gaming / fullscreen app active".to_string(),
            Self::MeteredNetwork => "Metered or hotspot connection".to_string(),
            Self::LowBattery(Some(pct)) => format!("Battery saver / low battery ({pct}%)"),
            Self::LowBattery(None) => "Battery saver active".to_string(),
            Self::QuietHours { start, end } => format!("Quiet Hours ({start}–{end})"),
        }
    }
}

/// Snapshot of Windows system signals and active Smart Guard blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardStatus {
    pub is_gaming_or_fullscreen: bool,
    pub is_metered_network: bool,
    pub is_low_battery: bool,
    pub battery_percent: Option<u8>,
    pub on_ac_power: bool,
    pub in_quiet_hours: bool,
    pub connectivity: ConnectivityState,
    pub is_online: bool,
    pub active_blocks: Vec<GuardBlock>,
}

impl Default for GuardStatus {
    fn default() -> Self {
        Self {
            is_gaming_or_fullscreen: false,
            is_metered_network: false,
            is_low_battery: false,
            battery_percent: None,
            on_ac_power: true,
            in_quiet_hours: false,
            connectivity: ConnectivityState::Online,
            is_online: true,
            active_blocks: Vec::new(),
        }
    }
}

impl GuardStatus {
    /// Returns `true` if no configured Smart Guard is currently blocking auto-updates.
    pub fn is_clear(&self) -> bool {
        self.active_blocks.is_empty()
    }

    /// Formats a comma-separated summary of active guard block reasons.
    pub fn summary_reasons(&self) -> String {
        self.active_blocks
            .iter()
            .map(GuardBlock::label)
            .collect::<Vec<_>>()
            .join(" • ")
    }
}

/// Evaluates all Smart Guards against live Windows runtime signals and `settings`.
pub fn evaluate_guards(settings: &AltairSettings) -> GuardStatus {
    let now = Local::now();
    let now_minutes = (now.hour() as u16) * 60 + (now.minute() as u16);
    let fullscreen = detect_fullscreen_or_busy();
    let metered = detect_metered_network();
    let connectivity = detect_internet_connectivity();
    let (low_battery, battery_percent, on_ac_power) = detect_power_state();

    evaluate_guards_with_connectivity(
        settings,
        fullscreen,
        metered,
        low_battery,
        battery_percent,
        on_ac_power,
        connectivity,
        now_minutes,
    )
}

/// Deterministic Smart Guard evaluator used both at runtime and in unit tests.
pub fn evaluate_guards_with_signals(
    settings: &AltairSettings,
    is_gaming_or_fullscreen: bool,
    is_metered_network: bool,
    is_low_battery: bool,
    battery_percent: Option<u8>,
    on_ac_power: bool,
    now_minutes: u16,
) -> GuardStatus {
    evaluate_guards_with_connectivity(
        settings,
        is_gaming_or_fullscreen,
        is_metered_network,
        is_low_battery,
        battery_percent,
        on_ac_power,
        ConnectivityState::Online,
        now_minutes,
    )
}

/// Deterministic Smart Guard + internet connectivity evaluator.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_guards_with_connectivity(
    settings: &AltairSettings,
    is_gaming_or_fullscreen: bool,
    is_metered_network: bool,
    is_low_battery: bool,
    battery_percent: Option<u8>,
    on_ac_power: bool,
    connectivity: ConnectivityState,
    now_minutes: u16,
) -> GuardStatus {
    let in_quiet_hours = is_in_quiet_hours(
        &settings.quiet_hours_start,
        &settings.quiet_hours_end,
        now_minutes,
    );

    let mut active_blocks = Vec::new();
    if settings.pause_on_gaming_fullscreen && is_gaming_or_fullscreen {
        active_blocks.push(GuardBlock::GamingOrFullscreen);
    }
    if settings.pause_on_metered_network && is_metered_network {
        active_blocks.push(GuardBlock::MeteredNetwork);
    }
    if settings.pause_on_low_battery && is_low_battery {
        active_blocks.push(GuardBlock::LowBattery(battery_percent));
    }
    if settings.quiet_hours_enabled && in_quiet_hours {
        active_blocks.push(GuardBlock::QuietHours {
            start: settings.quiet_hours_start.clone(),
            end: settings.quiet_hours_end.clone(),
        });
    }

    GuardStatus {
        is_gaming_or_fullscreen,
        is_metered_network,
        is_low_battery,
        battery_percent,
        on_ac_power,
        in_quiet_hours,
        connectivity,
        is_online: connectivity.is_online(),
        active_blocks,
    }
}

/// Queries Windows NLA for current internet connectivity state.
pub fn check_internet_connectivity() -> ConnectivityState {
    detect_internet_connectivity()
}

/// Returns `true` when Windows reports active internet connectivity.
pub fn is_internet_available() -> bool {
    detect_internet_connectivity().is_online()
}

/// Parses `"HH:MM"` into minutes since midnight (`0..1440`).
pub fn parse_hhmm(raw: &str) -> Option<u16> {
    let (h, m) = raw.trim().split_once(':')?;
    let hours: u16 = h.trim().parse().ok()?;
    let mins: u16 = m.trim().parse().ok()?;
    if hours < 24 && mins < 60 {
        Some(hours * 60 + mins)
    } else {
        None
    }
}

/// Checks whether `now_minutes` falls inside `[start_hhmm, end_hhmm)`, supporting overnight wrap-around.
pub fn is_in_quiet_hours(start_hhmm: &str, end_hhmm: &str, now_minutes: u16) -> bool {
    let (Some(start), Some(end)) = (parse_hhmm(start_hhmm), parse_hhmm(end_hhmm)) else {
        return false;
    };
    if start == end {
        return false;
    }
    if start < end {
        now_minutes >= start && now_minutes < end
    } else {
        now_minutes >= start || now_minutes < end
    }
}

/// Enumerates lowercased executable stems (without `.exe`) of currently running processes.
#[cfg(windows)]
pub fn running_process_names() -> HashSet<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let mut names = HashSet::new();
    // SAFETY: Standard Win32 ToolHelp snapshot enumeration with properly initialized `dwSize`.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return names;
        };

        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                let stem = exe.strip_suffix(".exe").unwrap_or(&exe).trim().to_string();
                if stem.len() >= 3 {
                    names.insert(stem);
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }
    names
}

#[cfg(not(windows))]
pub fn running_process_names() -> HashSet<String> {
    HashSet::new()
}

/// Summary of closing an application's running processes before an install, update, or uninstall.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloseProcessOutcome {
    pub attempted: Vec<String>,
    pub force_killed: Vec<String>,
    pub still_running: Vec<String>,
}

/// Returns deduplicated lowercase process stems currently running in `running_procs`
/// that belong to `app`.
pub fn matched_running_processes(
    app: &InstalledApp,
    running_procs: &HashSet<String>,
) -> Vec<String> {
    if running_procs.is_empty() {
        return Vec::new();
    }

    let candidates = app_process_candidates(app);
    let mut matched = Vec::new();
    for proc_name in running_procs {
        let proc_norm = normalize_alnum(proc_name);
        let matches = candidates.iter().any(|cand| {
            proc_name == cand || (cand.len() >= 5 && !proc_norm.is_empty() && proc_norm == *cand)
        });
        if matches && !matched.contains(proc_name) {
            matched.push(proc_name.clone());
        }
    }
    matched.sort();
    matched
}

/// Checks whether `app` appears to have an active running process in `running_procs`.
pub fn is_app_running(app: &InstalledApp, running_procs: &HashSet<String>) -> bool {
    !matched_running_processes(app, running_procs).is_empty()
}

fn normalize_alnum(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Immutable denylist of critical Windows OS, shell, runtime, and Altair processes
/// that must NEVER be terminated by automated process-closing logic.
pub fn is_protected_process_stem(stem: &str) -> bool {
    let low = stem
        .trim()
        .to_ascii_lowercase()
        .strip_suffix(".exe")
        .unwrap_or(&stem.trim().to_ascii_lowercase())
        .to_string();
    matches!(
        low.as_str(),
        "system"
            | "smss"
            | "csrss"
            | "wininit"
            | "services"
            | "lsass"
            | "lsm"
            | "svchost"
            | "winlogon"
            | "explorer"
            | "dwm"
            | "fontdrvhost"
            | "sihost"
            | "taskhostw"
            | "ctfmon"
            | "taskmgr"
            | "conhost"
            | "openconsole"
            | "windowsterminal"
            | "runtimebroker"
            | "searchhost"
            | "searchapp"
            | "startmenuexperiencehost"
            | "shellexperiencehost"
            | "securityhealthservice"
            | "msmpeng"
            | "nissrv"
            | "spoolsv"
            | "audiodg"
            | "cmd"
            | "powershell"
            | "pwsh"
            | "altair"
            | "altair-cli"
            | "altair-elevator"
    )
}

fn is_generic_helper_exe_stem(stem: &str) -> bool {
    let lower = stem.to_ascii_lowercase();
    is_protected_process_stem(&lower)
        || lower.starts_with("unins")
        || matches!(
            lower.as_str(),
            "uninstall"
                | "uninst"
                | "update"
                | "updater"
                | "setup"
                | "installer"
                | "crashreporter"
                | "crashpad_handler"
                | "elevate"
                | "squirrel"
                | "vc_redist"
                | "createdump"
                | "helper"
                | "maintenancetool"
                | "nw_elf"
                | "notification_helper"
                | "java"
                | "javaw"
                | "python"
                | "pythonw"
                | "node"
                | "ruby"
                | "perl"
        )
}

fn push_raw_candidate(out: &mut Vec<String>, raw: &str) {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.len() >= 3 && !is_protected_process_stem(&lower) && !out.contains(&lower) {
        out.push(lower);
    }
}

fn push_norm_candidate(out: &mut Vec<String>, raw: &str) {
    let clean = normalize_alnum(raw);
    if clean.len() >= 3 && !is_protected_process_stem(&clean) && !out.contains(&clean) {
        out.push(clean);
    }
}

fn app_process_candidates(app: &InstalledApp) -> Vec<String> {
    let mut out = Vec::new();

    // Only match the full normalized app name (never split individual words like "Explorer"
    // out of "Storage Explorer", which previously risked killing `explorer.exe`).
    push_norm_candidate(&mut out, &app.name);

    if let Some(wg) = &app.winget_id {
        if let Some((_, suffix)) = wg.split_once('.') {
            push_raw_candidate(&mut out, suffix);
            push_norm_candidate(&mut out, suffix);
        }
        // Known executable aliases that differ from display/package names
        match wg.to_ascii_lowercase().as_str() {
            "microsoft.visualstudiocode" => push_raw_candidate(&mut out, "code"),
            "microsoft.visualstudiocode.insiders" => {
                push_raw_candidate(&mut out, "code - insiders");
                push_norm_candidate(&mut out, "codeinsiders");
            }
            "google.chrome" => push_raw_candidate(&mut out, "chrome"),
            "microsoft.edge" => push_raw_candidate(&mut out, "msedge"),
            "brave.brave" => push_raw_candidate(&mut out, "brave"),
            "mozilla.firefox" => push_raw_candidate(&mut out, "firefox"),
            "7zip.7zip" => {
                push_raw_candidate(&mut out, "7zfm");
                push_raw_candidate(&mut out, "7zg");
            }
            "obsproject.obsstudio" => push_raw_candidate(&mut out, "obs64"),
            "discord.discord" => push_raw_candidate(&mut out, "discord"),
            "telegram.telegramdesktop" => push_raw_candidate(&mut out, "telegram"),
            "spotify.spotify" => push_raw_candidate(&mut out, "spotify"),
            "slacktechnologies.slack" => push_raw_candidate(&mut out, "slack"),
            "zoom.zoom" => push_raw_candidate(&mut out, "zoom"),
            "microsoft.teams" => {
                push_raw_candidate(&mut out, "ms-teams");
                push_raw_candidate(&mut out, "teams");
            }
            "obsidian.obsidian" => push_raw_candidate(&mut out, "obsidian"),
            "anysphere.cursor" => push_raw_candidate(&mut out, "cursor"),
            "videolan.vlc" => push_raw_candidate(&mut out, "vlc"),
            "valvesoftware.steam" => push_raw_candidate(&mut out, "steam"),
            "notion.notion" => push_raw_candidate(&mut out, "notion"),
            "figma.figma" => push_raw_candidate(&mut out, "figma"),
            "postman.postman" => push_raw_candidate(&mut out, "postman"),
            "agilebits.1password" => push_raw_candidate(&mut out, "1password"),
            "dropbox.dropbox" => push_raw_candidate(&mut out, "dropbox"),
            "github.githubdesktop" => push_raw_candidate(&mut out, "githubdesktop"),
            "notepad++.notepad++" => push_raw_candidate(&mut out, "notepad++"),
            _ => {}
        }
    }

    if let Some(slug) = &app.catalog_slug {
        push_raw_candidate(&mut out, slug);
        push_norm_candidate(&mut out, slug);
        match slug.to_ascii_lowercase().as_str() {
            "vscode" => push_raw_candidate(&mut out, "code"),
            "edge" => push_raw_candidate(&mut out, "msedge"),
            "notepadplusplus" => push_raw_candidate(&mut out, "notepad++"),
            _ => {}
        }
    }

    if let Some(loc) = &app.install_location {
        let loc_path = std::path::Path::new(loc);
        if let Some(folder) = loc_path.file_name().and_then(|n| n.to_str()) {
            push_norm_candidate(&mut out, folder);
        }
        if let Ok(entries) = std::fs::read_dir(loc_path) {
            for entry in entries.take(32).flatten() {
                let path = entry.path();
                let is_exe = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
                if !is_exe {
                    continue;
                }
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                    && !is_generic_helper_exe_stem(stem)
                {
                    push_raw_candidate(&mut out, stem);
                    push_norm_candidate(&mut out, stem);
                }
            }
        }
    }

    out
}

#[cfg(windows)]
fn system_taskkill_exe() -> std::path::PathBuf {
    if let Ok(root) = std::env::var("SystemRoot") {
        let p = std::path::PathBuf::from(root)
            .join("System32")
            .join("taskkill.exe");
        if p.is_file() {
            return p;
        }
    }
    std::path::PathBuf::from(r"C:\Windows\System32\taskkill.exe")
}

/// Validates and normalizes process image stems safe to pass to `taskkill /IM`.
/// Rejects wildcards (`*`, `?`), separators, control chars, and protected system/Altair processes.
pub fn validate_killable_process_stem(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '\\' | '/' | '"' | '*' | '?' | '&' | '|' | ';' | '<' | '>' | '%' | '^'
                )
        })
    {
        return None;
    }
    let stem = trimmed
        .strip_suffix(".exe")
        .or_else(|| trimmed.strip_suffix(".EXE"))
        .unwrap_or(trimmed)
        .to_ascii_lowercase();
    if stem.is_empty() || is_protected_process_stem(&stem) {
        return None;
    }
    Some(stem)
}

/// Attempts a graceful close (`taskkill /IM <exe> /T`) for each validated, non-protected process stem,
/// waits briefly for clean exit, then force-kills (`taskkill /IM <exe> /F /T`)
/// any stems that remain active and waits for file handles to release.
#[cfg(windows)]
pub fn close_processes_gracefully_then_force(process_stems: &[String]) -> CloseProcessOutcome {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut targets: Vec<String> = Vec::new();
    for raw in process_stems {
        if let Some(stem) = validate_killable_process_stem(raw)
            && !targets.contains(&stem)
        {
            targets.push(stem);
        }
    }

    if targets.is_empty() {
        return CloseProcessOutcome::default();
    }
    let taskkill = system_taskkill_exe();

    for stem in &targets {
        let exe = format!("{stem}.exe");
        let _ = std::process::Command::new(&taskkill)
            .args(["/IM", &exe, "/T"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    let mut remaining = targets.clone();
    for _ in 0..6 {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let running = running_process_names();
        remaining.retain(|stem| running.contains(stem.as_str()));
        if remaining.is_empty() {
            // Brief extra pause so Windows releases file/mutex locks on the closed app.
            std::thread::sleep(std::time::Duration::from_millis(200));
            return CloseProcessOutcome {
                attempted: targets,
                force_killed: Vec::new(),
                still_running: Vec::new(),
            };
        }
    }

    let mut force_killed = Vec::new();
    for stem in &remaining {
        let exe = format!("{stem}.exe");
        let _ = std::process::Command::new(&taskkill)
            .args(["/IM", &exe, "/F", "/T"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        force_killed.push(stem.clone());
    }

    std::thread::sleep(std::time::Duration::from_millis(350));
    let running_after = running_process_names();
    let still_running = remaining
        .into_iter()
        .filter(|stem| running_after.contains(stem.as_str()))
        .collect();

    CloseProcessOutcome {
        attempted: targets,
        force_killed,
        still_running,
    }
}

#[cfg(not(windows))]
pub fn close_processes_gracefully_then_force(process_stems: &[String]) -> CloseProcessOutcome {
    CloseProcessOutcome {
        attempted: process_stems.to_vec(),
        force_killed: Vec::new(),
        still_running: Vec::new(),
    }
}

#[cfg(windows)]
fn detect_power_state() -> (bool, Option<u8>, bool) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a stack-allocated Win32 struct with valid mutable pointer.
    let ok = unsafe { GetSystemPowerStatus(&mut status).is_ok() };
    if !ok {
        return (false, None, true);
    }

    // ACLineStatus: 0 = Offline (battery), 1 = Online (AC), 255 = Unknown
    let on_ac = status.ACLineStatus != 0;
    let pct = if status.BatteryLifePercent <= 100 {
        Some(status.BatteryLifePercent)
    } else {
        None
    };
    let battery_saver_on = status.SystemStatusFlag == 1;
    let low_pct = pct.is_some_and(|p| p < 30);
    let is_low_battery = !on_ac && (battery_saver_on || low_pct);

    (is_low_battery, pct, on_ac)
}

#[cfg(not(windows))]
fn detect_power_state() -> (bool, Option<u8>, bool) {
    (false, None, true)
}

#[cfg(windows)]
fn detect_fullscreen_or_busy() -> bool {
    use windows::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
        SHQueryUserNotificationState,
    };

    // SAFETY: Thread-safe Shell query taking no pointers.
    unsafe {
        matches!(
            SHQueryUserNotificationState(),
            Ok(state)
                if state == QUNS_BUSY
                    || state == QUNS_RUNNING_D3D_FULL_SCREEN
                    || state == QUNS_PRESENTATION_MODE
        )
    }
}

#[cfg(not(windows))]
fn detect_fullscreen_or_busy() -> bool {
    false
}

#[cfg(windows)]
fn detect_metered_network() -> bool {
    use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};

    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        return false;
    };
    let Ok(cost) = profile.GetConnectionCost() else {
        return false;
    };
    let metered_type = matches!(
        cost.NetworkCostType(),
        Ok(NetworkCostType::Fixed | NetworkCostType::Variable)
    );
    let approaching = cost.ApproachingDataLimit().unwrap_or(false);
    let over_limit = cost.OverDataLimit().unwrap_or(false);
    metered_type || approaching || over_limit
}

#[cfg(windows)]
pub(crate) fn detect_internet_connectivity() -> ConnectivityState {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};

    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        return ConnectivityState::Offline;
    };
    match profile.GetNetworkConnectivityLevel() {
        Ok(NetworkConnectivityLevel::InternetAccess) => ConnectivityState::Online,
        Ok(NetworkConnectivityLevel::ConstrainedInternetAccess) => ConnectivityState::Constrained,
        _ => ConnectivityState::Offline,
    }
}

#[cfg(not(windows))]
pub(crate) fn detect_internet_connectivity() -> ConnectivityState {
    ConnectivityState::Online
}

#[cfg(not(windows))]
fn detect_metered_network() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use altair_core::PackageSourceKind;

    #[test]
    fn quiet_hours_wrap_and_same_day() {
        // Overnight: 23:00 -> 08:00
        assert!(is_in_quiet_hours("23:00", "08:00", 23 * 60 + 30));
        assert!(is_in_quiet_hours("23:00", "08:00", 2 * 60 + 15));
        assert!(!is_in_quiet_hours("23:00", "08:00", 8 * 60));
        assert!(!is_in_quiet_hours("23:00", "08:00", 14 * 60));

        // Same-day: 09:00 -> 17:00
        assert!(is_in_quiet_hours("09:00", "17:00", 12 * 60));
        assert!(!is_in_quiet_hours("09:00", "17:00", 18 * 60));

        // Invalid or equal bounds
        assert!(!is_in_quiet_hours("25:00", "08:00", 0));
        assert!(!is_in_quiet_hours("08:00", "08:00", 8 * 60));
    }

    #[test]
    fn guard_evaluator_reports_configured_blocks_only() {
        let settings = AltairSettings {
            pause_on_gaming_fullscreen: true,
            pause_on_metered_network: false,
            pause_on_low_battery: true,
            quiet_hours_enabled: true,
            quiet_hours_start: "23:00".into(),
            quiet_hours_end: "08:00".into(),
            ..Default::default()
        };

        let status = evaluate_guards_with_signals(
            &settings,
            true,     // fullscreen active
            true,     // metered active, but toggle is false
            true,     // low battery active
            Some(18), // 18%
            false,
            23 * 60 + 45, // in quiet hours
        );

        assert!(!status.is_clear());
        assert_eq!(
            status.active_blocks,
            vec![
                GuardBlock::GamingOrFullscreen,
                GuardBlock::LowBattery(Some(18)),
                GuardBlock::QuietHours {
                    start: "23:00".into(),
                    end: "08:00".into(),
                }
            ]
        );
    }

    #[test]
    fn running_app_detection_matches_exe_aliases() {
        let mut procs = HashSet::new();
        procs.insert("code".to_string());
        procs.insert("vlc".to_string());

        let make_app = |id: &str, name: &str, slug: &str, self_updating: bool| InstalledApp {
            id: id.into(),
            name: name.into(),
            publisher: String::new(),
            installed_version: "1.0.0".into(),
            available_version: Some("1.1.0".into()),
            source: PackageSourceKind::Winget,
            update_source: None,
            winget_id: Some(id.into()),
            catalog_slug: Some(slug.into()),
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: None,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: self_updating,
            estimated_size_kb: None,
            install_date: None,
        };

        let vscode = make_app(
            "Microsoft.VisualStudioCode",
            "Visual Studio Code",
            "vscode",
            true,
        );
        let firefox = make_app("Mozilla.Firefox", "Firefox", "firefox", false);

        assert!(is_app_running(&vscode, &procs));
        assert!(!is_app_running(&firefox, &procs));
    }

    #[test]
    fn running_app_detection_scans_install_dir_exes_and_skips_helpers() {
        let dir = std::env::temp_dir().join("altair_pm_guard_exe_scan_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test dir");
        std::fs::write(dir.join("MyCustomTool-GUI.exe"), b"").expect("create app exe");
        std::fs::write(dir.join("unins000.exe"), b"").expect("create helper exe");

        let app = InstalledApp {
            id: "Custom.Tool".into(),
            name: "Custom Workspace Utility".into(),
            publisher: "Custom".into(),
            installed_version: "1.0.0".into(),
            available_version: None,
            source: PackageSourceKind::Unknown,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: Some(dir.to_string_lossy().into_owned()),
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: None,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };

        let mut procs = HashSet::new();
        procs.insert("unins000".to_string());
        assert!(!is_app_running(&app, &procs));

        procs.insert("mycustomtool-gui".to_string());
        assert!(is_app_running(&app, &procs));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn connectivity_state_sets_is_online_flag() {
        let settings = AltairSettings::default();
        let offline = evaluate_guards_with_connectivity(
            &settings,
            false,
            false,
            false,
            None,
            true,
            ConnectivityState::Offline,
            12 * 60,
        );
        assert!(!offline.is_online);
        assert_eq!(offline.connectivity, ConnectivityState::Offline);

        let constrained = evaluate_guards_with_connectivity(
            &settings,
            false,
            false,
            false,
            None,
            true,
            ConnectivityState::Constrained,
            12 * 60,
        );
        assert!(!constrained.is_online);
        assert_eq!(constrained.connectivity, ConnectivityState::Constrained);
    }
}
