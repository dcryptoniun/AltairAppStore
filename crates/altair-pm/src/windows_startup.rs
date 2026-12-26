use crate::startup::is_startup_approved_bytes_enabled;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Storage source of a Windows Startup entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupLocation {
    HkcuRun,
    HklmRun,
    HklmRun32,
    UserStartupFolder,
    CommonStartupFolder,
    UserTask,
    CommonTask,
    SystemTask,
    PackagedTask,
}

impl StartupLocation {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::HkcuRun => "Current User (Registry)",
            Self::HklmRun => "All Users (HKLM Registry)",
            Self::HklmRun32 => "All Users (HKLM 32-bit)",
            Self::UserStartupFolder => "User Startup Folder",
            Self::CommonStartupFolder => "All Users Startup Folder",
            Self::UserTask => "Scheduled Task (User)",
            Self::CommonTask => "Scheduled Task (Machine)",
            Self::SystemTask => "Windows System Task",
            Self::PackagedTask => "Store / MSIX App",
        }
    }

    pub const fn short_badge(self) -> &'static str {
        match self {
            Self::HkcuRun => "HKCU Run",
            Self::HklmRun => "HKLM Run",
            Self::HklmRun32 => "HKLM Run32",
            Self::UserStartupFolder => "User Folder",
            Self::CommonStartupFolder => "Common Folder",
            Self::UserTask => "User Task",
            Self::CommonTask => "Machine Task",
            Self::SystemTask => "System Task",
            Self::PackagedTask => "MSIX App",
        }
    }

    pub const fn scope_label(self) -> &'static str {
        match self {
            Self::HkcuRun | Self::UserStartupFolder | Self::UserTask => "User",
            Self::HklmRun | Self::HklmRun32 | Self::CommonStartupFolder | Self::CommonTask => {
                "Machine"
            }
            Self::SystemTask => "System",
            Self::PackagedTask => "MSIX",
        }
    }

    pub const fn requires_admin(self) -> bool {
        matches!(
            self,
            Self::HklmRun
                | Self::HklmRun32
                | Self::CommonStartupFolder
                | Self::CommonTask
                | Self::SystemTask
        )
    }

    pub const fn can_delete(self) -> bool {
        !matches!(self, Self::SystemTask | Self::PackagedTask)
    }

    const fn is_registry(self) -> bool {
        matches!(self, Self::HkcuRun | Self::HklmRun | Self::HklmRun32)
    }

    const fn is_task(self) -> bool {
        matches!(self, Self::UserTask | Self::CommonTask | Self::SystemTask)
    }
}

/// Discovered Windows Startup program entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupAppEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub target_path: Option<String>,
    pub target_exists: bool,
    pub publisher: Option<String>,
    pub description: Option<String>,
    pub location: StartupLocation,
    pub location_detail: String,
    pub enabled: bool,
    pub is_hidden: bool,
    pub is_protected: bool,
}

impl StartupAppEntry {
    pub const fn requires_admin(&self) -> bool {
        self.location.requires_admin()
    }

    pub const fn can_delete(&self) -> bool {
        self.location.can_delete() && !self.is_protected
    }

    /// Returns `true` when the entry's executable target is missing on disk and the entry can be
    /// safely removed without touching protected OS or MSIX registrations.
    pub const fn is_removable_missing(&self) -> bool {
        !self.target_exists && self.can_delete()
    }
}

/// Builds a 12-byte Windows `StartupApproved` binary payload (`0x02` = enabled, `0x03` = disabled).
pub fn encode_startup_approved_bytes(enabled: bool) -> [u8; 12] {
    let mut buf = [0u8; 12];
    buf[0] = if enabled { 0x02 } else { 0x03 };
    buf
}

