use anyhow::Result;
use std::path::Path;

/// Validates that `program` refers to an allowlisted, absolute `.exe` path for `winget.exe`
/// or `choco.exe` inside a trusted Windows system/package directory (never `scoop`, never
/// arbitrary `pwsh`/`powershell`, never unqualified bare names vulnerable to `PATH` hijack).
pub fn validate_elevated_program(program: &str) -> Result<()> {
    let trimmed = program.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_control() || matches!(c, '&' | '|' | ';' | '<' | '>' | '`'))
    {
        anyhow::bail!("Invalid elevated program path");
    }
    if crate::uninstaller::safety::protected_paths::contains_parent_traversal(trimmed) {
        anyhow::bail!("Elevated program path must not contain '..'");
    }
    let path = Path::new(trimmed);
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "exe" {
        anyhow::bail!("Elevated program must have a .exe extension: '{trimmed}'");
    }
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let norm = crate::uninstaller::safety::protected_paths::normalize_path_str(trimmed);
    let is_abs_win = norm.len() >= 3
        && norm.as_bytes()[0].is_ascii_alphabetic()
        && norm.as_bytes()[1] == b':'
        && norm.as_bytes()[2] == b'\\';
    if !is_abs_win {
        anyhow::bail!("Elevated program must be an absolute path: '{trimmed}'");
    }
    if norm.split('\\').any(|seg| seg == "..") {
        anyhow::bail!("Elevated program path cannot contain traversal segments: '{trimmed}'");
    }
    let parent_name = norm
        .rsplit_once('\\')
        .and_then(|(parent, _)| parent.rsplit_once('\\').map(|(_, name)| name))
        .unwrap_or_default();
    let allowed = match stem.as_str() {
        "choco" => {
            norm.ends_with(r"\choco.exe")
                && (norm.contains(r"\programdata\chocolatey\")
                    || norm.contains(r"\program files\chocolatey\"))
        }
        "winget" => {
            norm.ends_with(r"\winget.exe")
                && (norm.ends_with(r"\microsoft\windowsapps\winget.exe")
                    || (norm
                        .contains(r"\program files\windowsapps\microsoft.desktopappinstaller_")
                        && parent_name.starts_with("microsoft.desktopappinstaller_"))
                    || (norm.contains(r"\microsoft\windowsapps\microsoft.desktopappinstaller_")
                        && parent_name.starts_with("microsoft.desktopappinstaller_")))
        }
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        anyhow::bail!("Program '{trimmed}' is not permitted for elevated execution")
    }
}

pub(super) fn validate_elevated_args(program: &str, args: &[String]) -> Result<()> {
    let stem = Path::new(program.trim())
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let Some(first) = args.first().map(|s| s.to_ascii_lowercase()) else {
        anyhow::bail!("Elevated command requires a subcommand");
    };
    let ok = match stem.as_str() {
        "winget" => matches!(
            first.as_str(),
            "install" | "upgrade" | "uninstall" | "source"
        ),
        "choco" => matches!(first.as_str(), "install" | "upgrade" | "uninstall"),
        _ => false,
    };
    if !ok {
        anyhow::bail!("Subcommand '{first}' is not permitted for elevated '{stem}'");
    }
    if args.iter().any(|a| a.contains('\0')) {
        anyhow::bail!("Elevated command argument contains NUL byte");
    }
    Ok(())
}

pub(super) fn is_symlink_or_reparse(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if (meta.file_attributes() & 0x0400) != 0 {
            return true;
        }
    }
    false
}
