use crate::cleanup::InstalledComponentRef;
use crate::uninstaller::safety::protected_paths::{normalize_path_str, normalize_registry_path};
use std::collections::HashSet;
use std::path::Path;

fn normalize_token(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Cross-reference graph of all *remaining* (non-selected) installed applications,
/// active running processes, and locked file paths. Used to guarantee Altair never
/// auto-deletes a folder or vendor key shared with another installed app.
#[derive(Debug, Clone, Default)]
pub struct OwnershipGraph {
    remaining_names: Vec<(String, String)>, // (display_name, normalized_token)
    remaining_publishers: Vec<(String, String)>, // (publisher, normalized_token)
    remaining_install_dirs: Vec<(String, String)>, // (display_name, normalized_path)
    running_tokens: HashSet<String>,
    locked_paths: Vec<String>,
}

impl OwnershipGraph {
    pub fn build(
        remaining_installed: &[InstalledComponentRef],
        running_processes: &[String],
        locked_paths: &[String],
    ) -> Self {
        let mut remaining_names = Vec::with_capacity(remaining_installed.len());
        let mut remaining_publishers = Vec::with_capacity(remaining_installed.len());
        let mut remaining_install_dirs = Vec::new();

        for app in remaining_installed {
            let name_tok = normalize_token(&app.name);
            if !name_tok.is_empty() {
                remaining_names.push((app.name.clone(), name_tok));
            }
            let pub_tok = normalize_token(&app.publisher);
            if pub_tok.len() >= 3 {
                remaining_publishers.push((app.publisher.clone(), pub_tok));
            }
            if let Some(loc) = app.install_location.as_deref() {
                let norm = normalize_path_str(loc);
                if !norm.is_empty() {
                    remaining_install_dirs.push((app.name.clone(), norm));
                }
            }
        }

        let running_tokens = running_processes
            .iter()
            .map(|p| {
                let stem = p
                    .strip_suffix(".exe")
                    .or_else(|| p.strip_suffix(".EXE"))
                    .unwrap_or(p);
                normalize_token(stem)
            })
            .filter(|t| t.len() >= 3)
            .collect();

        let locked_paths = locked_paths
            .iter()
            .map(|p| normalize_path_str(p))
            .filter(|p| !p.is_empty())
            .collect();

        Self {
            remaining_names,
            remaining_publishers,
            remaining_install_dirs,
            running_tokens,
            locked_paths,
        }
    }

    /// Returns the name of another installed app whose `InstallLocation` is identical to,
    /// an ancestor of, or a descendant of `candidate`.
    pub fn install_dir_conflict(&self, candidate: &Path) -> Option<&str> {
        let cand = normalize_path_str(&candidate.to_string_lossy());
        if cand.is_empty() {
            return None;
        }
        let cand_prefix = format!("{cand}\\");
        for (app_name, dir) in &self.remaining_install_dirs {
            let dir_prefix = format!("{dir}\\");
            if cand == *dir || cand.starts_with(&dir_prefix) || dir.starts_with(&cand_prefix) {
                return Some(app_name.as_str());
            }
        }
        None
    }

    /// Returns `true` if any locked file path (e.g. from Windows Restart Manager) overlaps `candidate`.
    pub fn has_locked_handle_conflict(&self, candidate: &Path) -> bool {
        let cand = normalize_path_str(&candidate.to_string_lossy());
        if cand.is_empty() {
            return false;
        }
        let cand_prefix = format!("{cand}\\");
        self.locked_paths.iter().any(|lp| {
            let lp_prefix = format!("{lp}\\");
            cand == *lp || lp.starts_with(&cand_prefix) || cand.starts_with(&lp_prefix)
        })
    }

    /// Returns `true` if `publisher` still has at least one remaining installed application.
    pub fn is_publisher_shared(&self, publisher: &str) -> bool {
        let pub_tok = normalize_token(publisher);
        if pub_tok.len() < 3 {
            return false;
        }
        self.remaining_publishers
            .iter()
            .any(|(_, p)| *p == pub_tok || (pub_tok.len() >= 4 && p.contains(&pub_tok)))
    }

    /// Returns remaining installed app names that share a name token with `item_name`.
    pub fn apps_matching_name(&self, item_name: &str) -> Vec<String> {
        let tok = normalize_token(item_name);
        if tok.len() < 3 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (display, app_tok) in &self.remaining_names {
            let exact = *app_tok == tok;
            let similar = app_tok.len() >= 4
                && tok.len() >= 4
                && (tok.contains(app_tok) || app_tok.contains(&tok));
            if (exact || similar) && !out.contains(display) {
                out.push(display.clone());
            }
        }
        out
    }

    /// Returns `true` if a currently running process matches `item_name`.
    pub fn matches_running_process(&self, item_name: &str) -> bool {
        let tok = normalize_token(item_name);
        if tok.len() < 3 {
            return false;
        }
        self.running_tokens.iter().any(|proc_tok| {
            *proc_tok == tok
                || (proc_tok.len() >= 4 && tok.len() >= 4 && tok.contains(proc_tok.as_str()))
        })
    }

    /// Returns `true` if `reg_path` is a top-level vendor key shared with another installed app
    /// (e.g. `HKCU\SOFTWARE\Adobe` when Photoshop is still installed).
    pub fn is_shared_vendor_registry_key(&self, reg_path: &str, publisher: &str) -> bool {
        if !self.is_publisher_shared(publisher) {
            return false;
        }
        let norm = normalize_registry_path(reg_path);
        let pub_tok = normalize_token(publisher);
        if let Some(last) = norm.rsplit('\\').next() {
            let last_tok = normalize_token(last);
            return !last_tok.is_empty() && last_tok == pub_tok;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_install_dir_overlap_shared_vendor_and_locks() {
        let remaining = vec![InstalledComponentRef {
            name: "Acme Editor".into(),
            publisher: "AcmeCorp".into(),
            install_location: Some(r"C:\Program Files\AcmeCorp\Editor".into()),
        }];
        let running = vec!["acmehelper.exe".into()];
        let locked = vec![r"C:\Users\Alice\AppData\Local\LockedApp\core.dll".into()];
        let graph = OwnershipGraph::build(&remaining, &running, &locked);

        // Exact, ancestor, and descendant all conflict!
        assert_eq!(
            graph.install_dir_conflict(Path::new(r"C:\Program Files\AcmeCorp\Editor")),
            Some("Acme Editor")
        );
        assert_eq!(
            graph.install_dir_conflict(Path::new(r"C:\Program Files\AcmeCorp")),
            Some("Acme Editor")
        );
        assert_eq!(
            graph.install_dir_conflict(Path::new(r"C:\Program Files\AcmeCorp\Editor\plugins")),
            Some("Acme Editor")
        );
        assert_eq!(
            graph.install_dir_conflict(Path::new(r"C:\Program Files\OtherApp")),
            None
        );

        assert!(graph.is_publisher_shared("AcmeCorp"));
        assert!(!graph.is_publisher_shared("SoloVendor"));
        assert!(graph.is_shared_vendor_registry_key(r"HKCU\SOFTWARE\AcmeCorp", "AcmeCorp"));
        assert!(!graph.is_shared_vendor_registry_key(r"HKCU\SOFTWARE\AcmeCorp\Reader", "AcmeCorp"));
        assert!(graph.matches_running_process("AcmeHelper"));
        assert!(
            graph.has_locked_handle_conflict(Path::new(r"C:\Users\Alice\AppData\Local\LockedApp"))
        );
    }
}
