use std::path::{Path, PathBuf};

use crate::ProviderError;

/// Strips any Windows verbatim prefix (`\\?\` / `\\?\UNC\`) and trailing directory separators
/// for reliable case-insensitive `PATH` directory matching.
fn normalize_path_dir(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    let without_prefix = if let Some(unc) = trimmed.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(rest) = trimmed.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        trimmed.to_string()
    };
    let unslashed = without_prefix.trim_end_matches(['\\', '/']);
    if unslashed.len() == 2 && unslashed.as_bytes()[1] == b':' {
        format!("{unslashed}\\")
    } else {
        unslashed.to_ascii_lowercase()
    }
}

/// Returns `true` when `path_env` (semicolon-delimited Windows `PATH`) already contains `dir`.
pub fn path_contains_dir(path_env: &str, dir: &Path) -> bool {
    let target = normalize_path_dir(&dir.to_string_lossy());
    if target.is_empty() {
        return false;
    }
    path_env
        .split(';')
        .map(normalize_path_dir)
        .any(|entry| !entry.is_empty() && entry == target)
}

/// Appends `dir` cleanly to a semicolon-delimited Windows `PATH` string if not already present.
pub fn append_dir_to_path(path_env: &str, dir: &Path) -> String {
    if path_contains_dir(path_env, dir) {
        return path_env.to_string();
    }
    let dir_str = dir.to_string_lossy().trim_matches('"').to_string();
    let trimmed = path_env.trim();
    if trimmed.is_empty() {
        dir_str
    } else if trimmed.ends_with(';') {
        format!("{trimmed}{dir_str}")
    } else {
        format!("{trimmed};{dir_str}")
    }
}

/// Removes all occurrences matching `dir` cleanly from a semicolon-delimited Windows `PATH` string.
pub fn remove_dir_from_path(path_env: &str, dir: &Path) -> String {
    let target = normalize_path_dir(&dir.to_string_lossy());
    let kept: Vec<&str> = path_env
        .split(';')
        .map(str::trim)
        .filter(|segment| !segment.is_empty() && normalize_path_dir(segment) != target)
        .collect();
    kept.join(";")
}

/// Returns the folder containing the currently running executable, stripped of `\\?\` prefixes.
pub fn current_exe_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let parent = exe.parent()?;
    let raw = parent.to_string_lossy();
    let clean = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.into_owned()
    };
    Some(PathBuf::from(clean))
}

#[cfg(windows)]
fn decode_reg_path_value(raw: &winreg::RegValue) -> String {
    let words: Vec<u16> = raw
        .bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&chunk| u16::from_le_bytes(chunk))
        .take_while(|&ch| ch != 0)
        .collect();
    String::from_utf16_lossy(&words)
}

#[cfg(windows)]
fn encode_reg_path_value(value: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity((value.len() + 1) * 2);
    for unit in value.encode_utf16().chain(std::iter::once(0u16)) {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

#[cfg(windows)]
fn broadcast_environment_change() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };
    use windows::core::w;

    // SAFETY: Standard Windows notification informing Explorer and newly spawned shells of HKCU\Environment changes.
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("Environment").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
    }
}

#[cfg(windows)]
fn read_hkcu_user_path() -> String {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(env_key) = hkcu.open_subkey_with_flags("Environment", KEY_READ) else {
        return String::new();
    };
    match env_key.get_raw_value("Path") {
        Ok(raw) => decode_reg_path_value(&raw),
        Err(_) => String::new(),
    }
}

#[cfg(windows)]
fn write_hkcu_user_path(new_path: &str) -> Result<(), ProviderError> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ};
    use winreg::{RegKey, RegValue};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (env_key, _) = hkcu
        .create_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)
        .map_err(|e| ProviderError::CommandFailed {
            program: "windows-registry".into(),
            code: None,
            summary: format!("Failed to open HKCU\\Environment: {e}"),
            detail: e.to_string(),
        })?;

    if new_path.trim().is_empty() {
        let _ = env_key.delete_value("Path");
    } else {
        let val = RegValue {
            vtype: REG_EXPAND_SZ,
            bytes: encode_reg_path_value(new_path).into(),
        };
        env_key
            .set_raw_value("Path", &val)
            .map_err(|e| ProviderError::CommandFailed {
                program: "windows-registry".into(),
                code: None,
                summary: format!("Failed to update HKCU\\Environment\\Path: {e}"),
                detail: e.to_string(),
            })?;
    }
    Ok(())
}

