use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};

/// Typed System Restore Point creation request executed inside `altair-elevator.exe`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorePointRequest {
    pub description: String,
}

/// Outcome of attempting to create a Windows System Restore Point prior to uninstall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorePointOutcome {
    pub created: bool,
    pub skipped_throttled: bool,
    pub disabled_by_os: bool,
    pub sequence_number: Option<i64>,
    pub message: String,
}

/// A single Windows System Restore Point entry exposed by the Recovery & Restore Point Manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorePointEntry {
    pub sequence_number: u32,
    pub description: String,
    pub restore_point_type: u32,
    pub event_type: u32,
    pub creation_time: String,
}

impl RestorePointEntry {
    /// Human-readable label for Windows' `RestorePointType` integer values.
    pub const fn type_label(&self) -> &'static str {
        match self.restore_point_type {
            0 => "Application Install",
            1 => "Application Uninstall",
            10 => "Device Driver Install",
            12 => "Modify Settings",
            13 => "Cancelled Operation",
            _ => "System Checkpoint",
        }
    }

    /// Returns `true` when this restore point was created by Altair App Store.
    pub fn is_altair(&self) -> bool {
        self.description
            .trim_start()
            .to_ascii_lowercase()
            .starts_with("altair")
    }
}

/// Snapshot of Windows System Restore enablement, throttling policy, and existing restore points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SystemRestoreStatus {
    pub enabled: bool,
    pub requires_admin: bool,
    pub frequency_minutes: Option<u32>,
    pub points: Vec<RestorePointEntry>,
    pub error: Option<String>,
}

/// Typed restore-point management operation executed inside `altair-elevator.exe` (zero shell strings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum RestorePointBatchOp {
    List,
    Create { description: String },
    Delete { sequence_number: u32 },
}

/// Sanitizes a System Restore Point description (Windows caps `szDescription` at 255 UTF-16 chars).
pub fn sanitize_restore_point_description(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    let fallback = if cleaned.is_empty() {
        "Altair App Store — Manual Restore Point".to_string()
    } else {
        cleaned
    };
    fallback.chars().take(240).collect()
}

/// Formats a WMI datetime string (`YYYYMMDDHHMMSS.ffffff+000`) into `YYYY-MM-DD HH:MM:SS`.
/// Passes already-readable strings through unchanged.
pub fn format_wmi_datetime(raw: &str) -> String {
    let s = raw.trim();
    if s.len() >= 14 && s.as_bytes()[..14].iter().all(|b| b.is_ascii_digit()) {
        return format!(
            "{}-{}-{} {}:{}:{}",
            &s[0..4],
            &s[4..6],
            &s[6..8],
            &s[8..10],
            &s[10..12],
            &s[12..14]
        );
    }
    s.to_string()
}

/// Parses PowerShell `Get-ComputerRestorePoint | ConvertTo-Json -Compress` output into sorted entries.
/// Handles empty strings, single JSON objects (PowerShell omits array brackets for 1 item), and arrays.
pub fn parse_restore_points_json(raw: &str) -> Vec<RestorePointEntry> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return Vec::new();
    };
    let items: Vec<&serde_json::Value> = match &val {
        serde_json::Value::Array(arr) => arr.iter().collect(),
        obj @ serde_json::Value::Object(_) => vec![obj],
        _ => return Vec::new(),
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(seq) = item
            .get("SequenceNumber")
            .and_then(|v| v.as_u64())
            .and_then(|n| u32::try_from(n).ok())
        else {
            continue;
        };
        let description = item
            .get("Description")
            .and_then(|v| v.as_str())
            .unwrap_or("System Restore Point")
            .trim()
            .to_string();
        let restore_point_type = item
            .get("RestorePointType")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;
        let event_type = item.get("EventType").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let creation_raw = item
            .get("CreationTime")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        out.push(RestorePointEntry {
            sequence_number: seq,
            description,
            restore_point_type,
            event_type,
            creation_time: format_wmi_datetime(creation_raw),
        });
    }
    out.sort_by_key(|p| std::cmp::Reverse(p.sequence_number));
    out
}

