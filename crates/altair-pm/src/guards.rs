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

/// Checks whether `app` appears to have an active running process in `running_procs`.
pub fn is_app_running(app: &InstalledApp, running_procs: &HashSet<String>) -> bool {
    if running_procs.is_empty() {
        return false;
    }

    let candidates = app_process_candidates(app);
    candidates.iter().any(|cand| {
        running_procs.contains(cand.as_str())
            || (cand.len() >= 5 && running_procs.iter().any(|proc_name| proc_name == cand))
    })
}

fn app_process_candidates(app: &InstalledApp) -> Vec<String> {
    let mut out = Vec::new();
    let mut push_norm = |raw: &str| {
        let clean: String = raw
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect();
        if clean.len() >= 3 && !out.contains(&clean) {
            out.push(clean);
        }
    };

    push_norm(&app.name);
    for token in app.name.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.len() >= 4
            && !matches!(
                token.to_ascii_lowercase().as_str(),
                "microsoft" | "windows" | "desktop" | "studio" | "player" | "editor" | "browser"
            )
        {
            push_norm(token);
        }
    }

    if let Some(wg) = &app.winget_id {
        if let Some((_, suffix)) = wg.split_once('.') {
            push_norm(suffix);
        }
        // Known executable aliases that differ from display/package names
        match wg.to_ascii_lowercase().as_str() {
            "microsoft.visualstudiocode" => push_norm("code"),
            "google.chrome" => push_norm("chrome"),
            "mozilla.firefox" => push_norm("firefox"),
            "7zip.7zip" => {
                push_norm("7zfm");
                push_norm("7zg");
            }
            "obsproject.obsstudio" => push_norm("obs64"),
            "microsoft.windowsterminal" => push_norm("windowsterminal"),
            _ => {}
        }
    }

    if let Some(loc) = &app.install_location
        && let Some(folder) = std::path::Path::new(loc)
            .file_name()
            .and_then(|n| n.to_str())
    {
        push_norm(folder);
    }

    out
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
