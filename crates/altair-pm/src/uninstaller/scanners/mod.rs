pub mod fs_scanner;
pub mod program_files_orphans;
pub mod reg_scanner;
pub mod shortcut_startup;
pub mod tasks_services;

use crate::uninstaller::fingerprint::UninstallerKind;
use crate::uninstaller::safety::{
    ConfidenceRecord, ConfidenceScore, OwnershipGraph, normalize_path_str, normalize_registry_path,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Category grouping displayed in the Post-Uninstall Leftover Review Drawer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum JunkCategory {
    FilesAndFolders,
    InstallerCache,
    PrefetchAndWer,
    Registry,
    ShortcutsAndStartup,
    TasksAndServices,
}

impl JunkCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::FilesAndFolders => "Files & Folders",
            Self::InstallerCache => "Installer Caches",
            Self::PrefetchAndWer => "Prefetch & Crash Reports",
            Self::Registry => "Registry",
            Self::ShortcutsAndStartup => "Shortcuts & Startup",
            Self::TasksAndServices => "Tasks & Services",
        }
    }
}

/// Typed target descriptor so cleanup/elevation executes deterministically without shell strings.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JunkTarget {
    FileOrDir(PathBuf),
    RegistryKey(String),
    RegistryValue {
        key_path: String,
        value_name: String,
    },
    StartupItem {
        id: String,
        display_path: String,
    },
    ScheduledTask(String),
    WindowsService(String),
}

impl JunkTarget {
    /// Canonical deduplication key matching BCUninstaller's `JunkManager.RemoveDuplicates`.
    pub fn dedup_key(&self) -> String {
        match self {
            Self::FileOrDir(p) => format!("fs:{}", normalize_path_str(&p.to_string_lossy())),
            Self::RegistryKey(k) => format!("regk:{}", normalize_registry_path(k)),
            Self::RegistryValue {
                key_path,
                value_name,
            } => format!(
                "regv:{}\0{}",
                normalize_registry_path(key_path),
                value_name.to_ascii_lowercase()
            ),
            Self::StartupItem { id, .. } => format!("startup:{}", id.to_ascii_lowercase()),
            Self::ScheduledTask(t) => format!("task:{}", t.to_ascii_lowercase()),
            Self::WindowsService(s) => format!("svc:{}", s.to_ascii_lowercase()),
        }
    }

    pub fn display_path(&self) -> String {
        match self {
            Self::FileOrDir(p) => p.to_string_lossy().into_owned(),
            Self::RegistryKey(k) => k.clone(),
            Self::RegistryValue {
                key_path,
                value_name,
            } => format!(r"{key_path} -> {value_name}"),
            Self::StartupItem { display_path, .. } => display_path.clone(),
            Self::ScheduledTask(t) => format!(r"Task Scheduler: {t}"),
            Self::WindowsService(s) => format!(r"Service: {s}"),
        }
    }
}

/// Single leftover candidate returned by any scanner, with explainable confidence records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JunkItem {
    pub app_name: String,
    pub category: JunkCategory,
    pub target: JunkTarget,
    pub scanner_name: String,
    pub size_bytes: u64,
    pub size_incomplete: bool,
    pub requires_admin: bool,
    pub confidence: ConfidenceScore,
    pub selected: bool,
}

impl JunkItem {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app_name: impl Into<String>,
        category: JunkCategory,
        target: JunkTarget,
        scanner_name: impl Into<String>,
        size_bytes: u64,
        size_incomplete: bool,
        requires_admin: bool,
        records: Vec<ConfidenceRecord>,
        blocked: bool,
    ) -> Self {
        let confidence = ConfidenceScore::evaluate(records, blocked);
        let selected = !requires_admin && confidence.tier.default_checked();
        Self {
            app_name: app_name.into(),
            category,
            target,
            scanner_name: scanner_name.into(),
            size_bytes,
            size_incomplete,
            requires_admin,
            confidence,
            selected,
        }
    }

    pub const fn can_select(&self) -> bool {
        self.confidence.tier.can_select()
    }
}

/// Shared metadata snapshot passed into every deep leftover scanner for one uninstalled app.
#[derive(Debug, Clone)]
pub struct JunkScanContext {
    pub app_name: String,
    pub publisher: String,
    pub install_location: Option<PathBuf>,
    pub uninstaller_exe: Option<PathBuf>,
    pub uninstaller_kind: UninstallerKind,
    pub registry_key_path: Option<String>,
    pub bundle_provider_key: Option<String>,
    pub app_executables: Vec<String>,
    pub is_store_app: bool,
    pub no_remove: bool,
    pub ownership_graph: OwnershipGraph,
}

/// Deduplicates overlapping scanner hits on the same target and merges their confidence records,
/// matching BCUninstaller's `JunkManager.RemoveDuplicates`. Protected hits always remain blocked.
pub fn dedup_and_merge_junk_items(items: Vec<JunkItem>) -> Vec<JunkItem> {
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<JunkItem> = Vec::with_capacity(items.len());

    for item in items {
        let key = item.target.dedup_key();
        if let Some(&idx) = by_key.get(&key) {
            let existing = &mut out[idx];
            existing
                .confidence
                .merge_records(item.confidence.records, item.confidence.blocked);
            existing.size_bytes = existing.size_bytes.max(item.size_bytes);
            existing.size_incomplete |= item.size_incomplete;
            existing.requires_admin |= item.requires_admin;
            existing.selected =
                !existing.requires_admin && existing.confidence.tier.default_checked();
        } else {
            by_key.insert(key, out.len());
            out.push(item);
        }
    }

    out.sort_by(|a, b| {
        a.confidence
            .tier
            .cmp(&b.confidence.tier)
            .then_with(|| b.confidence.score.cmp(&a.confidence.score))
            .then_with(|| a.category.cmp(&b.category))
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
    });
    out
}

/// Runs all deep leftover scanners, merges duplicate hits, and enforces final safety filtering.
pub fn run_all_scanners(ctx: &JunkScanContext) -> Vec<JunkItem> {
    let mut found = Vec::new();
    found.extend(fs_scanner::scan_filesystem_leftovers(ctx));
    found.extend(reg_scanner::scan_registry_leftovers(ctx));
    found.extend(shortcut_startup::scan_shortcuts_and_startup(ctx));
    found.extend(tasks_services::scan_tasks_and_services(ctx));
    dedup_and_merge_junk_items(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uninstaller::safety::ConfidenceTier;

    #[test]
    fn dedups_overlapping_scanner_hits_and_combines_scores() {
        let p = PathBuf::from(r"C:\Users\Alice\AppData\Roaming\AcmeApp");
        let a = JunkItem::new(
            "AcmeApp",
            JunkCategory::FilesAndFolders,
            JunkTarget::FileOrDir(p.clone()),
            "fs_scanner",
            1024,
            false,
            false,
            vec![ConfidenceRecord::new(55, "Exact folder in AppData")],
            false,
        );
        let b = JunkItem::new(
            "AcmeApp",
            JunkCategory::FilesAndFolders,
            JunkTarget::FileOrDir(p),
            "install_location",
            2048,
            false,
            false,
            vec![ConfidenceRecord::new(35, "Matches InstallLocation")],
            false,
        );

        let merged = dedup_and_merge_junk_items(vec![a, b]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].confidence.score, 90);
        assert_eq!(merged[0].confidence.tier, ConfidenceTier::VeryGood);
        assert_eq!(merged[0].size_bytes, 2048);
        assert!(merged[0].selected);
    }
}