/// Attempts to create a Windows System Restore Point natively via `srclient.dll` (`SRSetRestorePointW`),
/// with zero shell strings. Must be run elevated (typically inside `altair-elevator.exe`).
/// Gracefully handles Windows' 24-hour throttling policy and disabled System Restore.
#[cfg(windows)]
pub fn create_restore_point(request: &RestorePointRequest) -> RestorePointOutcome {
    use windows::Win32::Foundation::{ERROR_SERVICE_DISABLED, FreeLibrary};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::core::{PCSTR, w};

    const BEGIN_SYSTEM_CHANGE: u32 = 100;
    const APPLICATION_UNINSTALL: u32 = 1;
    const MAX_DESC_W: usize = 256;
    const ERROR_SUCCESS: u32 = 0;
    const ERROR_ALREADY_EXISTS: u32 = 183;

    #[repr(C, packed(1))]
    struct RestorePointInfoW {
        dw_event_type: u32,
        dw_restore_pt_type: u32,
        ll_sequence_number: i64,
        sz_description: [u16; MAX_DESC_W],
    }

    #[repr(C, packed(1))]
    struct StateMgrStatus {
        n_status: u32,
        ll_sequence_number: i64,
    }

    type SrSetRestorePointWFn =
        unsafe extern "system" fn(*const RestorePointInfoW, *mut StateMgrStatus) -> i32;

    let desc = sanitize_restore_point_description(&request.description);
    let mut desc_buf = [0u16; MAX_DESC_W];
    for (i, unit) in desc.encode_utf16().take(MAX_DESC_W - 1).enumerate() {
        desc_buf[i] = unit;
    }

    let info = RestorePointInfoW {
        dw_event_type: BEGIN_SYSTEM_CHANGE,
        dw_restore_pt_type: APPLICATION_UNINSTALL,
        ll_sequence_number: 0,
        sz_description: desc_buf,
    };
    let mut status = StateMgrStatus {
        n_status: 0,
        ll_sequence_number: 0,
    };

    // SAFETY: Dynamically loads standard Windows system DLL `srclient.dll` and invokes
    // documented `SRSetRestorePointW` ABI struct layout (`#pragma pack(1)`).
    unsafe {
        let Ok(module) = LoadLibraryW(w!("srclient.dll")) else {
            return RestorePointOutcome {
                created: false,
                skipped_throttled: false,
                disabled_by_os: true,
                sequence_number: None,
                message: "System Restore (srclient.dll) is unavailable on this Windows edition."
                    .to_string(),
            };
        };
        let Some(proc_addr) = GetProcAddress(module, PCSTR(c"SRSetRestorePointW".as_ptr().cast()))
        else {
            let _ = FreeLibrary(module);
            return RestorePointOutcome {
                created: false,
                skipped_throttled: false,
                disabled_by_os: true,
                sequence_number: None,
                message: "SRSetRestorePointW entry point was not found.".to_string(),
            };
        };
        let func: SrSetRestorePointWFn = std::mem::transmute(proc_addr);
        let ok = func(&info, &mut status) != 0;
        let _ = FreeLibrary(module);

        let st = status.n_status;
        let seq = status.ll_sequence_number;
        if ok && st == ERROR_SUCCESS {
            RestorePointOutcome {
                created: true,
                skipped_throttled: false,
                disabled_by_os: false,
                sequence_number: Some(seq),
                message: format!("Created Windows System Restore Point #{seq}."),
            }
        } else if st == ERROR_SERVICE_DISABLED.0 || st == 1058 {
            RestorePointOutcome {
                created: false,
                skipped_throttled: false,
                disabled_by_os: true,
                sequence_number: None,
                message: "Windows System Restore is disabled on this system — enable it in System Protection first.".to_string(),
            }
        } else if st == ERROR_ALREADY_EXISTS {
            RestorePointOutcome {
                created: false,
                skipped_throttled: true,
                disabled_by_os: false,
                sequence_number: None,
                message: "Skipped restore point due to Windows 24-hour frequency policy."
                    .to_string(),
            }
        } else {
            RestorePointOutcome {
                created: false,
                skipped_throttled: false,
                disabled_by_os: false,
                sequence_number: None,
                message: format!("Windows System Restore returned status {st}."),
            }
        }
    }
}

