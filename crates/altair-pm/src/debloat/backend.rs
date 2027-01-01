//! Mockable system backend trait, live Windows implementation (zero shell interpolation),
//! and deterministic in-memory `MockDebloatBackend` for cross-platform CI tests.

use crate::debloat::env::{SystemEnvironment, detect_system_environment};
use crate::debloat::safety::{
    is_protected_appx, validate_appx_package_name, validate_optional_feature_name,
    validate_scheduled_task_path, validate_service_name,
};
use altair_core::{RegHive, RegValue, ServiceStartMode};
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

/// Metadata for an installed AppX/MSIX package discovered via Windows enumeration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledAppxPackage {
    pub name: String,
    pub package_full_name: String,
    pub package_family_name: String,
    pub publisher: String,
    pub version: String,
    pub non_removable: bool,
    pub is_framework: bool,
    pub signature_kind: String,
}

impl InstalledAppxPackage {
    pub fn is_protected(&self) -> bool {
        self.non_removable || self.is_framework || is_protected_appx(&self.name)
    }
}

/// Abstract backend so the entire planner, diff engine, drift detector, and snapshot rollback
/// flow runs identically in Linux/Windows unit tests and against live Windows APIs.
pub trait DebloatBackend: Send + Sync {
    fn read_registry(&self, hive: RegHive, path: &str, name: &str) -> Result<Option<RegValue>>;
    fn write_registry(&self, hive: RegHive, path: &str, name: &str, value: &RegValue)
    -> Result<()>;
    fn delete_registry_value(&self, hive: RegHive, path: &str, name: &str) -> Result<()>;
    fn read_service_start(&self, name: &str) -> Result<Option<ServiceStartMode>>;
    fn set_service_start(&self, name: &str, mode: ServiceStartMode) -> Result<()>;
    fn list_appx_packages(&self) -> Result<Vec<InstalledAppxPackage>>;
    fn remove_appx_package(
        &self,
        full_name: &str,
        family_name: &str,
        all_users: bool,
    ) -> Result<()>;
    fn read_scheduled_task_enabled(&self, task_path: &str) -> Result<Option<bool>>;
    fn set_scheduled_task_enabled(&self, task_path: &str, enabled: bool) -> Result<()>;
    fn read_optional_feature_enabled(&self, feature_name: &str) -> Result<Option<bool>>;
    fn set_optional_feature_enabled(&self, feature_name: &str, enabled: bool) -> Result<()>;
    fn system_environment(&self) -> SystemEnvironment;
}

/// Parses JSON output from `Get-AppxPackage | Select-Object ... | ConvertTo-Json -Compress`.
/// Handles empty strings, single objects, and arrays gracefully.
pub fn parse_appx_packages_json(raw: &str) -> Vec<InstalledAppxPackage> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Vec::new();
    }
    let val = match serde_json::from_str::<serde_json::Value>(trimmed) {
        Ok(v) => v,
        Err(err) => {
            tracing::warn!("Failed to parse Get-AppxPackage JSON output: {err}");
            return Vec::new();
        }
    };
    let items: Vec<&serde_json::Value> = match &val {
        serde_json::Value::Array(arr) => arr.iter().collect(),
        obj @ serde_json::Value::Object(_) => vec![obj],
        _ => return Vec::new(),
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(name) = item.get("Name").and_then(|v| v.as_str()) else {
            continue;
        };
        let full_name = item
            .get("PackageFullName")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .to_string();
        let family_name = item
            .get("PackageFamilyName")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .to_string();
        let publisher = item
            .get("Publisher")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let version = item
            .get("Version")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let non_removable = item
            .get("NonRemovable")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let is_framework = item
            .get("IsFramework")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let signature_kind = item
            .get("SignatureKind")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        out.push(InstalledAppxPackage {
            name: name.to_string(),
            package_full_name: full_name,
            package_family_name: family_name,
            publisher,
            version,
            non_removable,
            is_framework,
            signature_kind,
        });
    }
    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    out
}

/// Live Windows backend using native `winreg`, Win32 SCM, Task Scheduler COM, and fixed zero-interpolation PowerShell cmdlets.
pub struct WindowsDebloatBackend {
    prefer_pwsh7: bool,
}

impl WindowsDebloatBackend {
    pub fn new(prefer_pwsh7: bool) -> Self {
        Self { prefer_pwsh7 }
    }
}

impl Default for WindowsDebloatBackend {
    fn default() -> Self {
        Self::new(false)
    }
}

