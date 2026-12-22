use crate::uninstaller::safety::{ConfidenceRecord, normalize_path_str};
use crate::uninstaller::scanners::reg_scanner::path_is_inside_install_location;
use crate::uninstaller::scanners::{JunkCategory, JunkItem, JunkScanContext, JunkTarget};
use std::path::PathBuf;

/// Scans Windows Startup entries (reusing `crate::windows_startup`) and broken Desktop / Start Menu
/// `.lnk` shortcuts pointing strictly inside the uninstalled application's `InstallLocation`.
pub fn scan_shortcuts_and_startup(ctx: &JunkScanContext) -> Vec<JunkItem> {
    let mut out = Vec::new();
    let Some(loc) = ctx.install_location.as_ref() else {
        return out;
    };
    let loc_str = loc.to_string_lossy();

    // 1. Startup entries (Run, RunOnce, Startup folder, Scheduled Task, Services via windows_startup.rs)
    for entry in crate::windows_startup::list_startup_apps() {
        let target_matches = entry
            .target_path
            .as_deref()
            .is_some_and(|tp| path_is_inside_install_location(tp, &loc_str));
        let cmd_matches = entry
            .command
            .to_ascii_lowercase()
            .contains(&normalize_path_str(&loc_str));
        if target_matches || cmd_matches {
            out.push(JunkItem::new(
                &ctx.app_name,
                JunkCategory::ShortcutsAndStartup,
                JunkTarget::StartupItem {
                    id: entry.id.clone(),
                    display_path: format!("{} ({})", entry.name, entry.location.display_label()),
                },
                "startup_scanner",
                0,
                false,
                entry.location.requires_admin(),
                vec![ConfidenceRecord::new(
                    80,
                    "Startup entry points inside the uninstalled app's InstallLocation",
                )],
                entry.is_protected,
            ));
        }
    }

    // 2. Broken `.lnk` shortcuts on Desktop / Start Menu
    for lnk in scan_broken_shortcuts_for_location(loc) {
        out.push(JunkItem::new(
            &ctx.app_name,
            JunkCategory::ShortcutsAndStartup,
            JunkTarget::FileOrDir(lnk.clone()),
            "shortcut_scanner",
            std::fs::metadata(&lnk).map(|m| m.len()).unwrap_or(0),
            false,
            lnk.to_string_lossy()
                .to_ascii_lowercase()
                .contains("\\programdata\\")
                || lnk
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("\\users\\public\\"),
            vec![ConfidenceRecord::new(
                85,
                "Broken shortcut (.lnk) targeting deleted InstallLocation",
            )],
            false,
        ));
    }

    out
}

#[cfg(windows)]
fn scan_broken_shortcuts_for_location(install_loc: &std::path::Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(profile.trim());
        roots.push(p.join("Desktop"));
        roots.push(p.join("AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(pub_dir) = std::env::var("PUBLIC") {
        roots.push(PathBuf::from(pub_dir.trim()).join("Desktop"));
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        roots.push(PathBuf::from(pd.trim()).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }

    let loc_str = install_loc.to_string_lossy().into_owned();
    let mut matches = Vec::new();
    let mut stack = roots;
    let mut visited = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > 4096 {
                return matches;
            }
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                && let Some(target) = resolve_lnk_target_bytes(&path)
                && path_is_inside_install_location(&target, &loc_str)
            {
                matches.push(path);
            }
        }
    }
    matches
}

#[cfg(not(windows))]
fn scan_broken_shortcuts_for_location(_install_loc: &std::path::Path) -> Vec<PathBuf> {
    Vec::new()
}

/// Best-effort lightweight extraction of printable target path strings inside a `.lnk` file
/// (zero COM apartment assumptions, safe on background worker threads).
#[cfg(any(windows, test))]
fn resolve_lnk_target_bytes(path: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 76 {
        return None;
    }
    // Look for UTF-16LE or ASCII drive-letter path (`C:\...`) inside LinkInfo / StringData.
    let mut best: Option<String> = None;
    for w in bytes.windows(3) {
        if w[0].is_ascii_alphabetic() && w[1] == b':' && w[2] == b'\\' {
            // Find slice start relative to bytes
            let offset = (w.as_ptr() as usize) - (bytes.as_ptr() as usize);
            let mut s = String::new();
            for &b in &bytes[offset..] {
                if b == 0 || b < 0x20 || b == 0x7F {
                    break;
                }
                s.push(b as char);
                if s.len() > 260 {
                    break;
                }
            }
            if s.len() >= 6 {
                best = Some(s);
                break;
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_ascii_target_from_lnk_payload() {
        let tmp = std::env::temp_dir().join(format!("altair_lnk_test_{}.lnk", std::process::id()));
        let mut data = vec![0u8; 80];
        data.extend_from_slice(br"C:\Program Files\Acme\Acme.exe");
        data.push(0);
        std::fs::write(&tmp, &data).unwrap();
        assert_eq!(
            resolve_lnk_target_bytes(&tmp).as_deref(),
            Some(r"C:\Program Files\Acme\Acme.exe")
        );
        let _ = std::fs::remove_file(&tmp);
    }
}