#[cfg(not(windows))]
pub fn create_restore_point(request: &RestorePointRequest) -> RestorePointOutcome {
    let desc = sanitize_restore_point_description(&request.description);
    RestorePointOutcome {
        created: false,
        skipped_throttled: false,
        disabled_by_os: true,
        sequence_number: None,
        message: format!("System Restore is Windows-only (skipped: {desc})."),
    }
}

/// Deletes a Windows System Restore Point directly via `srclient.dll`'s `SRRemoveRestorePoint`
/// (typed `u32` sequence number, zero shell strings). Requires Administrator elevation.
#[cfg(windows)]
pub fn delete_restore_point(sequence_number: u32) -> Result<()> {
    use windows::Win32::Foundation::FreeLibrary;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::core::{PCSTR, w};

    type SrRemoveRestorePointFn = unsafe extern "system" fn(u32) -> u32;

    if sequence_number == 0 {
        return Err(anyhow!("Invalid restore point sequence number 0."));
    }

    // SAFETY: Standard Windows `srclient.dll` exported C function taking a single `DWORD`.
    unsafe {
        let module = LoadLibraryW(w!("srclient.dll"))
            .map_err(|e| anyhow!("Failed to load srclient.dll: {e}"))?;
        let proc_addr = GetProcAddress(module, PCSTR(c"SRRemoveRestorePoint".as_ptr().cast()));
        let Some(addr) = proc_addr else {
            let _ = FreeLibrary(module);
            return Err(anyhow!("SRRemoveRestorePoint entry point was not found."));
        };
        let func: SrRemoveRestorePointFn = std::mem::transmute(addr);
        let rc = func(sequence_number);
        let _ = FreeLibrary(module);
        if rc == 0 {
            Ok(())
        } else {
            Err(anyhow!(
                "SRRemoveRestorePoint(#{sequence_number}) failed with Win32 code {rc}."
            ))
        }
    }
}

#[cfg(not(windows))]
pub fn delete_restore_point(_sequence_number: u32) -> Result<()> {
    Err(anyhow!("Deleting restore points is Windows-only."))
}

/// Reads Windows System Restore policy flags from Registry and enumerates existing restore points
/// via a constant, zero-interpolation Windows PowerShell 5.1 command (`Get-ComputerRestorePoint`).
#[cfg(windows)]
pub fn list_restore_points() -> SystemRestoreStatus {
    use std::os::windows::process::CommandExt as _;
    use std::process::{Command, Stdio};
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

    let mut enabled = true;
    let mut frequency_minutes = None;
    if let Ok(sr_key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore",
        KEY_READ,
    ) {
        let disable_sr: u32 = sr_key.get_value("DisableSR").unwrap_or(0);
        enabled = disable_sr == 0;
        frequency_minutes = sr_key
            .get_value::<u32, _>("SystemRestorePointCreationFrequency")
            .ok();
    }

    if !crate::is_running_elevated() {
        return SystemRestoreStatus {
            enabled,
            requires_admin: true,
            frequency_minutes,
            points: Vec::new(),
            error: Some(
                "Administrator privileges are required to list Windows System Restore Points."
                    .to_string(),
            ),
        };
    }

    // Constant read-only command with zero user interpolation.
    const SCRIPT: &str = "Get-ComputerRestorePoint | Select-Object SequenceNumber,Description,RestorePointType,EventType,@{n='CreationTime';e={$_.CreationTime}} | ConvertTo-Json -Compress";
    let ps_exe = crate::powershell::resolve_powershell_exe(false);
    let output = Command::new(&ps_exe)
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(crate::process::CREATE_NO_WINDOW)
        .output();

    match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            SystemRestoreStatus {
                enabled,
                requires_admin: false,
                frequency_minutes,
                points: parse_restore_points_json(&stdout),
                error: None,
            }
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            SystemRestoreStatus {
                enabled,
                requires_admin: false,
                frequency_minutes,
                points: Vec::new(),
                error: Some(if err.is_empty() {
                    format!("Get-ComputerRestorePoint exited with {}.", out.status)
                } else {
                    err
                }),
            }
        }
        Err(err) => SystemRestoreStatus {
            enabled,
            requires_admin: false,
            frequency_minutes,
            points: Vec::new(),
            error: Some(format!("Failed to invoke {ps_exe}: {err}")),
        },
    }
}