#[cfg(windows)]
fn hive_root(hive: RegHive) -> winreg::HKEY {
    match hive {
        RegHive::Hkcu => winreg::enums::HKEY_CURRENT_USER,
        RegHive::Hklm => winreg::enums::HKEY_LOCAL_MACHINE,
    }
}

#[cfg(windows)]
pub(crate) fn write_registry_native(
    hive: RegHive,
    path: &str,
    name: &str,
    value: &RegValue,
) -> Result<()> {
    use winreg::RegKey;
    use winreg::enums::REG_EXPAND_SZ;

    if crate::debloat::safety::is_protected_registry_target(hive, path, name) {
        anyhow::bail!(
            "Refusing protected or non-allowlisted registry write: {}\\{path} ({name})",
            hive.display_prefix()
        );
    }
    if matches!(value, RegValue::DeleteValue) {
        return delete_registry_value_native(hive, path, name);
    }
    let root = RegKey::predef(hive_root(hive));
    let (key, _) = root.create_subkey(path)?;
    match value {
        RegValue::Dword(v) => key.set_value(name, v)?,
        RegValue::Qword(v) => key.set_value(name, v)?,
        RegValue::Sz(s) => key.set_value(name, s)?,
        RegValue::ExpandSz(s) => {
            let mut bytes = Vec::with_capacity((s.len() + 1) * 2);
            for u in s.encode_utf16().chain(std::iter::once(0)) {
                bytes.extend_from_slice(&u.to_le_bytes());
            }
            let raw = winreg::RegValue {
                bytes: bytes.into(),
                vtype: REG_EXPAND_SZ,
            };
            key.set_raw_value(name, &raw)?;
        }
        RegValue::DeleteValue => {}
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn delete_registry_value_native(hive: RegHive, path: &str, name: &str) -> Result<()> {
    use winreg::RegKey;
    use winreg::enums::KEY_SET_VALUE;

    if crate::debloat::safety::is_protected_registry_target(hive, path, name) {
        anyhow::bail!(
            "Refusing protected or non-allowlisted registry deletion: {}\\{path} ({name})",
            hive.display_prefix()
        );
    }
    let root = RegKey::predef(hive_root(hive));
    let Ok(key) = root.open_subkey_with_flags(path, KEY_SET_VALUE) else {
        return Ok(());
    };
    let _ = key.delete_value(name);
    Ok(())
}

#[cfg(windows)]
pub(crate) fn set_service_start_native(name: &str, mode: ServiceStartMode) -> Result<()> {
    use windows::Win32::System::Services::{
        ChangeServiceConfigW, CloseServiceHandle, ENUM_SERVICE_TYPE, OpenSCManagerW, OpenServiceW,
        SC_MANAGER_CONNECT, SERVICE_AUTO_START, SERVICE_CHANGE_CONFIG, SERVICE_DEMAND_START,
        SERVICE_DISABLED, SERVICE_ERROR, SERVICE_NO_CHANGE, SERVICE_START_TYPE,
    };
    use windows::core::PCWSTR;

    validate_service_name(name)?;
    let start_type: SERVICE_START_TYPE = match mode {
        ServiceStartMode::Automatic => SERVICE_AUTO_START,
        ServiceStartMode::Manual => SERVICE_DEMAND_START,
        ServiceStartMode::Disabled => SERVICE_DISABLED,
    };
    let svc_w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();

    // SAFETY: Standard Win32 SCM API calls with properly closed handles.
    unsafe {
        let scm = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT)
            .map_err(|e| anyhow!("OpenSCManagerW failed: {e}"))?;
        let svc_res = OpenServiceW(scm, PCWSTR(svc_w.as_ptr()), SERVICE_CHANGE_CONFIG);
        let svc = match svc_res {
            Ok(h) => h,
            Err(e) => {
                let _ = CloseServiceHandle(scm);
                return Err(anyhow!("OpenServiceW('{name}') failed: {e}"));
            }
        };
        let change_res = ChangeServiceConfigW(
            svc,
            ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
            start_type,
            SERVICE_ERROR(SERVICE_NO_CHANGE),
            PCWSTR::null(),
            PCWSTR::null(),
            None,
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
        );
        let _ = CloseServiceHandle(svc);
        let _ = CloseServiceHandle(scm);
        change_res.map_err(|e| anyhow!("ChangeServiceConfigW('{name}') failed: {e}"))?;
    }
    Ok(())
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub(crate) fn set_service_start_native(name: &str, _mode: ServiceStartMode) -> Result<()> {
    validate_service_name(name)?;
    Err(anyhow!("Windows service management is Windows-only."))
}

#[cfg(windows)]
pub(crate) fn remove_appx_native(
    full_name: &str,
    family_name: &str,
    all_users: bool,
) -> Result<()> {
    use std::os::windows::process::CommandExt as _;
    use std::process::{Command, Stdio};

    validate_appx_package_name(full_name)?;
    if !family_name.is_empty() {
        validate_appx_package_name(family_name)?;
    }

    // Pass validated package identifier solely through environment variable (zero string interpolation).
    const SCRIPT_USER: &str = "Remove-AppxPackage -Package $env:ALTAIR_APPX_FULL -ErrorAction Stop";
    const SCRIPT_ALL: &str = "$p = $env:ALTAIR_APPX_FULL; Remove-AppxPackage -Package $p -AllUsers -ErrorAction SilentlyContinue; $fam = $env:ALTAIR_APPX_FAMILY; if ($fam) { Get-AppxProvisionedPackage -Online | Where-Object { $_.DisplayName -eq ($fam -split '_')[0] } | Remove-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Out-Null }";

    let script = if all_users { SCRIPT_ALL } else { SCRIPT_USER };
    let ps_exe = crate::powershell::resolve_powershell_exe(false);
    let out = Command::new(&ps_exe)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ALTAIR_APPX_FULL", full_name)
        .env("ALTAIR_APPX_FAMILY", family_name)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(crate::process::CREATE_NO_WINDOW)
        .output()?;

    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(anyhow!(
            "Failed to remove AppX package '{full_name}': {stderr}"
        ))
    }
}

#[cfg(windows)]
pub(crate) fn set_scheduled_task_enabled_native(task_path: &str, enabled: bool) -> Result<()> {
    use std::os::windows::process::CommandExt as _;
    use std::process::{Command, Stdio};

    validate_scheduled_task_path(task_path)?;
    // Constant script reading validated task path via environment variable.
    let script = if enabled {
        "$p = $env:ALTAIR_TASK_PATH; $idx = $p.LastIndexOf('\\'); $folder = $p.Substring(0, $idx + 1); $name = $p.Substring($idx + 1); Enable-ScheduledTask -TaskPath $folder -TaskName $name -ErrorAction Stop | Out-Null"
    } else {
        "$p = $env:ALTAIR_TASK_PATH; $idx = $p.LastIndexOf('\\'); $folder = $p.Substring(0, $idx + 1); $name = $p.Substring($idx + 1); Disable-ScheduledTask -TaskPath $folder -TaskName $name -ErrorAction Stop | Out-Null"
    };
    let ps_exe = crate::powershell::resolve_powershell_exe(false);
    let out = Command::new(&ps_exe)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ALTAIR_TASK_PATH", task_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(crate::process::CREATE_NO_WINDOW)
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(anyhow!("Scheduled task update failed: {stderr}"))
    }
}

