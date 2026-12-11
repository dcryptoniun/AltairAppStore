use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Snapshot of existing `.lnk` / `.url` shortcuts taken right before installing or updating an app.
#[derive(Debug, Clone, Default)]
pub struct ShortcutSnapshot {
    pub desktop_files: HashSet<PathBuf>,
    pub start_menu_files: HashSet<PathBuf>,
}

fn collect_shortcut_files(roots: &[PathBuf]) -> HashSet<PathBuf> {
    let mut found = HashSet::new();
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        let mut stack = vec![root.clone()];
        let mut visited_dirs = 0usize;
        while let Some(dir) = stack.pop() {
            visited_dirs += 1;
            if visited_dirs > 1_000 {
                break;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                let Ok(meta) = std::fs::symlink_metadata(&p) else {
                    continue;
                };
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_dir() {
                    stack.push(p);
                } else if p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url"))
                {
                    found.insert(p);
                }
            }
        }
    }
    found
}

fn process_env_map() -> HashMap<String, String> {
    std::env::vars()
        .map(|(k, v)| (k.to_ascii_uppercase(), v))
        .collect()
}

fn push_unique_dir(dirs: &mut Vec<PathBuf>, seen: &mut HashSet<String>, candidate: PathBuf) {
    let norm = candidate
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_ascii_lowercase();
    if !norm.is_empty() && seen.insert(norm) {
        dirs.push(candidate);
    }
}

#[cfg(windows)]
fn read_user_shell_folder_dir(
    hive: winreg::HKEY,
    value_name: &str,
    env: &HashMap<String, String>,
) -> Option<PathBuf> {
    use winreg::RegKey;
    let key = RegKey::predef(hive)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders")
        .ok()?;
    let raw: String = key.get_value(value_name).ok()?;
    let expanded = crate::tool_paths::expand_env_vars_with_map(raw.trim(), env);
    (!expanded.is_empty() && !expanded.contains('%')).then(|| PathBuf::from(expanded))
}

#[cfg(not(windows))]
fn read_user_shell_folder_dir(
    _hive: usize,
    _value_name: &str,
    _env: &HashMap<String, String>,
) -> Option<PathBuf> {
    None
}

fn desktop_shortcut_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();
    let env = process_env_map();

    #[cfg(windows)]
    {
        if let Some(p) =
            read_user_shell_folder_dir(winreg::enums::HKEY_CURRENT_USER, "Desktop", &env)
        {
            push_unique_dir(&mut dirs, &mut seen, p);
        }
        if let Some(p) =
            read_user_shell_folder_dir(winreg::enums::HKEY_LOCAL_MACHINE, "Common Desktop", &env)
        {
            push_unique_dir(&mut dirs, &mut seen, p);
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        push_unique_dir(&mut dirs, &mut seen, PathBuf::from(profile).join("Desktop"));
    }
    for od_key in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Ok(od) = std::env::var(od_key) {
            push_unique_dir(&mut dirs, &mut seen, PathBuf::from(od).join("Desktop"));
        }
    }
    if let Ok(public_dir) = std::env::var("PUBLIC") {
        push_unique_dir(
            &mut dirs,
            &mut seen,
            PathBuf::from(public_dir).join("Desktop"),
        );
    }
    dirs
}

