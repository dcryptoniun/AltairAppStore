use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// A candidate leftover directory discovered after uninstalling an application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftoverEntry {
    pub path: PathBuf,
    pub size_bytes: u64,
}

const PROTECTED_DIR_NAMES: &[&str] = &[
    "microsoft",
    "windows",
    "packages",
    "temp",
    "com.dc.altair",
    "programs",
    "common files",
    "internet explorer",
];

/// Safely scans `%AppData%` and `%LocalAppData%` for leftover folders matching `app_name` or `publisher`.
pub fn scan_leftovers(app_name: &str, publisher: &str) -> Vec<LeftoverEntry> {
    let needles: Vec<String> = [app_name, publisher]
        .into_iter()
        .map(|s| {
            s.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .flat_map(|c| c.to_lowercase())
                .collect::<String>()
        })
        .filter(|s| s.len() >= 4)
        .collect();

    if needles.is_empty() {
        return Vec::new();
    }

    let mut roots = Vec::new();
    for env_key in ["APPDATA", "LOCALAPPDATA"] {
        if let Ok(val) = std::env::var(env_key) {
            roots.push(PathBuf::from(val));
        }
    }

    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().into_owned();
            let lower = dir_name.to_ascii_lowercase();
            if PROTECTED_DIR_NAMES.contains(&lower.as_str()) {
                continue;
            }
            let norm: String = lower
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            if needles.iter().any(|n| norm == *n || norm.contains(n)) && seen.insert(path.clone()) {
                let size_bytes = dir_size_limited(&path, 512);
                found.push(LeftoverEntry { path, size_bytes });
            }
        }
    }
    found
}

fn dir_size_limited(dir: &Path, max_files: usize) -> u64 {
    let mut total = 0u64;
    let mut visited = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > max_files {
                return total;
            }
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(meta) = entry.metadata() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}