#[cfg(windows)]
pub(crate) fn set_optional_feature_enabled_native(feature_name: &str, enabled: bool) -> Result<()> {
    use std::os::windows::process::CommandExt as _;
    use std::process::{Command, Stdio};

    validate_optional_feature_name(feature_name)?;
    let script = if enabled {
        "Enable-WindowsOptionalFeature -Online -FeatureName $env:ALTAIR_OPT_FEATURE -NoRestart -ErrorAction Stop | Out-Null"
    } else {
        "Disable-WindowsOptionalFeature -Online -FeatureName $env:ALTAIR_OPT_FEATURE -NoRestart -ErrorAction Stop | Out-Null"
    };
    let ps_exe = crate::powershell::resolve_powershell_exe(false);
    let out = Command::new(&ps_exe)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ALTAIR_OPT_FEATURE", feature_name)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(crate::process::CREATE_NO_WINDOW)
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(anyhow!("Optional feature update failed: {stderr}"))
    }
}

/// Restarts Windows Explorer gracefully (only called after explicit user confirmation).
#[cfg(windows)]
pub fn restart_windows_explorer() -> Result<()> {
    use std::os::windows::process::CommandExt as _;
    use std::process::Command;

    match Command::new("taskkill")
        .args(["/F", "/IM", "explorer.exe"])
        .creation_flags(crate::process::CREATE_NO_WINDOW)
        .output()
    {
        Ok(out) if !out.status.success() => {
            tracing::debug!(
                "taskkill explorer.exe exited with {} (Explorer may not have been running)",
                out.status
            );
        }
        Err(err) => {
            tracing::warn!("Failed to spawn taskkill for explorer.exe: {err}");
        }
        Ok(_) => {}
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    Command::new("explorer.exe").spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn restart_windows_explorer() -> Result<()> {
    Err(anyhow!("Restarting Windows Explorer is Windows-only."))
}

impl DebloatBackend for WindowsDebloatBackend {
    fn read_registry(&self, hive: RegHive, path: &str, name: &str) -> Result<Option<RegValue>> {
        #[cfg(windows)]
        {
            use winreg::RegKey;
            use winreg::enums::{KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_QWORD, REG_SZ};

            let Ok(key) = RegKey::predef(hive_root(hive)).open_subkey_with_flags(path, KEY_READ)
            else {
                return Ok(None);
            };
            let Ok(raw) = key.get_raw_value(name) else {
                return Ok(None);
            };
            let val = match raw.vtype {
                REG_DWORD if raw.bytes.len() >= 4 => RegValue::Dword(u32::from_le_bytes([
                    raw.bytes[0],
                    raw.bytes[1],
                    raw.bytes[2],
                    raw.bytes[3],
                ])),
                REG_QWORD if raw.bytes.len() >= 8 => RegValue::Qword(u64::from_le_bytes([
                    raw.bytes[0],
                    raw.bytes[1],
                    raw.bytes[2],
                    raw.bytes[3],
                    raw.bytes[4],
                    raw.bytes[5],
                    raw.bytes[6],
                    raw.bytes[7],
                ])),
                REG_SZ => RegValue::Sz(key.get_value::<String, _>(name).unwrap_or_default()),
                REG_EXPAND_SZ => {
                    RegValue::ExpandSz(key.get_value::<String, _>(name).unwrap_or_default())
                }
                _ => return Ok(None),
            };
            Ok(Some(val))
        }
        #[cfg(not(windows))]
        {
            let _ = (hive, path, name);
            Ok(None)
        }
    }

    fn write_registry(
        &self,
        hive: RegHive,
        path: &str,
        name: &str,
        value: &RegValue,
    ) -> Result<()> {
        #[cfg(windows)]
        {
            write_registry_native(hive, path, name, value)
        }
        #[cfg(not(windows))]
        {
            let _ = (hive, path, name, value);
            Err(anyhow!("Registry modification is Windows-only."))
        }
    }

    fn delete_registry_value(&self, hive: RegHive, path: &str, name: &str) -> Result<()> {
        #[cfg(windows)]
        {
            delete_registry_value_native(hive, path, name)
        }
        #[cfg(not(windows))]
        {
            let _ = (hive, path, name);
            Err(anyhow!("Registry deletion is Windows-only."))
        }
    }

    fn read_service_start(&self, name: &str) -> Result<Option<ServiceStartMode>> {
        #[cfg(windows)]
        {
            use winreg::RegKey;
            use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

            let subkey = format!(r"SYSTEM\CurrentControlSet\Services\{name}");
            let Ok(key) =
                RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(subkey, KEY_READ)
            else {
                return Ok(None);
            };
            let Ok(start_val) = key.get_value::<u32, _>("Start") else {
                return Ok(None);
            };
            Ok(ServiceStartMode::from_reg_dword(start_val))
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            Ok(None)
        }
    }

    fn set_service_start(&self, name: &str, mode: ServiceStartMode) -> Result<()> {
        set_service_start_native(name, mode)
    }

    fn list_appx_packages(&self) -> Result<Vec<InstalledAppxPackage>> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            use std::process::{Command, Stdio};

            const SCRIPT: &str = "Get-AppxPackage | Select-Object Name,PackageFullName,PackageFamilyName,Publisher,Version,NonRemovable,IsFramework,@{n='SignatureKind';e={$_.SignatureKind.ToString()}} | ConvertTo-Json -Compress";
            let exe = crate::powershell::resolve_powershell_exe(self.prefer_pwsh7);
            let out = Command::new(exe)
                .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(crate::process::CREATE_NO_WINDOW)
                .output();
            match out {
                Ok(o) if o.status.success() => Ok(parse_appx_packages_json(
                    &String::from_utf8_lossy(&o.stdout),
                )),
                Ok(o) => {
                    let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    tracing::warn!(
                        "Get-AppxPackage exited with {}: {}",
                        o.status,
                        if stderr.is_empty() {
                            "no stderr output"
                        } else {
                            &stderr
                        }
                    );
                    Ok(Vec::new())
                }
                Err(err) => {
                    tracing::warn!("Failed to spawn PowerShell for Get-AppxPackage: {err}");
                    Ok(Vec::new())
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = self.prefer_pwsh7;
            Ok(Vec::new())
        }
    }

    fn remove_appx_package(
        &self,
        full_name: &str,
        family_name: &str,
        all_users: bool,
    ) -> Result<()> {
        #[cfg(windows)]
        {
            remove_appx_native(full_name, family_name, all_users)
        }
        #[cfg(not(windows))]
        {
            let _ = (full_name, family_name, all_users);
            validate_appx_package_name(full_name)?;
            Err(anyhow!("AppX removal is Windows-only."))
        }
    }

    fn read_scheduled_task_enabled(&self, task_path: &str) -> Result<Option<bool>> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            use std::process::{Command, Stdio};

            validate_scheduled_task_path(task_path)?;
            const SCRIPT: &str = "$p = $env:ALTAIR_TASK_PATH; $idx = $p.LastIndexOf('\\'); $folder = $p.Substring(0, $idx + 1); $name = $p.Substring($idx + 1); $t = Get-ScheduledTask -TaskPath $folder -TaskName $name -ErrorAction SilentlyContinue; if ($t) { $t.State.ToString() }";
            let ps_exe = crate::powershell::resolve_powershell_exe(false);
            let out = Command::new(&ps_exe)
                .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
                .env("ALTAIR_TASK_PATH", task_path)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(crate::process::CREATE_NO_WINDOW)
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    let s = String::from_utf8_lossy(&o.stdout)
                        .trim()
                        .to_ascii_lowercase();
                    if s.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(s != "disabled"))
                    }
                }
                Ok(o) => {
                    tracing::warn!("Get-ScheduledTask('{task_path}') exited with {}", o.status);
                    Ok(None)
                }
                Err(err) => {
                    tracing::warn!(
                        "Failed to spawn PowerShell for Get-ScheduledTask('{task_path}'): {err}"
                    );
                    Ok(None)
                }
            }
        }
        #[cfg(not(windows))]
        {
            validate_scheduled_task_path(task_path)?;
            Ok(None)
        }
    }

    fn set_scheduled_task_enabled(&self, task_path: &str, enabled: bool) -> Result<()> {
        #[cfg(windows)]
        {
            set_scheduled_task_enabled_native(task_path, enabled)
        }
        #[cfg(not(windows))]
        {
            let _ = enabled;
            validate_scheduled_task_path(task_path)?;
            Err(anyhow!("Scheduled task management is Windows-only."))
        }
    }

    fn read_optional_feature_enabled(&self, feature_name: &str) -> Result<Option<bool>> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            use std::process::{Command, Stdio};

            validate_optional_feature_name(feature_name)?;
            const SCRIPT: &str = "$f = Get-WindowsOptionalFeature -Online -FeatureName $env:ALTAIR_OPT_FEATURE -ErrorAction SilentlyContinue; if ($f) { $f.State.ToString() }";
            let ps_exe = crate::powershell::resolve_powershell_exe(false);
            let out = Command::new(&ps_exe)
                .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
                .env("ALTAIR_OPT_FEATURE", feature_name)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(crate::process::CREATE_NO_WINDOW)
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    let s = String::from_utf8_lossy(&o.stdout)
                        .trim()
                        .to_ascii_lowercase();
                    if s.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(s == "enabled"))
                    }
                }
                Ok(o) => {
                    tracing::warn!(
                        "Get-WindowsOptionalFeature('{feature_name}') exited with {}",
                        o.status
                    );
                    Ok(None)
                }
                Err(err) => {
                    tracing::warn!(
                        "Failed to spawn PowerShell for Get-WindowsOptionalFeature('{feature_name}'): {err}"
                    );
                    Ok(None)
                }
            }
        }
        #[cfg(not(windows))]
        {
            validate_optional_feature_name(feature_name)?;
            Ok(None)
        }
    }

    fn set_optional_feature_enabled(&self, feature_name: &str, enabled: bool) -> Result<()> {
        #[cfg(windows)]
        {
            set_optional_feature_enabled_native(feature_name, enabled)
        }
        #[cfg(not(windows))]
        {
            let _ = enabled;
            validate_optional_feature_name(feature_name)?;
            Err(anyhow!("Optional feature management is Windows-only."))
        }
    }

    fn system_environment(&self) -> SystemEnvironment {
        detect_system_environment()
    }
}