#[cfg(not(windows))]
pub fn list_restore_points() -> SystemRestoreStatus {
    SystemRestoreStatus {
        enabled: false,
        requires_admin: false,
        frequency_minutes: None,
        points: Vec::new(),
        error: Some("Windows System Restore is only available on Windows.".to_string()),
    }
}

/// Lightweight pre-flight result surfaced before creating restore points or applying Debloater tweaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePointPreflight {
    pub enabled: bool,
    pub frequency_minutes: Option<u32>,
    pub recently_created: bool,
    pub warning: Option<String>,
}

/// Evaluates whether System Protection is enabled and whether a restore point is likely inside
/// Windows' configured creation-frequency throttle window (default `1440` min / 24h).
pub fn evaluate_restore_point_preflight(
    enabled: bool,
    frequency_minutes: Option<u32>,
    latest_creation_time: Option<&str>,
    now: chrono::DateTime<chrono::Utc>,
) -> RestorePointPreflight {
    let limit_mins = frequency_minutes.unwrap_or(1440);
    if !enabled {
        return RestorePointPreflight {
            enabled: false,
            frequency_minutes,
            recently_created: false,
            warning: Some(
                "System Protection is disabled on Windows — restore points cannot be created until enabled in System Protection."
                    .to_string(),
            ),
        };
    }

    let mut recently_created = false;
    if limit_mins > 0
        && let Some(raw) = latest_creation_time
        && let Ok(parsed) = parse_wmi_or_rfc3339_utc(raw)
    {
        let age = now.signed_duration_since(parsed);
        if age >= chrono::Duration::zero() && age < chrono::Duration::minutes(i64::from(limit_mins))
        {
            recently_created = true;
        }
    }

    let warning = recently_created.then(|| {
        format!(
            "A restore point was created recently — Windows throttles automatic creation to once every {limit_mins} min."
        )
    });

    RestorePointPreflight {
        enabled: true,
        frequency_minutes,
        recently_created,
        warning,
    }
}

fn parse_wmi_or_rfc3339_utc(raw: &str) -> Result<chrono::DateTime<chrono::Utc>> {
    let s = raw.trim();
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
        return Ok(dt.with_timezone(&chrono::Utc));
    }
    // WMI DMTF format: `YYYYMMDDHHMMSS.ffffff+OOO` or `-OOO`
    if s.len() >= 14 && s[..14].bytes().all(|b| b.is_ascii_digit()) {
        let naive = chrono::NaiveDateTime::parse_from_str(&s[..14], "%Y%m%d%H%M%S")
            .map_err(|e| anyhow!("invalid WMI timestamp: {e}"))?;
        let offset_mins: i64 = if let Some(sign_pos) = s.rfind(['+', '-']) {
            if sign_pos >= 14 {
                let sign = if &s[sign_pos..=sign_pos] == "-" {
                    -1
                } else {
                    1
                };
                s[sign_pos + 1..].parse::<i64>().unwrap_or(0) * sign
            } else {
                0
            }
        } else {
            0
        };
        let utc_naive = naive - chrono::Duration::minutes(offset_mins);
        return Ok(chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(
            utc_naive,
            chrono::Utc,
        ));
    }
    Err(anyhow!("unrecognized restore point timestamp format"))
}

/// Non-elevated pre-flight check reading `DisableSR` and `SystemRestorePointCreationFrequency`.
pub fn check_restore_point_preflight(
    last_status: Option<&SystemRestoreStatus>,
) -> RestorePointPreflight {
    let now = chrono::Utc::now();
    if let Some(status) = last_status {
        let latest = status.points.first().map(|p| p.creation_time.as_str());
        return evaluate_restore_point_preflight(
            status.enabled,
            status.frequency_minutes,
            latest,
            now,
        );
    }

    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
        let mut enabled = true;
        let mut frequency_minutes = None;
        if let Ok(sr_key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore",
            KEY_READ,
        ) {
            let disable_sr: u32 = sr_key.get_value("DisableSR").unwrap_or(0);
            enabled = disable_sr == 0;
            frequency_minutes = sr_key
                .get_value::<u32, _>("SystemRestorePointCreationFrequency")
                .ok();
        }
        evaluate_restore_point_preflight(enabled, frequency_minutes, None, now)
    }

    #[cfg(not(windows))]
    {
        evaluate_restore_point_preflight(false, None, None, now)
    }
}

