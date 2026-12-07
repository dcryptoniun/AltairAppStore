use crate::startup::is_startup_approved_bytes_enabled;
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::PathBuf;

/// Storage source of a Windows Startup entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartupLocation {
    HkcuRun,
    HklmRun,
    UserStartupFolder,
    CommonStartupFolder,
}

impl StartupLocation {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::HkcuRun => "Current User (Registry)",
            Self::HklmRun => "All Users (HKLM Registry)",
            Self::UserStartupFolder => "User Startup Folder",
            Self::CommonStartupFolder => "All Users Startup Folder",
        }
    }

    pub const fn requires_admin(self) -> bool {
        matches!(self, Self::HklmRun | Self::CommonStartupFolder)
    }

    const fn is_registry(self) -> bool {
        matches!(self, Self::HkcuRun | Self::HklmRun)
    }
}

/// Discovered Windows Startup program entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupAppEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: StartupLocation,
    pub enabled: bool,
}

impl StartupAppEntry {
    pub const fn requires_admin(&self) -> bool {
        self.location.requires_admin()
    }
}

/// Builds a 12-byte Windows `StartupApproved` binary payload (`0x02` = enabled, `0x03` = disabled).
pub fn encode_startup_approved_bytes(enabled: bool) -> [u8; 12] {
    let mut buf = [0u8; 12];
    buf[0] = if enabled { 0x02 } else { 0x03 };
    buf
}

#[cfg(windows)]
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const APPROVED_RUN_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
#[cfg(windows)]
const APPROVED_FOLDER_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";

/// Enumerates Windows auto-start entries across HKCU/HKLM Run and Startup folders.
#[cfg(windows)]
pub fn list_startup_apps() -> Vec<StartupAppEntry> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let mut items = Vec::new();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    collect_registry_run_entries(&hkcu, StartupLocation::HkcuRun, &mut items);
    collect_registry_run_entries(&hklm, StartupLocation::HklmRun, &mut items);

    let hkcu_folder_approved = read_approved_map(&hkcu, APPROVED_FOLDER_PATH);
    let hklm_folder_approved = read_approved_map(&hklm, APPROVED_FOLDER_PATH);

    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        collect_folder_entries(
            &dir,
            StartupLocation::UserStartupFolder,
            &hkcu_folder_approved,
            &mut items,
        );
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        let dir = PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        collect_folder_entries(
            &dir,
            StartupLocation::CommonStartupFolder,
            &hklm_folder_approved,
            &mut items,
        );
    }

    items.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.location.display_label().cmp(b.location.display_label()))
    });
    items
}

#[cfg(not(windows))]
pub fn list_startup_apps() -> Vec<StartupAppEntry> {
    Vec::new()
}

#[cfg(windows)]
fn read_approved_map(root: &winreg::RegKey, subkey: &str) -> HashMap<String, bool> {
    use winreg::enums::KEY_READ;
    let mut map = HashMap::new();
    let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ) else {
        return map;
    };
    for (name, val) in key.enum_values().flatten() {
        map.insert(
            name.to_ascii_lowercase(),
            is_startup_approved_bytes_enabled(&val.bytes),
        );
    }
    map
}

#[cfg(windows)]
fn collect_registry_run_entries(
    root: &winreg::RegKey,
    location: StartupLocation,
    out: &mut Vec<StartupAppEntry>,
) {
    use winreg::enums::KEY_READ;
    let approved = read_approved_map(root, APPROVED_RUN_PATH);
    let Ok(run_key) = root.open_subkey_with_flags(RUN_KEY_PATH, KEY_READ) else {
        return;
    };
    for (name, val) in run_key.enum_values().flatten() {
        let wide: Vec<u16> = val
            .bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|&ch| ch != 0)
            .collect();
        let command = String::from_utf16_lossy(&wide).trim().to_string();
        let enabled = approved
            .get(&name.to_ascii_lowercase())
            .copied()
            .unwrap_or(true);
        let id = format!("{}::{name}", location.display_label());
        out.push(StartupAppEntry {
            id,
            name,
            command,
            location,
            enabled,
        });
    }
}

#[cfg(windows)]
fn collect_folder_entries(
    dir: &PathBuf,
    location: StartupLocation,
    approved: &HashMap<String, bool>,
    out: &mut Vec<StartupAppEntry>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if file_name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(file_name)
            .to_string();
        let enabled = approved
            .get(&file_name.to_ascii_lowercase())
            .copied()
            .unwrap_or(true);
        out.push(StartupAppEntry {
            id: format!("{}::{file_name}", location.display_label()),
            name,
            command: path.display().to_string(),
            location,
            enabled,
        });
    }
}

/// Safely enables or disables a Windows Startup item via `Explorer\StartupApproved` without
/// deleting its command path.
#[cfg(windows)]
pub fn set_startup_app_enabled(entry: &StartupAppEntry, enabled: bool) -> Result<()> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_BINARY};
    use winreg::{RegKey, RegValue};

    let root = match entry.location {
        StartupLocation::HkcuRun | StartupLocation::UserStartupFolder => {
            RegKey::predef(HKEY_CURRENT_USER)
        }
        StartupLocation::HklmRun | StartupLocation::CommonStartupFolder => {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        }
    };
    let subkey_path = if entry.location.is_registry() {
        APPROVED_RUN_PATH
    } else {
        APPROVED_FOLDER_PATH
    };
    let value_name = if entry.location.is_registry() {
        entry.name.clone()
    } else {
        PathBuf::from(&entry.command)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&entry.name)
            .to_string()
    };

    let (approved_key, _) = root.create_subkey(subkey_path).with_context(|| {
        if entry.requires_admin() {
            format!(
                "Cannot modify {} without Administrator privileges",
                entry.location.display_label()
            )
        } else {
            format!("Failed to open {subkey_path}")
        }
    })?;

    let payload = encode_startup_approved_bytes(enabled);
    let reg_val = RegValue {
        vtype: REG_BINARY,
        bytes: std::borrow::Cow::Borrowed(&payload),
    };
    approved_key
        .set_raw_value(&value_name, &reg_val)
        .with_context(|| {
            if entry.requires_admin() {
                format!(
                    "Updating '{}' requires launching Altair as Administrator",
                    entry.name
                )
            } else {
                format!(
                    "Failed to update StartupApproved entry for '{}'",
                    entry.name
                )
            }
        })?;
    Ok(())
}

#[cfg(not(windows))]
pub fn set_startup_app_enabled(_entry: &StartupAppEntry, _enabled: bool) -> Result<()> {
    anyhow::bail!("Windows Startup Apps Manager is only supported on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_approved_encoding_roundtrips_with_flag_parser() {
        let enabled_bytes = encode_startup_approved_bytes(true);
        let disabled_bytes = encode_startup_approved_bytes(false);
        assert_eq!(enabled_bytes.len(), 12);
        assert_eq!(disabled_bytes.len(), 12);
        assert!(is_startup_approved_bytes_enabled(&enabled_bytes));
        assert!(!is_startup_approved_bytes_enabled(&disabled_bytes));
        assert!(StartupLocation::HklmRun.requires_admin());
        assert!(!StartupLocation::HkcuRun.requires_admin());
    }
}