/// Batched read-only wrapper around [`WindowsDebloatBackend`] that fetches installed AppX packages,
/// scheduled task states, and Windows optional feature states in **one** PowerShell invocation
/// instead of spawning a separate PowerShell process per tweak during Debloater scans.
pub struct BatchedWindowsDebloatBackend {
    inner: WindowsDebloatBackend,
    appx_cache: Option<Vec<InstalledAppxPackage>>,
    task_cache: HashMap<String, Option<bool>>,
    feature_cache: HashMap<String, Option<bool>>,
}

impl BatchedWindowsDebloatBackend {
    pub fn prefetch(prefer_pwsh7: bool, task_paths: &[String], feature_names: &[String]) -> Self {
        let inner = WindowsDebloatBackend::new(prefer_pwsh7);
        let mut appx_cache: Option<Vec<InstalledAppxPackage>> = None;
        let mut task_cache: HashMap<String, Option<bool>> = HashMap::new();
        let mut feature_cache: HashMap<String, Option<bool>> = HashMap::new();

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            use std::process::{Command, Stdio};

            let valid_tasks: Vec<String> = task_paths
                .iter()
                .filter(|p| validate_scheduled_task_path(p).is_ok())
                .cloned()
                .collect();
            let valid_features: Vec<String> = feature_names
                .iter()
                .filter(|f| validate_optional_feature_name(f).is_ok())
                .cloned()
                .collect();

            let tasks_json =
                serde_json::to_string(&valid_tasks).unwrap_or_else(|_| "[]".to_string());
            let features_json =
                serde_json::to_string(&valid_features).unwrap_or_else(|_| "[]".to_string());

            // Single constant PowerShell script reading strictly validated JSON arrays from env vars.
            const BATCH_SCRIPT: &str = "\
$appx = @(Get-AppxPackage -ErrorAction SilentlyContinue | Select-Object Name,PackageFullName,PackageFamilyName,Publisher,Version,NonRemovable,IsFramework,@{n='SignatureKind';e={$_.SignatureKind.ToString()}}); \
$taskStates = @{}; \
$taskList = if ($env:ALTAIR_TASK_PATHS_JSON) { @($env:ALTAIR_TASK_PATHS_JSON | ConvertFrom-Json) } else { @() }; \
foreach ($p in $taskList) { \
  if (-not $p) { continue }; \
  $idx = $p.LastIndexOf('\\'); \
  if ($idx -lt 0) { continue }; \
  $folder = $p.Substring(0, $idx + 1); \
  $name = $p.Substring($idx + 1); \
  $t = Get-ScheduledTask -TaskPath $folder -TaskName $name -ErrorAction SilentlyContinue; \
  if ($t) { $taskStates[$p] = $t.State.ToString() } \
}; \
$featStates = @{}; \
$featList = if ($env:ALTAIR_OPT_FEATURES_JSON) { @($env:ALTAIR_OPT_FEATURES_JSON | ConvertFrom-Json) } else { @() }; \
foreach ($f in $featList) { \
  if (-not $f) { continue }; \
  $fo = Get-WindowsOptionalFeature -Online -FeatureName $f -ErrorAction SilentlyContinue; \
  if ($fo) { $featStates[$f] = $fo.State.ToString() } \
}; \
[PSCustomObject]@{ appx = $appx; tasks = $taskStates; features = $featStates } | ConvertTo-Json -Depth 4 -Compress";

            let exe = crate::powershell::resolve_powershell_exe(prefer_pwsh7);
            match Command::new(exe)
                .args(["-NoProfile", "-NonInteractive", "-Command", BATCH_SCRIPT])
                .env("ALTAIR_TASK_PATHS_JSON", tasks_json)
                .env("ALTAIR_OPT_FEATURES_JSON", features_json)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(crate::process::CREATE_NO_WINDOW)
                .output()
            {
                Ok(out) if out.status.success() => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(stdout.trim()) {
                        if let Some(appx_val) = val.get("appx") {
                            appx_cache = Some(parse_appx_packages_json(&appx_val.to_string()));
                        }
                        if let Some(tasks_obj) = val.get("tasks").and_then(|v| v.as_object()) {
                            for p in &valid_tasks {
                                let state = tasks_obj
                                    .get(p)
                                    .and_then(|v| v.as_str())
                                    .map(|s| !s.trim().eq_ignore_ascii_case("disabled"));
                                task_cache.insert(p.to_ascii_lowercase(), state);
                            }
                        }
                        if let Some(feats_obj) = val.get("features").and_then(|v| v.as_object()) {
                            for f in &valid_features {
                                let state = feats_obj
                                    .get(f)
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.trim().eq_ignore_ascii_case("enabled"));
                                feature_cache.insert(f.to_ascii_lowercase(), state);
                            }
                        }
                    } else {
                        tracing::warn!("Failed to parse batched Debloater scan JSON output");
                    }
                }
                Ok(out) => {
                    tracing::warn!("Batched Debloater scan exited with {}", out.status);
                }
                Err(err) => {
                    tracing::warn!("Failed to spawn batched Debloater PowerShell scan: {err}");
                }
            }
            // Ensure absent tasks/features from the batch don't trigger fallback cold-starts.
            if appx_cache.is_some() {
                for p in &valid_tasks {
                    task_cache.entry(p.to_ascii_lowercase()).or_insert(None);
                }
                for f in &valid_features {
                    feature_cache.entry(f.to_ascii_lowercase()).or_insert(None);
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (task_paths, feature_names);
            appx_cache = Some(Vec::new());
            let _ = (&mut task_cache, &mut feature_cache);
        }

        Self {
            inner,
            appx_cache,
            task_cache,
            feature_cache,
        }
    }
}