fn start_menu_shortcut_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();
    let env = process_env_map();

    #[cfg(windows)]
    {
        for name in ["Start Menu", "Programs"] {
            if let Some(p) =
                read_user_shell_folder_dir(winreg::enums::HKEY_CURRENT_USER, name, &env)
            {
                push_unique_dir(&mut dirs, &mut seen, p);
            }
        }
        for name in ["Common Start Menu", "Common Programs"] {
            if let Some(p) =
                read_user_shell_folder_dir(winreg::enums::HKEY_LOCAL_MACHINE, name, &env)
            {
                push_unique_dir(&mut dirs, &mut seen, p);
            }
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        push_unique_dir(
            &mut dirs,
            &mut seen,
            PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu"),
        );
    }
    if let Ok(prog_data) = std::env::var("ProgramData") {
        push_unique_dir(
            &mut dirs,
            &mut seen,
            PathBuf::from(prog_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu"),
        );
    }
    dirs
}

/// Captures existing Desktop and Start Menu shortcuts before launching an installer.
pub fn capture_shortcut_snapshot() -> ShortcutSnapshot {
    ShortcutSnapshot {
        desktop_files: collect_shortcut_files(&desktop_shortcut_dirs()),
        start_menu_files: collect_shortcut_files(&start_menu_shortcut_dirs()),
    }
}

/// Computes newly added shortcut paths by diffing `after` against `before`.
pub fn diff_new_shortcuts(before: &HashSet<PathBuf>, after: &HashSet<PathBuf>) -> Vec<PathBuf> {
    let mut added: Vec<PathBuf> = after.difference(before).cloned().collect();
    added.sort();
    added
}

/// Removes only newly created Desktop or Start Menu shortcuts added after `before`.
pub fn prune_new_shortcuts(
    before: &ShortcutSnapshot,
    skip_desktop: bool,
    skip_start_menu: bool,
) -> Vec<PathBuf> {
    prune_new_shortcuts_in_roots(
        before,
        skip_desktop,
        skip_start_menu,
        &desktop_shortcut_dirs(),
        &start_menu_shortcut_dirs(),
    )
}

/// Removes newly created shortcuts inside explicit root directories (also unit-testable offline).
pub fn prune_new_shortcuts_in_roots(
    before: &ShortcutSnapshot,
    skip_desktop: bool,
    skip_start_menu: bool,
    desktop_roots: &[PathBuf],
    start_menu_roots: &[PathBuf],
) -> Vec<PathBuf> {
    let mut removed = Vec::new();
    if skip_desktop {
        let after = collect_shortcut_files(desktop_roots);
        for path in diff_new_shortcuts(&before.desktop_files, &after) {
            if remove_shortcut_file(&path) {
                removed.push(path);
            }
        }
    }
    if skip_start_menu {
        let after = collect_shortcut_files(start_menu_roots);
        for path in diff_new_shortcuts(&before.start_menu_files, &after) {
            if remove_shortcut_file(&path) {
                cleanup_empty_parent_dirs(&path, start_menu_roots);
                removed.push(path);
            }
        }
    }
    removed
}

fn remove_shortcut_file(path: &Path) -> bool {
    std::fs::remove_file(path).is_ok()
}

fn cleanup_empty_parent_dirs(removed_file: &Path, roots: &[PathBuf]) {
    let mut cur = removed_file.parent();
    while let Some(dir) = cur {
        if roots.iter().any(|r| r == dir) {
            break;
        }
        // Only remove folders strictly inside a Start Menu root when completely empty.
        if !roots.iter().any(|r| dir.starts_with(r)) {
            break;
        }
        if std::fs::remove_dir(dir).is_err() {
            break;
        }
        cur = dir.parent();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_only_returns_newly_added_shortcuts() {
        let before: HashSet<PathBuf> = [
            PathBuf::from(r"C:\Users\Alex\Desktop\Existing.lnk"),
            PathBuf::from(r"C:\Users\Alex\Desktop\Work.lnk"),
        ]
        .into_iter()
        .collect();
        let after: HashSet<PathBuf> = [
            PathBuf::from(r"C:\Users\Alex\Desktop\Existing.lnk"),
            PathBuf::from(r"C:\Users\Alex\Desktop\Work.lnk"),
            PathBuf::from(r"C:\Users\Alex\Desktop\NewApp.lnk"),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            diff_new_shortcuts(&before, &after),
            vec![PathBuf::from(r"C:\Users\Alex\Desktop\NewApp.lnk")]
        );
    }

    #[test]
    fn prune_removes_only_new_shortcuts_and_empty_start_menu_subfolders() {
        let tmp = std::env::temp_dir().join(format!("altair_shortcut_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let desk = tmp.join("Desktop");
        let start = tmp.join("StartMenu");
        let existing_sub = start.join("ExistingApp");
        let new_sub = start.join("Programs").join("NewVendor");
        std::fs::create_dir_all(&desk).unwrap();
        std::fs::create_dir_all(&existing_sub).unwrap();

        let existing_desk = desk.join("KeepMe.lnk");
        let existing_start = existing_sub.join("KeepStart.lnk");
        std::fs::write(&existing_desk, b"keep").unwrap();
        std::fs::write(&existing_start, b"keep").unwrap();

        let snap = ShortcutSnapshot {
            desktop_files: collect_shortcut_files(std::slice::from_ref(&desk)),
            start_menu_files: collect_shortcut_files(std::slice::from_ref(&start)),
        };

        std::fs::create_dir_all(&new_sub).unwrap();
        let added_desk = desk.join("Chrome.lnk");
        let added_start = new_sub.join("NewApp.lnk");
        let added_url = start.join("Programs").join("WebHelp.url");
        std::fs::write(&added_desk, b"new").unwrap();
        std::fs::write(&added_start, b"new").unwrap();
        std::fs::write(&added_url, b"[InternetShortcut]").unwrap();

        let removed = prune_new_shortcuts_in_roots(&snap, true, true, &[desk], &[start]);
        assert_eq!(removed.len(), 3);
        assert!(existing_desk.exists());
        assert!(existing_start.exists());
        assert!(!added_desk.exists());
        assert!(!added_start.exists());
        assert!(!added_url.exists());
        assert!(!new_sub.exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
