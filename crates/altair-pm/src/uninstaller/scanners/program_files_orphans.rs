use crate::uninstaller::safety::{
    ConfidenceRecord, ConfidenceScore, OwnershipGraph, is_generic_token, is_protected_path,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// An orphaned or empty folder discovered inside `Program Files` / `Program Files (x86)`
/// (matching BCUninstaller's `ProgramFilesOrphans.cs` heuristics).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanProgramDir {
    pub path: PathBuf,
    pub is_empty: bool,
    pub contains_executables: bool,
    pub file_count: usize,
    pub total_bytes: u64,
    pub depth: usize,
    pub confidence: ConfidenceScore,
}

/// Scans `roots` (typically `Program Files` and `Program Files (x86)`) for empty or unreferenced
/// folders not owned by any currently installed application.
pub fn scan_program_files_orphans(
    roots: &[PathBuf],
    graph: &OwnershipGraph,
) -> Vec<OrphanProgramDir> {
    let mut out = Vec::new();
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        scan_dir_level(root, 0, graph, &mut out);
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.confidence.score));
    out
}

fn scan_dir_level(
    parent: &Path,
    level: usize,
    graph: &OwnershipGraph,
    out: &mut Vec<OrphanProgramDir>,
) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if (meta.file_attributes() & 0x0400) != 0 {
                continue;
            }
        }
        if is_protected_path(&path) {
            continue;
        }
        if graph.install_dir_conflict(&path).is_some() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().into_owned();
        let (file_count, total_bytes, has_exe, has_immediate_files, has_subdirs) =
            summarize_folder(&path);
        let is_empty = file_count == 0 && !has_subdirs;

        let mut records = Vec::new();
        if is_empty {
            records.push(ConfidenceRecord::new(
                65,
                "Completely empty Program Files folder",
            ));
        } else if has_exe {
            records.push(ConfidenceRecord::new(
                -40,
                "Contains executable files — may belong to an unregistered portable app",
            ));
        } else {
            records.push(ConfidenceRecord::new(
                15,
                "Contains non-executable files only",
            ));
        }

        if !has_subdirs {
            records.push(ConfidenceRecord::new(15, "Folder has no subdirectories"));
        }
        if file_count > 100 {
            records.push(ConfidenceRecord::new(-20, "Contains more than 100 files"));
        }
        if level > 0 {
            records.push(ConfidenceRecord::new(
                -(level as i32) * 10,
                format!("Nested folder depth penalty (level {level})"),
            ));
        }
        if is_generic_token(&name) {
            records.push(ConfidenceRecord::new(
                -30,
                "Generic folder name — review before removing",
            ));
        }
        if graph.is_publisher_shared(&name) {
            records.push(ConfidenceRecord::new(
                -40,
                "Matches publisher of a still-installed application",
            ));
        }
        if !graph.apps_matching_name(&name).is_empty() {
            records.push(ConfidenceRecord::new(
                -40,
                "Name overlaps a still-installed application",
            ));
        }

        // If empty wrapper containing subfolders (no immediate files), inspect one level deeper.
        if !has_immediate_files && has_subdirs && level < 1 {
            scan_dir_level(&path, level + 1, graph, out);
        }

        let blocked = graph.has_locked_handle_conflict(&path);
        let confidence = ConfidenceScore::evaluate(records, blocked);
        out.push(OrphanProgramDir {
            path,
            is_empty,
            contains_executables: has_exe,
            file_count,
            total_bytes,
            depth: level,
            confidence,
        });
    }
}

fn summarize_folder(dir: &Path) -> (usize, u64, bool, bool, bool) {
    let mut file_count = 0usize;
    let mut total_bytes = 0u64;
    let mut has_exe = false;
    let mut has_immediate_files = false;
    let mut has_subdirs = false;
    let mut visited = 0usize;
    let mut stack = vec![(dir.to_path_buf(), 0usize)];

    while let Some((cur, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > 1024 {
                return (
                    file_count,
                    total_bytes,
                    has_exe,
                    has_immediate_files,
                    has_subdirs,
                );
            }
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if depth == 0 {
                    has_subdirs = true;
                }
                if depth < 4 {
                    stack.push((p, depth + 1));
                }
            } else {
                if depth == 0 {
                    has_immediate_files = true;
                }
                file_count += 1;
                total_bytes = total_bytes.saturating_add(meta.len());
                if p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    matches!(
                        e.to_ascii_lowercase().as_str(),
                        "exe" | "msi" | "dll" | "bat" | "cmd"
                    )
                }) {
                    has_exe = true;
                }
            }
        }
    }
    (
        file_count,
        total_bytes,
        has_exe,
        has_immediate_files,
        has_subdirs,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleanup::InstalledComponentRef;
    use crate::uninstaller::safety::ConfidenceTier;

    #[test]
    fn distinguishes_empty_vs_exe_containing_and_active_program_dirs() {
        let base =
            std::env::temp_dir().join(format!("altair_pf_orphans_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let empty = base.join("OldEmptyApp");
        let with_exe = base.join("PortableTool");
        let active = base.join("InstalledApp");
        for d in [&empty, &with_exe, &active] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(with_exe.join("tool.exe"), b"MZ").unwrap();

        let graph = OwnershipGraph::build(
            &[InstalledComponentRef {
                name: "InstalledApp".into(),
                publisher: "Vendor".into(),
                install_location: Some(active.to_string_lossy().into_owned()),
            }],
            &[],
            &[],
        );

        let found = scan_program_files_orphans(std::slice::from_ref(&base), &graph);
        assert!(!found.iter().any(|o| o.path == active));
        let empty_hit = found.iter().find(|o| o.path == empty).unwrap();
        assert!(empty_hit.is_empty);
        assert_eq!(empty_hit.confidence.tier, ConfidenceTier::VeryGood);
        let exe_hit = found.iter().find(|o| o.path == with_exe).unwrap();
        assert!(exe_hit.contains_executables);
        assert_eq!(exe_hit.confidence.tier, ConfidenceTier::Bad);

        let _ = std::fs::remove_dir_all(&base);
    }
}