impl DebloatBackend for BatchedWindowsDebloatBackend {
    fn read_registry(&self, hive: RegHive, path: &str, name: &str) -> Result<Option<RegValue>> {
        self.inner.read_registry(hive, path, name)
    }

    fn write_registry(
        &self,
        hive: RegHive,
        path: &str,
        name: &str,
        value: &RegValue,
    ) -> Result<()> {
        self.inner.write_registry(hive, path, name, value)
    }

    fn delete_registry_value(&self, hive: RegHive, path: &str, name: &str) -> Result<()> {
        self.inner.delete_registry_value(hive, path, name)
    }

    fn read_service_start(&self, name: &str) -> Result<Option<ServiceStartMode>> {
        self.inner.read_service_start(name)
    }

    fn set_service_start(&self, name: &str, mode: ServiceStartMode) -> Result<()> {
        self.inner.set_service_start(name, mode)
    }

    fn list_appx_packages(&self) -> Result<Vec<InstalledAppxPackage>> {
        if let Some(cached) = &self.appx_cache {
            return Ok(cached.clone());
        }
        self.inner.list_appx_packages()
    }

    fn remove_appx_package(
        &self,
        full_name: &str,
        family_name: &str,
        all_users: bool,
    ) -> Result<()> {
        self.inner
            .remove_appx_package(full_name, family_name, all_users)
    }