/// Launches Microsoft's official System Restore wizard (`rstrui.exe`) so the user can
/// safely review and roll back Windows without risking offline hive corruption.
#[cfg(windows)]
pub fn launch_system_restore_wizard() -> Result<()> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    // SAFETY: Invokes official Windows system binary `rstrui.exe` with no user parameters.
    let rc = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            w!("rstrui.exe"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (rc.0 as isize) > 32 {
        Ok(())
    } else {
        Err(anyhow!(
            "Could not launch rstrui.exe (cancelled or blocked)."
        ))
    }
}

#[cfg(not(windows))]
pub fn launch_system_restore_wizard() -> Result<()> {
    Err(anyhow!(
        "System Restore wizard (rstrui.exe) is Windows-only."
    ))
}

/// Opens Windows System Protection settings (`SystemPropertiesProtection.exe`) to enable
/// System Restore or configure disk space allocation.
#[cfg(windows)]
pub fn open_system_protection_settings() -> Result<()> {
    use std::process::Command;
    Command::new("SystemPropertiesProtection.exe").spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn open_system_protection_settings() -> Result<()> {
    Err(anyhow!("System Protection settings are Windows-only."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_restore_point_description() {
        assert_eq!(
            sanitize_restore_point_description(""),
            "Altair App Store — Manual Restore Point"
        );
        let long = "A".repeat(400);
        assert_eq!(sanitize_restore_point_description(&long).len(), 240);
        assert!(!sanitize_restore_point_description("App\r\nName").contains('\n'));
    }

    #[test]
    fn formats_wmi_datetime_and_parses_single_and_array_json() {
        assert_eq!(
            format_wmi_datetime("20261222143015.000000+000"),
            "2026-12-22 14:30:15"
        );
        let single = r#"{"SequenceNumber":42,"Description":"Altair App Store — Uninstall Foo","RestorePointType":1,"EventType":100,"CreationTime":"20261222143015.000000+000"}"#;
        let parsed = parse_restore_points_json(single);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].sequence_number, 42);
        assert!(parsed[0].is_altair());
        assert_eq!(parsed[0].type_label(), "Application Uninstall");
        assert_eq!(parsed[0].creation_time, "2026-12-22 14:30:15");

        let array = r#"[
            {"SequenceNumber":1,"Description":"Windows Update","RestorePointType":0,"EventType":100,"CreationTime":"20261220100000.000000+000"},
            {"SequenceNumber":5,"Description":"Altair Manual","RestorePointType":12,"EventType":100,"CreationTime":"20261222120000.000000+000"}
        ]"#;
        let list = parse_restore_points_json(array);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].sequence_number, 5);
        assert_eq!(list[1].sequence_number, 1);
        assert!(parse_restore_points_json("").is_empty());
    }

    #[test]
    fn evaluate_restore_point_preflight_flags_disabled_and_throttled() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-12-30T12:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let disabled = evaluate_restore_point_preflight(false, Some(1440), None, now);
        assert!(!disabled.enabled);
        assert!(disabled.warning.as_deref().unwrap().contains("disabled"));

        let throttled = evaluate_restore_point_preflight(
            true,
            Some(1440),
            Some("20261230060000.000000+000"),
            now,
        );
        assert!(throttled.enabled);
        assert!(throttled.recently_created);
        assert!(throttled.warning.as_deref().unwrap().contains("1440 min"));

        let expired = evaluate_restore_point_preflight(
            true,
            Some(1440),
            Some("20261228060000.000000+000"),
            now,
        );
        assert!(expired.enabled);
        assert!(!expired.recently_created);
        assert!(expired.warning.is_none());
    }
}
