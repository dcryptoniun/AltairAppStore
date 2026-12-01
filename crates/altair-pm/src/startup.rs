use std::path::Path;

const RUN_REG_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "AltairAppStore";

/// Builds the Windows startup command line for `HKCU\...\Run`.
pub fn build_run_command(exe_path: &Path, start_minimized: bool) -> String {
    let quoted = format!("\"{}\"", exe_path.display());
    if start_minimized {
        format!("{quoted} --minimized")
    } else {
        quoted
    }
}

/// Synchronizes Altair's auto-start entry in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
#[cfg(windows)]
pub fn sync_launch_at_login(enabled: bool, start_minimized: bool) -> anyhow::Result<()> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let exe = std::env::current_exe()?;
        let cmd = build_run_command(&exe, start_minimized);
        let (key, _) = hkcu.create_subkey(RUN_REG_PATH)?;
        key.set_value(RUN_VALUE_NAME, &cmd)?;
    } else if let Ok(key) = hkcu.open_subkey_with_flags(RUN_REG_PATH, KEY_READ | KEY_WRITE) {
        let _ = key.delete_value(RUN_VALUE_NAME);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn sync_launch_at_login(_enabled: bool, _start_minimized: bool) -> anyhow::Result<()> {
    Ok(())
}

/// Returns `true` if Altair currently has a registered Windows login startup entry.
#[cfg(windows)]
pub fn is_launch_at_login_registered() -> bool {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(RUN_REG_PATH, KEY_READ) else {
        return false;
    };
    key.get_value::<String, _>(RUN_VALUE_NAME).is_ok()
}

#[cfg(not(windows))]
pub fn is_launch_at_login_registered() -> bool {
    false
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
}