/// Returns `true` when the current executable folder is present in Windows `HKCU\Environment\Path`
/// (or system `PATH` for MSI/Admin installs).
#[cfg(windows)]
pub fn is_cli_in_user_path() -> bool {
    let Some(dir) = current_exe_dir() else {
        return false;
    };
    if path_contains_dir(&read_hkcu_user_path(), &dir) {
        return true;
    }
    if let Ok(sys_path) = std::env::var("PATH") {
        return path_contains_dir(&sys_path, &dir);
    }
    false
}

#[cfg(not(windows))]
pub fn is_cli_in_user_path() -> bool {
    false
}

/// Adds the current Altair executable folder to `HKCU\Environment\Path`, registers `App Paths`,
/// and broadcasts `WM_SETTINGCHANGE` so newly opened terminals recognize `altair-cli` and `altair.exe`.
#[cfg(windows)]
pub fn register_cli_in_user_path() -> Result<PathBuf, ProviderError> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let exe_dir = current_exe_dir().ok_or_else(|| {
        ProviderError::Unavailable("Could not determine Altair executable folder".into())
    })?;
    let current = read_hkcu_user_path();
    let updated = append_dir_to_path(&current, &exe_dir);
    write_hkcu_user_path(&updated)?;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let dir_str = exe_dir.to_string_lossy().to_string();
    for exe_name in ["altair.exe", "altair-cli.exe"] {
        let candidate = exe_dir.join(exe_name);
        if candidate.is_file() {
            let subkey = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{exe_name}");
            if let Ok((key, _)) = hkcu.create_subkey(&subkey) {
                let _ = key.set_value("", &candidate.to_string_lossy().to_string());
                let _ = key.set_value("Path", &dir_str);
            }
        }
    }

    broadcast_environment_change();
    Ok(exe_dir)
}

#[cfg(not(windows))]
pub fn register_cli_in_user_path() -> Result<PathBuf, ProviderError> {
    Err(ProviderError::Unsupported(
        "Windows PATH registration is only supported on Windows".into(),
    ))
}

/// Removes the current Altair executable folder from `HKCU\Environment\Path` and cleans `App Paths`.
#[cfg(windows)]
pub fn unregister_cli_from_user_path() -> Result<(), ProviderError> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let exe_dir = current_exe_dir().ok_or_else(|| {
        ProviderError::Unavailable("Could not determine Altair executable folder".into())
    })?;
    let current = read_hkcu_user_path();
    let updated = remove_dir_from_path(&current, &exe_dir);
    write_hkcu_user_path(&updated)?;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for exe_name in ["altair.exe", "altair-cli.exe"] {
        let subkey = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{exe_name}");
        let _ = hkcu.delete_subkey_all(&subkey);
    }

    broadcast_environment_change();
    Ok(())
}

#[cfg(not(windows))]
pub fn unregister_cli_from_user_path() -> Result<(), ProviderError> {
    Err(ProviderError::Unsupported(
        "Windows PATH registration is only supported on Windows".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_append_and_remove_preserves_other_entries_and_case_insensitive_dedup() {
        let dir = Path::new(r"C:\Users\Alex\AppData\Local\Programs\Altair App Store");
        let base = r"%SystemRoot%\system32;C:\Program Files\PowerShell\7;";
        let added = append_dir_to_path(base, dir);
        assert_eq!(
            added,
            r"%SystemRoot%\system32;C:\Program Files\PowerShell\7;C:\Users\Alex\AppData\Local\Programs\Altair App Store"
        );
        assert!(path_contains_dir(
            &added,
            Path::new(r"\\?\c:\users\alex\appdata\local\programs\altair app store\")
        ));
        assert_eq!(
            append_dir_to_path(
                &added,
                Path::new(r"c:\users\alex\appdata\local\programs\altair app store\")
            ),
            added
        );

        let removed = remove_dir_from_path(&added, dir);
        assert_eq!(
            removed,
            r"%SystemRoot%\system32;C:\Program Files\PowerShell\7"
        );
        assert!(!path_contains_dir(&removed, dir));
    }
}