/// Expands common Windows `%ENV%` placeholders inside startup commands safely.
pub fn expand_windows_env_vars(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%'
            && let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == '%')
        {
            let var_name: String = chars[i + 1..i + 1 + end_rel].iter().collect();
            if !var_name.is_empty()
                && !var_name.contains(char::is_whitespace)
                && let Ok(val) = std::env::var(&var_name)
            {
                out.push_str(&val);
                i += end_rel + 2;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Resolves an executable target path from a startup command line and reports whether it exists on disk.
pub fn resolve_startup_target_path(command: &str) -> (Option<String>, bool) {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return (None, false);
    }
    let expanded = expand_windows_env_vars(trimmed);
    let tokens = crate::registry::parse_windows_command_line(&expanded);
    let exe_candidate = tokens
        .as_ref()
        .map(|(exe, _)| exe.as_str())
        .unwrap_or(&expanded);
    let clean = exe_candidate.trim_matches('"').trim();
    if clean.is_empty() {
        return (None, false);
    }
    let candidate = Path::new(clean);
    if candidate.is_file() {
        return (Some(candidate.display().to_string()), true);
    }
    if candidate.is_absolute() {
        return (Some(candidate.display().to_string()), false);
    }
    // Check System32 / PATH bare executable names (e.g. `cmd.exe`, `onedrive.exe`)
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let joined = dir.join(clean);
            if joined.is_file() {
                return (Some(joined.display().to_string()), true);
            }
            if candidate.extension().is_none() {
                let with_exe = dir.join(format!("{clean}.exe"));
                if with_exe.is_file() {
                    return (Some(with_exe.display().to_string()), true);
                }
            }
        }
    }
    (Some(clean.to_string()), false)
}

#[cfg(windows)]
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const RUN_32_KEY_PATH: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const APPROVED_RUN_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
#[cfg(windows)]
const APPROVED_RUN32_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32";
#[cfg(windows)]
const APPROVED_FOLDER_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";
#[cfg(windows)]
const PACKAGED_STARTUP_ROOT: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

#[cfg(windows)]
struct ComScopeGuard(bool);

#[cfg(windows)]
impl ComScopeGuard {
    fn enter() -> Result<Self> {
        use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        // SAFETY: Initializes COM apartment for the calling thread when not already initialized.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self(true))
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self(false))
        } else {
            anyhow::bail!("COM initialization failed: {hr:?}");
        }
    }
}

