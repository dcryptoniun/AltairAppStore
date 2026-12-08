use std::path::{Path, PathBuf};

/// Checks whether a path points to PowerShell 7+ (`pwsh` / `pwsh.exe`).
pub fn is_pwsh7_executable(path: &Path) -> bool {
    path.file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|stem| stem.eq_ignore_ascii_case("pwsh"))
}

/// Resolves the preferred PowerShell executable on Windows.
///
/// When `prefer_pwsh7` is enabled, probes `pwsh.exe` on `PATH` and standard PowerShell 7
/// installation directories first, falling back seamlessly to built-in `powershell.exe` (5.1).
#[cfg(windows)]
pub fn resolve_powershell_exe(prefer_pwsh7: bool) -> String {
    if prefer_pwsh7 && let Some(found) = find_pwsh7_path() {
        return found.to_string_lossy().into_owned();
    }
    "powershell.exe".to_string()
}

#[cfg(not(windows))]
pub fn resolve_powershell_exe(prefer_pwsh7: bool) -> String {
    if prefer_pwsh7 {
        "pwsh".to_string()
    } else {
        "powershell".to_string()
    }
}

/// Locates an installed PowerShell 7 (`pwsh.exe`) binary honoring custom tool overrides,
/// fresh Windows Registry `PATH`, and standard installation folders.
#[cfg(windows)]
pub fn find_pwsh7_path() -> Option<PathBuf> {
    let custom = crate::tool_paths::get_tool_custom_paths();
    let env = crate::tool_paths::read_fresh_windows_env();
    crate::tool_paths::resolve_tool_candidates(
        crate::tool_paths::ToolId::PowerShell7,
        &custom,
        &env,
    )
    .into_iter()
    .next()
}

#[cfg(not(windows))]
pub fn find_pwsh7_path() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powershell_resolution_respects_preference_and_classifies_pwsh7() {
        assert!(is_pwsh7_executable(Path::new(
            r"C:\Program Files\PowerShell\7\pwsh.exe"
        )));
        assert!(!is_pwsh7_executable(Path::new(
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
        )));
        #[cfg(windows)]
        assert_eq!(resolve_powershell_exe(false), "powershell.exe");
    }
}
