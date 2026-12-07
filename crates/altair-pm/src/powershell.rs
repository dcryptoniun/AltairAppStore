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

/// Locates an installed PowerShell 7 (`pwsh.exe`) binary without spawning subprocesses.
#[cfg(windows)]
pub fn find_pwsh7_path() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            candidates.push(dir.join("pwsh.exe"));
        }
    }
    if let Ok(pf) = std::env::var("ProgramFiles") {
        let base = PathBuf::from(pf).join("PowerShell");
        candidates.push(base.join("7").join("pwsh.exe"));
        candidates.push(base.join("7-preview").join("pwsh.exe"));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local)
                .join("Microsoft")
                .join("WindowsApps")
                .join("pwsh.exe"),
        );
    }

    candidates.into_iter().find(|p| p.is_file())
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