    fn read_scheduled_task_enabled(&self, task_path: &str) -> Result<Option<bool>> {
        if let Some(cached) = self.task_cache.get(&task_path.to_ascii_lowercase()) {
            return Ok(*cached);
        }
        self.inner.read_scheduled_task_enabled(task_path)
    }

    fn set_scheduled_task_enabled(&self, task_path: &str, enabled: bool) -> Result<()> {
        self.inner.set_scheduled_task_enabled(task_path, enabled)
    }

    fn read_optional_feature_enabled(&self, feature_name: &str) -> Result<Option<bool>> {
        if let Some(cached) = self.feature_cache.get(&feature_name.to_ascii_lowercase()) {
            return Ok(*cached);
        }
        self.inner.read_optional_feature_enabled(feature_name)
    }

    fn set_optional_feature_enabled(&self, feature_name: &str, enabled: bool) -> Result<()> {
        self.inner
            .set_optional_feature_enabled(feature_name, enabled)
    }

    fn system_environment(&self) -> SystemEnvironment {
        self.inner.system_environment()
    }
}

/// Deterministic in-memory backend for unit testing planning, diffing, drift detection,
/// partial-failure recovery, and exact rollback without touching the host OS.
#[derive(Default)]
pub struct MockDebloatBackend {
    pub env: SystemEnvironment,
    pub registry: Mutex<HashMap<(RegHive, String, String), RegValue>>,
    pub services: Mutex<HashMap<String, ServiceStartMode>>,
    pub tasks: Mutex<HashMap<String, bool>>,
    pub features: Mutex<HashMap<String, bool>>,
    pub appx: Mutex<Vec<InstalledAppxPackage>>,
    pub fail_writes_on: Mutex<Option<String>>,
}

