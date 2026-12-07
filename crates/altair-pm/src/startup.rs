use std::path::{Path, PathBuf};

const RUN_REG_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_RUN_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const RUN_VALUE_NAME: &str = if cfg!(debug_assertions) {
    "AltairAppStoreDev"
} else {
    "AltairAppStore"
};
/// Standard Windows 10/11 `StartupApproved` 12-byte enabled header (`0x02` = Enabled).
const ENABLED_STARTUP_APPROVED: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// Builds the Windows startup command line for `HKCU\...\Run`.
pub fn build_run_command(exe_path: &Path, start_minimized: bool) -> String {
    let quoted = format!("\"{}\"", exe_path.display());
    if start_minimized {
        format!("{quoted} --minimized")
    } else {
        quoted
    }
}

/// Returns `true` when raw `StartupApproved\Run` binary bytes allow automatic launch at sign-in.
/// Windows marks enabled entries with an even leading byte (`0x02` / `0x06`), and disabled entries
/// with an odd leading byte (`0x03` / `0x07`). Absent entries are enabled by default.
pub fn is_startup_approved_bytes_enabled(bytes: &[u8]) -> bool {
    bytes.first().is_none_or(|b| (b & 0x01) == 0)
}

/// Synchronizes Altair's auto-start entry in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
/// and clears any disabled flag in `Explorer\StartupApproved\Run`.
#[cfg(windows)]
pub fn sync_launch_at_login(enabled: bool, start_minimized: bool) -> anyhow::Result<()> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_BINARY};
    use winreg::{RegKey, RegValue};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let exe = std::env::current_exe()?;
        let cmd = build_run_command(&exe, start_minimized);
        let (run_key, _) = hkcu.create_subkey(RUN_REG_PATH)?;
        run_key.set_value(RUN_VALUE_NAME, &cmd)?;

        if let Ok((approved_key, _)) = hkcu.create_subkey(STARTUP_APPROVED_RUN_PATH) {
            let val = RegValue {
                vtype: REG_BINARY,
                bytes: std::borrow::Cow::Borrowed(&ENABLED_STARTUP_APPROVED),
            };
            let _ = approved_key.set_raw_value(RUN_VALUE_NAME, &val);
        }
    } else {
        if let Ok(run_key) = hkcu.open_subkey_with_flags(RUN_REG_PATH, KEY_READ | KEY_WRITE) {
            let _ = run_key.delete_value(RUN_VALUE_NAME);
        }
        if let Ok(approved_key) =
            hkcu.open_subkey_with_flags(STARTUP_APPROVED_RUN_PATH, KEY_READ | KEY_WRITE)
        {
            let _ = approved_key.delete_value(RUN_VALUE_NAME);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn sync_launch_at_login(_enabled: bool, _start_minimized: bool) -> anyhow::Result<()> {
    Ok(())
}

/// Returns `true` if Altair has an active (non-disabled) Windows login startup entry.
#[cfg(windows)]
pub fn is_launch_at_login_registered() -> bool {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(RUN_REG_PATH, KEY_READ) else {
        return false;
    };
    let Ok(cmd) = key.get_value::<String, _>(RUN_VALUE_NAME) else {
        return false;
    };
    if cmd.trim().is_empty() {
        return false;
    }

    if let Ok(approved_key) = hkcu.open_subkey_with_flags(STARTUP_APPROVED_RUN_PATH, KEY_READ)
        && let Ok(raw) = approved_key.get_raw_value(RUN_VALUE_NAME)
        && !is_startup_approved_bytes_enabled(&raw.bytes)
    {
        return false;
    }

    true
}

#[cfg(not(windows))]
pub fn is_launch_at_login_registered() -> bool {
    false
}

/// Returns `true` when the current process is running with Administrator privileges.
#[cfg(windows)]
pub fn is_running_elevated() -> bool {
    use windows::Win32::UI::Shell::IsUserAnAdmin;

    // SAFETY: Win32 query inspecting current process token group membership.
    unsafe { IsUserAnAdmin().as_bool() }
}

#[cfg(not(windows))]
pub fn is_running_elevated() -> bool {
    false
}

/// Spawns a new elevated (`runas`) Altair process opening visibly with `--open-window`.
#[cfg(windows)]
pub fn relaunch_as_admin() -> anyhow::Result<()> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    let exe = std::env::current_exe()?;
    let exe_wide: Vec<u16> = exe
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: Valid null-terminated UTF-16 executable path and static wide string verb/args.
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(exe_wide.as_ptr()),
            w!("--open-window --relaunch"),
            None,
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        anyhow::bail!("Elevation was cancelled or failed to launch.");
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn relaunch_as_admin() -> anyhow::Result<()> {
    anyhow::bail!("Administrator elevation is only supported on Windows")
}

/// Resolves and launches an installed Windows application from its install folder or Start Menu shortcut.
pub fn find_launch_target(install_location: Option<&str>, app_name: &str) -> Option<PathBuf> {
    let norm_app: String = app_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();

    if let Some(loc) = install_location
        && !loc.trim().is_empty()
    {
        let dir = Path::new(loc.trim().trim_matches('"'));
        if dir.is_file()
            && dir
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        {
            return Some(dir.to_path_buf());
        }
        if dir.is_dir()
            && let Some(found) = pick_best_exe_in_dir(dir, &norm_app)
        {
            return Some(found);
        }
    }

    for base in start_menu_roots() {
        if let Some(shortcut) = find_shortcut_recursive(&base, &norm_app, 3) {
            return Some(shortcut);
        }
    }
    None
}

fn pick_best_exe_in_dir(dir: &Path, norm_app: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut candidates: Vec<(u8, u64, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !ext.eq_ignore_ascii_case("exe") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let lower = stem.to_ascii_lowercase();
        if lower.contains("unins")
            || lower.contains("setup")
            || lower.contains("updater")
            || lower.contains("crashpad")
            || lower.contains("helper")
        {
            continue;
        }
        let norm_stem: String = lower
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        let priority = if !norm_app.is_empty() && norm_stem == norm_app {
            3
        } else if !norm_app.is_empty()
            && (norm_stem.contains(norm_app) || norm_app.contains(&norm_stem))
        {
            2
        } else {
            1
        };
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        candidates.push((priority, size, path));
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    candidates.into_iter().next().map(|(_, _, p)| p)
}

fn start_menu_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        roots.push(PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    roots
}

fn find_shortcut_recursive(dir: &Path, norm_app: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 || norm_app.is_empty() || !dir.is_dir() {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            subdirs.push(path);
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !ext.eq_ignore_ascii_case("lnk") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if stem.contains("uninstall") {
            continue;
        }
        let norm_stem: String = stem.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if norm_stem == norm_app || norm_stem.contains(norm_app) {
            return Some(path);
        }
    }
    for sub in subdirs {
        if let Some(found) = find_shortcut_recursive(&sub, norm_app, depth - 1) {
            return Some(found);
        }
    }
    None
}

/// Launches an installed Windows app (`.exe` or Start Menu `.lnk`).
#[cfg(windows)]
pub fn launch_installed_app(install_location: Option<&str>, app_name: &str) -> anyhow::Result<()> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    let target = find_launch_target(install_location, app_name).ok_or_else(|| {
        anyhow::anyhow!("Could not find an executable or Start Menu shortcut for {app_name}")
    })?;
    let target_wide: Vec<u16> = target
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: Null-terminated target path passed to Win32 ShellExecuteW.
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target_wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        anyhow::bail!("Windows could not launch {}", target.display());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn launch_installed_app(
    _install_location: Option<&str>,
    _app_name: &str,
) -> anyhow::Result<()> {
    anyhow::bail!("App launch is only supported on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn startup_command_quotes_path_and_adds_minimized_flag() {
        let path = PathBuf::from(r"C:\Program Files\Altair\altair.exe");
        assert_eq!(
            build_run_command(&path, false),
            r#""C:\Program Files\Altair\altair.exe""#
        );
        assert_eq!(
            build_run_command(&path, true),
            r#""C:\Program Files\Altair\altair.exe" --minimized"#
        );
    }

    #[test]
    fn startup_approved_binary_flags_parse_correctly() {
        assert!(is_startup_approved_bytes_enabled(&[]));
        assert!(is_startup_approved_bytes_enabled(&[
            0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]));
        assert!(is_startup_approved_bytes_enabled(&[
            0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]));
        assert!(!is_startup_approved_bytes_enabled(&[
            0x03, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]));
        assert!(!is_startup_approved_bytes_enabled(&[
            0x07, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]));
    }
}