#[cfg(windows)]
impl Drop for ComScopeGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Paired with matching CoInitializeEx(S_OK | S_FALSE) on the same thread.
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
fn startup_folder_path(common: bool) -> Option<PathBuf> {
    let var = if common { "ProgramData" } else { "APPDATA" };
    std::env::var(var)
        .ok()
        .map(|base| PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
}

/// Enumerates Windows auto-start entries across HKCU/HKLM (including WOW6432Node), Startup folders,
/// Task Scheduler logon/boot tasks (`TASK_ENUM_HIDDEN`), and MSIX Packaged StartupTasks.
#[cfg(windows)]
pub fn list_startup_apps() -> Vec<StartupAppEntry> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let mut items = Vec::new();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    collect_registry_run_entries(
        &hkcu,
        RUN_KEY_PATH,
        APPROVED_RUN_PATH,
        StartupLocation::HkcuRun,
        &mut items,
    );
    collect_registry_run_entries(
        &hklm,
        RUN_KEY_PATH,
        APPROVED_RUN_PATH,
        StartupLocation::HklmRun,
        &mut items,
    );
    collect_registry_run_entries(
        &hklm,
        RUN_32_KEY_PATH,
        APPROVED_RUN32_PATH,
        StartupLocation::HklmRun32,
        &mut items,
    );

    let hkcu_folder_approved = read_approved_map(&hkcu, APPROVED_FOLDER_PATH);
    let hklm_folder_approved = read_approved_map(&hklm, APPROVED_FOLDER_PATH);

    if let Some(dir) = startup_folder_path(false) {
        collect_folder_entries(
            &dir,
            StartupLocation::UserStartupFolder,
            &hkcu_folder_approved,
            &mut items,
        );
    }
    if let Some(dir) = startup_folder_path(true) {
        collect_folder_entries(
            &dir,
            StartupLocation::CommonStartupFolder,
            &hklm_folder_approved,
            &mut items,
        );
    }

    collect_scheduled_startup_tasks(&mut items);
    collect_packaged_startup_tasks(&hkcu, &mut items);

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
    run_subkey: &str,
    approved_subkey: &str,
    location: StartupLocation,
    out: &mut Vec<StartupAppEntry>,
) {
    use winreg::enums::KEY_READ;
    let approved = read_approved_map(root, approved_subkey);
    let Ok(run_key) = root.open_subkey_with_flags(run_subkey, KEY_READ) else {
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
        let (target_path, target_exists) = resolve_startup_target_path(&command);
        let id = format!("{}::{name}", location.display_label());
        out.push(StartupAppEntry {
            id,
            name: name.clone(),
            command,
            target_path,
            target_exists,
            publisher: None,
            description: None,
            location,
            location_detail: format!("{run_subkey}\\{name}"),
            enabled,
            is_hidden: !target_exists,
            is_protected: false,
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
        let command = path.display().to_string();
        let target_exists = path.exists();
        out.push(StartupAppEntry {
            id: format!("{}::{file_name}", location.display_label()),
            name,
            command: command.clone(),
            target_path: Some(command),
            target_exists,
            publisher: None,
            description: None,
            location,
            location_detail: dir.display().to_string(),
            enabled,
            is_hidden: file_name.starts_with('.'),
            is_protected: false,
        });
    }
}

#[cfg(windows)]
fn collect_scheduled_startup_tasks(out: &mut Vec<StartupAppEntry>) {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::System::TaskScheduler::{
        IExecAction, ITaskFolder, ITaskService, TASK_ENUM_HIDDEN, TASK_TRIGGER_BOOT,
        TASK_TRIGGER_LOGON, TaskScheduler,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::core::{BSTR, Interface, Result as WinResult};

    let Ok(_com) = ComScopeGuard::enter() else {
        return;
    };
    // SAFETY: TaskScheduler COM service instantiation & read-only enumeration on the initialized thread.
    unsafe {
        let Ok(service): WinResult<ITaskService> =
            CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)
        else {
            return;
        };
        let empty = VARIANT::default();
        if service.Connect(&empty, &empty, &empty, &empty).is_err() {
            return;
        }
        let Ok(root_folder) = service.GetFolder(&BSTR::from("\\")) else {
            return;
        };
        let mut stack: Vec<ITaskFolder> = vec![root_folder];
        let mut guard = 0usize;
        while let Some(folder) = stack.pop() {
            guard += 1;
            if guard > 512 {
                break;
            }
            if let Ok(subfolders) = folder.GetFolders(0)
                && let Ok(sub_count) = subfolders.Count()
            {
                for idx in 1..=sub_count {
                    let var = VARIANT::from(idx);
                    if let Ok(sub) = subfolders.get_Item(&var) {
                        stack.push(sub);
                    }
                }
            }

            let Ok(tasks) = folder.GetTasks(TASK_ENUM_HIDDEN.0) else {
                continue;
            };
            let Ok(task_count) = tasks.Count() else {
                continue;
            };
            for idx in 1..=task_count {
                let var = VARIANT::from(idx);
                let Ok(task) = tasks.get_Item(&var) else {
                    continue;
                };
                let Ok(full_path_bstr) = task.Path() else {
                    continue;
                };
                let task_path = full_path_bstr.display().to_string();
                let Ok(def) = task.Definition() else {
                    continue;
                };
                let Ok(triggers) = def.Triggers() else {
                    continue;
                };
                let mut trig_count = 0i32;
                if triggers.Count(&mut trig_count).is_err() {
                    continue;
                }
                let mut is_startup_trigger = false;
                for ti in 1..=trig_count {
                    if let Ok(tr) = triggers.get_Item(ti) {
                        let mut ttype = Default::default();
                        if tr.Type(&mut ttype).is_ok()
                            && (ttype == TASK_TRIGGER_LOGON || ttype == TASK_TRIGGER_BOOT)
                        {
                            is_startup_trigger = true;
                            break;
                        }
                    }
                }
                if !is_startup_trigger {
                    continue;
                }

                let mut cmd_parts = Vec::new();
                if let Ok(actions) = def.Actions() {
                    let mut act_count = 0i32;
                    if actions.Count(&mut act_count).is_ok() {
                        for ai in 1..=act_count {
                            if let Ok(action) = actions.get_Item(ai)
                                && let Ok(exec) = action.cast::<IExecAction>()
                            {
                                let mut p = BSTR::new();
                                let mut a = BSTR::new();
                                if exec.Path(&mut p).is_ok() {
                                    let p_str = p.display().to_string();
                                    if !p_str.is_empty() {
                                        let _ = exec.Arguments(&mut a);
                                        let arg_str = a.display().to_string();
                                        if arg_str.trim().is_empty() {
                                            cmd_parts.push(p_str);
                                        } else {
                                            cmd_parts.push(format!("{p_str} {arg_str}"));
                                        }
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
                let command = if cmd_parts.is_empty() {
                    task_path.clone()
                } else {
                    cmd_parts.join(" ")
                };

                let mut hidden_flag = false;
                if let Ok(settings) = def.Settings() {
                    let mut vb = Default::default();
                    if settings.Hidden(&mut vb).is_ok() {
                        hidden_flag = vb.as_bool();
                    }
                }

                let mut author = None;
                let mut description = None;
                if let Ok(reg_info) = def.RegistrationInfo() {
                    let mut auth_bstr = BSTR::new();
                    if reg_info.Author(&mut auth_bstr).is_ok() {
                        let s = auth_bstr.display().to_string();
                        if !s.trim().is_empty() {
                            author = Some(s.trim().to_string());
                        }
                    }
                    let mut desc_bstr = BSTR::new();
                    if reg_info.Description(&mut desc_bstr).is_ok() {
                        let s = desc_bstr.display().to_string();
                        if !s.trim().is_empty() {
                            description = Some(s.trim().to_string());
                        }
                    }
                }

                let mut is_machine_principal = false;
                if let Ok(principal) = def.Principal() {
                    let mut uid = BSTR::new();
                    if principal.UserId(&mut uid).is_ok() {
                        let up = uid.display().to_string().to_ascii_uppercase();
                        if up.contains("SYSTEM")
                            || up.contains("LOCAL SERVICE")
                            || up.contains("NETWORK SERVICE")
                            || up.contains("ADMINISTRATORS")
                        {
                            is_machine_principal = true;
                        }
                    }
                }

                let is_system_folder = task_path
                    .to_ascii_lowercase()
                    .starts_with("\\microsoft\\windows\\");
                let location = if is_system_folder {
                    StartupLocation::SystemTask
                } else if is_machine_principal {
                    StartupLocation::CommonTask
                } else {
                    StartupLocation::UserTask
                };

                let enabled = task.Enabled().map(|v| v.as_bool()).unwrap_or(true);
                let name = task_path
                    .rsplit('\\')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&task_path)
                    .to_string();
                let (target_path, target_exists) = resolve_startup_target_path(&command);
                out.push(StartupAppEntry {
                    id: format!("{}::{task_path}", location.display_label()),
                    name,
                    command,
                    target_path,
                    target_exists,
                    publisher: author,
                    description,
                    location,
                    location_detail: task_path,
                    enabled,
                    is_hidden: hidden_flag || is_system_folder || !target_exists,
                    is_protected: is_system_folder,
                });
            }
        }
    }
}

#[cfg(windows)]
fn collect_packaged_startup_tasks(hkcu: &winreg::RegKey, out: &mut Vec<StartupAppEntry>) {
    use winreg::enums::KEY_READ;
    let Ok(root) = hkcu.open_subkey_with_flags(PACKAGED_STARTUP_ROOT, KEY_READ) else {
        return;
    };
    for pfn in root.enum_keys().flatten() {
        let Ok(pkg_key) = root.open_subkey_with_flags(&pfn, KEY_READ) else {
            continue;
        };
        for task_id in pkg_key.enum_keys().flatten() {
            let Ok(task_key) = pkg_key.open_subkey_with_flags(&task_id, KEY_READ) else {
                continue;
            };
            let Ok(state_dword) = task_key.get_value::<u32, _>("State") else {
                continue;
            };
            let enabled = matches!(state_dword, 2 | 4);
            let policy_locked = matches!(state_dword, 3 | 4);
            let friendly_pkg = friendly_packaged_name(&pfn, &task_id);
            let rel_path = format!("{pfn}\\{task_id}");
            out.push(StartupAppEntry {
                id: format!(
                    "{}::{rel_path}",
                    StartupLocation::PackagedTask.display_label()
                ),
                name: friendly_pkg,
                command: format!("shell:AppsFolder\\{pfn}!{task_id}"),
                target_path: None,
                target_exists: true,
                publisher: extract_packaged_publisher(&pfn),
                description: Some(format!("MSIX StartupTask ({task_id})")),
                location: StartupLocation::PackagedTask,
                location_detail: rel_path,
                enabled,
                is_hidden: false,
                is_protected: policy_locked,
            });
        }
    }
}

fn friendly_packaged_name(pfn: &str, task_id: &str) -> String {
    let base = pfn.rsplit_once('_').map(|(a, _)| a).unwrap_or(pfn);
    let tail = base
        .rsplit('.')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(base);
    if task_id.eq_ignore_ascii_case("startupid") || task_id.eq_ignore_ascii_case("startup") {
        tail.to_string()
    } else {
        format!("{tail} ({task_id})")
    }
}

fn extract_packaged_publisher(pfn: &str) -> Option<String> {
    let base = pfn.rsplit_once('_').map(|(a, _)| a).unwrap_or(pfn);
    let prefix = base.split('.').next()?.trim();
    if prefix.is_empty() || prefix.len() > 40 {
        None
    } else {
        Some(prefix.to_string())
    }
}

/// Safely enables or disables a Windows Startup item without deleting its command registration.
#[cfg(windows)]
pub fn set_startup_app_enabled(entry: &StartupAppEntry, enabled: bool) -> Result<()> {
    if entry.is_protected || entry.location == StartupLocation::SystemTask {
        anyhow::bail!(
            "'{}' is a protected Windows system startup entry and cannot be modified.",
            entry.name
        );
    }
    if entry.location.is_task() {
        return set_scheduled_task_enabled(&entry.location_detail, enabled);
    }
    if entry.location == StartupLocation::PackagedTask {
        return set_packaged_startup_enabled(&entry.location_detail, &entry.name, enabled);
    }

    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_BINARY};
    use winreg::{RegKey, RegValue};

    let root = match entry.location {
        StartupLocation::HkcuRun | StartupLocation::UserStartupFolder => {
            RegKey::predef(HKEY_CURRENT_USER)
        }
        StartupLocation::HklmRun
        | StartupLocation::HklmRun32
        | StartupLocation::CommonStartupFolder => RegKey::predef(HKEY_LOCAL_MACHINE),
        StartupLocation::UserTask
        | StartupLocation::CommonTask
        | StartupLocation::SystemTask
        | StartupLocation::PackagedTask => unreachable!(),
    };
    let subkey_path = match entry.location {
        StartupLocation::HkcuRun | StartupLocation::HklmRun => APPROVED_RUN_PATH,
        StartupLocation::HklmRun32 => APPROVED_RUN32_PATH,
        StartupLocation::UserStartupFolder | StartupLocation::CommonStartupFolder => {
            APPROVED_FOLDER_PATH
        }
        _ => unreachable!(),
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
                format!("Updating '{}' requires Administrator elevation", entry.name)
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

#[cfg(windows)]
fn set_scheduled_task_enabled(task_path: &str, enabled: bool) -> Result<()> {
    use windows::Win32::Foundation::VARIANT_BOOL;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::System::TaskScheduler::{ITaskService, TaskScheduler};
    use windows::Win32::System::Variant::VARIANT;
    use windows::core::BSTR;

    let _com = ComScopeGuard::enter()?;
    let (folder_path, task_name) = split_task_folder_and_name(task_path);
    // SAFETY: TaskScheduler COM service lookup & SetEnabled call on connected task.
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)
            .context("Failed to connect to Windows Task Scheduler")?;
        let empty = VARIANT::default();
        service
            .Connect(&empty, &empty, &empty, &empty)
            .context("Failed to initialize Task Scheduler connection")?;
        let folder = service
            .GetFolder(&BSTR::from(folder_path))
            .with_context(|| format!("Scheduled Task folder '{folder_path}' not found"))?;
        let task = folder
            .GetTask(&BSTR::from(task_name))
            .with_context(|| format!("Scheduled Task '{task_path}' not found"))?;
        task.SetEnabled(VARIANT_BOOL::from(enabled))
            .with_context(|| format!("Could not update Scheduled Task '{task_name}'"))?;
    }
    Ok(())
}

#[cfg(windows)]
fn set_packaged_startup_enabled(rel_path: &str, name: &str, enabled: bool) -> Result<()> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let subkey = format!("{PACKAGED_STARTUP_ROOT}\\{rel_path}");
    let key = hkcu
        .open_subkey_with_flags(&subkey, KEY_READ | KEY_SET_VALUE)
        .with_context(|| format!("Failed to open packaged startup key for '{name}'"))?;
    let current = key.get_value::<u32, _>("State").unwrap_or(0);
    if matches!(current, 3 | 4) {
        anyhow::bail!(
            "'{name}' startup state is enforced by Windows policy and cannot be changed."
        );
    }
    let next_state: u32 = if enabled { 2 } else { 1 };
    key.set_value("State", &next_state)
        .with_context(|| format!("Failed to update packaged startup state for '{name}'"))?;
    Ok(())
}

/// Removes a Windows Startup registration (sending Startup folder shortcuts to the Recycle Bin).
/// Refuses deletion of `SystemTask` and `PackagedTask` entries to keep Windows stable.
#[cfg(windows)]
pub fn delete_startup_app_entry(entry: &StartupAppEntry) -> Result<()> {
    if !entry.can_delete() {
        anyhow::bail!(
            "'{}' is a protected Windows system or packaged startup task and cannot be removed.",
            entry.name
        );
    }
    match entry.location {
        StartupLocation::HkcuRun | StartupLocation::HklmRun | StartupLocation::HklmRun32 => {
            use winreg::RegKey;
            use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};

            let (root, run_subkey, approved_subkey) = match entry.location {
                StartupLocation::HkcuRun => (
                    RegKey::predef(HKEY_CURRENT_USER),
                    RUN_KEY_PATH,
                    APPROVED_RUN_PATH,
                ),
                StartupLocation::HklmRun => (
                    RegKey::predef(HKEY_LOCAL_MACHINE),
                    RUN_KEY_PATH,
                    APPROVED_RUN_PATH,
                ),
                StartupLocation::HklmRun32 => (
                    RegKey::predef(HKEY_LOCAL_MACHINE),
                    RUN_32_KEY_PATH,
                    APPROVED_RUN32_PATH,
                ),
                _ => unreachable!(),
            };
            let key = root
                .open_subkey_with_flags(run_subkey, KEY_SET_VALUE)
                .with_context(|| format!("Cannot open startup registry key '{run_subkey}'"))?;
            key.delete_value(&entry.name)
                .with_context(|| format!("Failed to delete startup value '{}'", entry.name))?;
            if let Ok(app_key) = root.open_subkey_with_flags(approved_subkey, KEY_SET_VALUE) {
                let _ = app_key.delete_value(&entry.name);
            }
            Ok(())
        }
        StartupLocation::UserStartupFolder | StartupLocation::CommonStartupFolder => {
            use winreg::RegKey;
            use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};

            let file_path = Path::new(&entry.command);
            if !file_path.is_file() {
                anyhow::bail!("Startup shortcut '{}' no longer exists.", entry.command);
            }
            let expected_folder =
                startup_folder_path(entry.location == StartupLocation::CommonStartupFolder)
                    .context("Could not resolve official Windows Startup folder")?;
            let folder_canon = std::fs::canonicalize(&expected_folder)
                .context("Could not resolve Startup folder")?;
            let file_canon = std::fs::canonicalize(file_path)
                .context("Could not resolve startup shortcut path")?;
            if file_canon.parent() != Some(folder_canon.as_path()) {
                anyhow::bail!("Refusing to delete file outside the Windows Startup folder.");
            }
            // SHFileOperationW does not support `\\?\` verbatim prefixes.
            let clean_str = file_canon.to_string_lossy();
            let recycle_target = clean_str
                .strip_prefix(r"\\?\")
                .map(PathBuf::from)
                .unwrap_or_else(|| file_canon.clone());
            move_file_to_recycle_bin(&recycle_target)?;

            let root = if entry.location == StartupLocation::UserStartupFolder {
                RegKey::predef(HKEY_CURRENT_USER)
            } else {
                RegKey::predef(HKEY_LOCAL_MACHINE)
            };
            if let Some(fname) = file_path.file_name().and_then(|s| s.to_str())
                && let Ok(app_key) =
                    root.open_subkey_with_flags(APPROVED_FOLDER_PATH, KEY_SET_VALUE)
            {
                let _ = app_key.delete_value(fname);
            }
            Ok(())
        }
        StartupLocation::UserTask | StartupLocation::CommonTask => {
            use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
            use windows::Win32::System::TaskScheduler::{ITaskService, TaskScheduler};
            use windows::Win32::System::Variant::VARIANT;
            use windows::core::BSTR;

            let _com = ComScopeGuard::enter()?;
            let (folder_path, task_name) = split_task_folder_and_name(&entry.location_detail);
            // SAFETY: TaskScheduler COM service delete operation on verified user/machine task path.
            unsafe {
                let service: ITaskService =
                    CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)
                        .context("Failed to connect to Windows Task Scheduler")?;
                let empty = VARIANT::default();
                service
                    .Connect(&empty, &empty, &empty, &empty)
                    .context("Failed to connect to Task Scheduler")?;
                let folder = service
                    .GetFolder(&BSTR::from(folder_path))
                    .with_context(|| format!("Scheduled Task folder '{folder_path}' not found"))?;
                folder
                    .DeleteTask(&BSTR::from(task_name), 0)
                    .with_context(|| format!("Failed to delete Scheduled Task '{task_name}'"))?;
            }
            Ok(())
        }
        StartupLocation::SystemTask | StartupLocation::PackagedTask => unreachable!(),
    }
}

#[cfg(not(windows))]
pub fn delete_startup_app_entry(_entry: &StartupAppEntry) -> Result<()> {
    anyhow::bail!("Windows Startup Apps Manager is only supported on Windows")
}

#[cfg(windows)]
fn move_file_to_recycle_bin(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW,
    };
    use windows::core::PCWSTR;

    let clean_path = altair_core::strip_verbatim_prefix(path);
    let mut wide: Vec<u16> = clean_path.as_os_str().encode_wide().collect();
    // Double null terminator required by SHFILEOPSTRUCTW.pFrom.
    wide.push(0);
    wide.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0) as u16,
        ..Default::default()
    };
    // SAFETY: `wide` stays valid and double-null-terminated across synchronous SHFileOperationW call.
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 || op.fAnyOperationsAborted.as_bool() {
        anyhow::bail!(
            "Failed to move startup item '{}' to Recycle Bin (code {rc})",
            path.display()
        );
    }
    Ok(())
}

fn split_task_folder_and_name(task_path: &str) -> (&str, &str) {
    let trimmed = task_path.trim();
    match trimmed.rsplit_once('\\') {
        Some(("", name)) => ("\\", name),
        Some((folder, name)) => (folder, name),
        None => ("\\", trimmed),
    }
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
        assert!(StartupLocation::HklmRun32.requires_admin());
        assert!(StartupLocation::CommonTask.requires_admin());
        assert!(!StartupLocation::HkcuRun.requires_admin());
        assert!(!StartupLocation::PackagedTask.can_delete());
        assert!(!StartupLocation::SystemTask.can_delete());
        assert!(StartupLocation::UserTask.can_delete());
    }

    #[test]
    fn split_task_path_extracts_folder_and_leaf_name() {
        assert_eq!(
            split_task_folder_and_name(r"\AltairUpdater"),
            ("\\", "AltairUpdater")
        );
        assert_eq!(
            split_task_folder_and_name(r"\Vendor\MyTool\Launch"),
            (r"\Vendor\MyTool", "Launch")
        );
    }
}
