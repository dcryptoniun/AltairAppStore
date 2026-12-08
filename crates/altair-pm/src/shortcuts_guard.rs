use std::collections::HashSet;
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
            if visited_dirs > 400 {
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

fn desktop_shortcut_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        dirs.push(PathBuf::from(profile).join("Desktop"));
    }
    if let Ok(public_dir) = std::env::var("PUBLIC") {
        dirs.push(PathBuf::from(public_dir).join("Desktop"));
    }
    dirs
}

fn start_menu_shortcut_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        dirs.push(
            PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Ok(prog_data) = std::env::var("ProgramData") {
        dirs.push(
            PathBuf::from(prog_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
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
    let mut removed = Vec::new();
    if skip_desktop {
        let after = collect_shortcut_files(&desktop_shortcut_dirs());
        for path in diff_new_shortcuts(&before.desktop_files, &after) {
            if remove_shortcut_file(&path) {
                removed.push(path);
            }
        }
    }
    if skip_start_menu {
        let after = collect_shortcut_files(&start_menu_shortcut_dirs());
        for path in diff_new_shortcuts(&before.start_menu_files, &after) {
            if remove_shortcut_file(&path) {
                removed.push(path);
            }
        }
    }
    removed
}

fn remove_shortcut_file(path: &Path) -> bool {
    std::fs::remove_file(path).is_ok()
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
}