impl MockDebloatBackend {
    pub fn with_env(env: SystemEnvironment) -> Self {
        Self {
            env,
            ..Default::default()
        }
    }

    pub fn seed_registry(&self, hive: RegHive, path: &str, name: &str, value: RegValue) {
        self.registry.lock().unwrap().insert(
            (hive, path.to_ascii_lowercase(), name.to_ascii_lowercase()),
            value,
        );
    }

    pub fn seed_service(&self, name: &str, mode: ServiceStartMode) {
        self.services
            .lock()
            .unwrap()
            .insert(name.to_ascii_lowercase(), mode);
    }

    pub fn seed_task(&self, path: &str, enabled: bool) {
        self.tasks
            .lock()
            .unwrap()
            .insert(path.to_ascii_lowercase(), enabled);
    }

    pub fn seed_appx(&self, pkg: InstalledAppxPackage) {
        self.appx.lock().unwrap().push(pkg);
    }
}

impl DebloatBackend for MockDebloatBackend {
    fn read_registry(&self, hive: RegHive, path: &str, name: &str) -> Result<Option<RegValue>> {
        Ok(self
            .registry
            .lock()
            .unwrap()
            .get(&(hive, path.to_ascii_lowercase(), name.to_ascii_lowercase()))
            .cloned())
    }

    fn write_registry(
        &self,
        hive: RegHive,
        path: &str,
        name: &str,
        value: &RegValue,
    ) -> Result<()> {
        if let Some(fail_needle) = self.fail_writes_on.lock().unwrap().as_deref() {
            let needle = fail_needle.to_ascii_lowercase();
            if path.to_ascii_lowercase().contains(&needle)
                || name.to_ascii_lowercase().contains(&needle)
            {
                return Err(anyhow!("Injected failure on {name}"));
            }
        }
        if matches!(value, RegValue::DeleteValue) {
            return self.delete_registry_value(hive, path, name);
        }
        self.registry.lock().unwrap().insert(
            (hive, path.to_ascii_lowercase(), name.to_ascii_lowercase()),
            value.clone(),
        );
        Ok(())
    }

    fn delete_registry_value(&self, hive: RegHive, path: &str, name: &str) -> Result<()> {
        self.registry.lock().unwrap().remove(&(
            hive,
            path.to_ascii_lowercase(),
            name.to_ascii_lowercase(),
        ));
        Ok(())
    }

    fn read_service_start(&self, name: &str) -> Result<Option<ServiceStartMode>> {
        Ok(self
            .services
            .lock()
            .unwrap()
            .get(&name.to_ascii_lowercase())
            .copied())
    }

    fn set_service_start(&self, name: &str, mode: ServiceStartMode) -> Result<()> {
        validate_service_name(name)?;
        self.services
            .lock()
            .unwrap()
            .insert(name.to_ascii_lowercase(), mode);
        Ok(())
    }

    fn list_appx_packages(&self) -> Result<Vec<InstalledAppxPackage>> {
        Ok(self.appx.lock().unwrap().clone())
    }

    fn remove_appx_package(
        &self,
        full_name: &str,
        _family_name: &str,
        _all_users: bool,
    ) -> Result<()> {
        validate_appx_package_name(full_name)?;
        self.appx
            .lock()
            .unwrap()
            .retain(|p| !p.package_full_name.eq_ignore_ascii_case(full_name));
        Ok(())
    }

    fn read_scheduled_task_enabled(&self, task_path: &str) -> Result<Option<bool>> {
        Ok(self
            .tasks
            .lock()
            .unwrap()
            .get(&task_path.to_ascii_lowercase())
            .copied())
    }

    fn set_scheduled_task_enabled(&self, task_path: &str, enabled: bool) -> Result<()> {
        validate_scheduled_task_path(task_path)?;
        self.tasks
            .lock()
            .unwrap()
            .insert(task_path.to_ascii_lowercase(), enabled);
        Ok(())
    }

    fn read_optional_feature_enabled(&self, feature_name: &str) -> Result<Option<bool>> {
        Ok(self
            .features
            .lock()
            .unwrap()
            .get(&feature_name.to_ascii_lowercase())
            .copied())
    }

    fn set_optional_feature_enabled(&self, feature_name: &str, enabled: bool) -> Result<()> {
        validate_optional_feature_name(feature_name)?;
        self.features
            .lock()
            .unwrap()
            .insert(feature_name.to_ascii_lowercase(), enabled);
        Ok(())
    }

    fn system_environment(&self) -> SystemEnvironment {
        self.env.clone()
    }
}
