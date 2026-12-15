use anyhow::{Context, Result, anyhow};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

const MAX_SCAN_FILES: usize = 1024;
const MAX_SCAN_DEPTH: usize = 10;
const MAX_SCAN_DURATION: Duration = Duration::from_millis(250);

/// Confidence tier of a detected leftover folder match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftoverConfidence {
    Exact,
    Candidate,
}

impl LeftoverConfidence {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Exact => "Exact match",
            Self::Candidate => "Candidate",
        }
    }
}

/// Safety classification guiding whether a leftover folder should be pre-selected for removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftoverSafety {
    /// Exact uninstalled-app folder in user-writable AppData with no detected conflicts.
    SafeToRemove,
    /// Partial/publisher match or potentially shared with other still-installed apps.
    SharedCaution,
    /// Located in machine-wide ProgramData — surfaced read-only for manual File Explorer review.
    NeedsAdmin,
    /// Matches a running process or still-installed app directory — never deleted automatically.
    SkippedInUse,
}

impl LeftoverSafety {
    pub const fn label(self) -> &'static str {
        match self {
            Self::SafeToRemove => "Safe to Remove",
            Self::SharedCaution => "Caution / Shared",
            Self::NeedsAdmin => "Needs Admin (Manual)",
            Self::SkippedInUse => "In Use — Skipped",
        }
    }

    pub const fn sort_rank(self) -> u8 {
        match self {
            Self::SafeToRemove => 0,
            Self::SharedCaution => 1,
            Self::SkippedInUse => 2,
            Self::NeedsAdmin => 3,
        }
    }
}

/// Minimal metadata about another still-installed application used to avoid removing shared folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledComponentRef {
    pub name: String,
    pub publisher: String,
    pub install_location: Option<String>,
}

/// Internal specification for a scanned root directory.
#[derive(Debug, Clone)]
pub struct LeftoverScanRoot {
    pub path: PathBuf,
    pub label: String,
    pub read_only_admin: bool,
}

/// A candidate leftover directory discovered after uninstalling an application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftoverEntry {
    pub path: PathBuf,
    pub root_label: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub size_incomplete: bool,
    pub confidence: LeftoverConfidence,
    pub safety: LeftoverSafety,
    pub reason: String,
    pub shared_with: Vec<String>,
    pub selected: bool,
}

impl LeftoverEntry {
    /// Returns whether the user is allowed to toggle selection for deletion in Altair.
    pub const fn can_select(&self) -> bool {
        matches!(
            self.safety,
            LeftoverSafety::SafeToRemove | LeftoverSafety::SharedCaution
        )
    }

    /// Returns whether this entry should actually be removed when the user confirms cleanup.
    pub const fn can_delete(&self) -> bool {
        self.selected && self.can_select()
    }
}

const PROTECTED_DIR_NAMES: &[&str] = &[
    "microsoft",
    "windows",
    "packages",
    "temp",
    "com.dc.altair",
    "com.dc.altairdev",
    "programs",
    "common files",
    "internet explorer",
    "application data",
    "history",
];

fn normalize_name_token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Strips Windows `\\?\` and `\\?\UNC\` verbatim prefixes so `starts_with` containment checks
/// work uniformly across `std::fs::canonicalize` outputs and environment variable paths.
pub fn normalize_verbatim_path(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{unc}"));
    }
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        return PathBuf::from(stripped);
    }
    path.to_path_buf()
}

fn is_reparse_or_symlink(meta: &std::fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

fn user_writable_appdata_roots() -> Vec<LeftoverScanRoot> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    if let Ok(val) = std::env::var("APPDATA")
        && !val.trim().is_empty()
    {
        let p = PathBuf::from(val.trim());
        if seen.insert(p.clone()) {
            roots.push(LeftoverScanRoot {
                path: p,
                label: "AppData\\Roaming".to_string(),
                read_only_admin: false,
            });
        }
    }
    if let Ok(val) = std::env::var("LOCALAPPDATA")
        && !val.trim().is_empty()
    {
        let local = PathBuf::from(val.trim());
        if seen.insert(local.clone()) {
            roots.push(LeftoverScanRoot {
                path: local.clone(),
                label: "AppData\\Local".to_string(),
                read_only_admin: false,
            });
        }
        if let Some(appdata_dir) = local.parent() {
            let local_low = appdata_dir.join("LocalLow");
            if local_low.is_dir() && seen.insert(local_low.clone()) {
                roots.push(LeftoverScanRoot {
                    path: local_low,
                    label: "AppData\\LocalLow".to_string(),
                    read_only_admin: false,
                });
            }
        }
    }
    roots
}

fn default_scan_roots() -> Vec<LeftoverScanRoot> {
    let mut roots = user_writable_appdata_roots();
    if let Ok(pd) = std::env::var("ProgramData").or_else(|_| std::env::var("PROGRAMDATA"))
        && !pd.trim().is_empty()
    {
        let p = PathBuf::from(pd.trim());
        if !roots.iter().any(|r| r.path == p) {
            roots.push(LeftoverScanRoot {
                path: p,
                label: "ProgramData (Read-Only)".to_string(),
                read_only_admin: true,
            });
        }
    }
    roots
}

fn appdata_roots() -> Vec<PathBuf> {
    user_writable_appdata_roots()
        .into_iter()
        .map(|r| r.path)
        .collect()
}

/// Validates that `candidate` is an existing real directory (not a symlink or Windows reparse point),
/// is not a protected directory name, and lies strictly inside one of `allowed_roots` after `\\?\` normalization.
pub fn validate_candidate_within_roots(
    candidate: &Path,
    allowed_roots: &[PathBuf],
) -> Result<PathBuf> {
    let meta = std::fs::symlink_metadata(candidate)
        .with_context(|| format!("Candidate path unavailable: {}", candidate.display()))?;
    if is_reparse_or_symlink(&meta) {
        return Err(anyhow!(
            "Refusing to access symlink/reparse point: {}",
            candidate.display()
        ));
    }
    if !meta.file_type().is_dir() {
        return Err(anyhow!(
            "Candidate is not a regular directory: {}",
            candidate.display()
        ));
    }

    let basename = candidate
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if basename.is_empty() || PROTECTED_DIR_NAMES.contains(&basename.as_str()) {
        return Err(anyhow!(
            "Refusing protected directory: {}",
            candidate.display()
        ));
    }

    let canon_cand = normalize_verbatim_path(
        &std::fs::canonicalize(candidate)
            .with_context(|| format!("Failed to canonicalize {}", candidate.display()))?,
    );
    let inside_root = allowed_roots.iter().any(|root| {
        std::fs::canonicalize(root)
            .map(|r| normalize_verbatim_path(&r))
            .is_ok_and(|norm_root| canon_cand != norm_root && canon_cand.starts_with(&norm_root))
    });
    if !inside_root {
        return Err(anyhow!(
            "Candidate escapes approved AppData roots: {}",
            canon_cand.display()
        ));
    }

    Ok(canon_cand)
}

/// Re-validates a previously scanned leftover candidate directly against `%APPDATA%` / `%LOCALAPPDATA%`
/// (rejecting symlinks, NTFS junctions, protected directories, and root escapes) before removing it.
pub fn revalidate_and_remove_leftover(candidate: &Path) -> Result<()> {
    let roots = appdata_roots();
    let validated = validate_candidate_within_roots(candidate, &roots)?;
    std::fs::remove_dir_all(&validated)
        .with_context(|| format!("Failed to remove {}", validated.display()))?;
    Ok(())
}

/// Safely scans `%AppData%`, `%LocalAppData%`, `%LocalAppData%Low`, and read-only `%ProgramData%`
/// for leftover candidate folders matching `app_name` or `publisher`.
pub fn scan_leftovers(app_name: &str, publisher: &str) -> Vec<LeftoverEntry> {
    scan_leftovers_with_context(app_name, publisher, &[], &[])
}

/// Context-aware leftover scanner that cross-checks remaining still-installed apps, active
/// install locations, and running process names so shared or in-use folders are never pre-selected.
pub fn scan_leftovers_with_context(
    app_name: &str,
    publisher: &str,
    remaining_installed: &[InstalledComponentRef],
    running_processes: &[String],
) -> Vec<LeftoverEntry> {
    scan_leftovers_in_root_specs(
        app_name,
        publisher,
        &default_scan_roots(),
        remaining_installed,
        running_processes,
    )
}

/// Testable root-scoped leftover scanner skipping symlinks, NTFS junctions, protected names, and traversal overflows.
pub fn scan_leftovers_in_roots(
    app_name: &str,
    publisher: &str,
    roots: &[PathBuf],
) -> Vec<LeftoverEntry> {
    let specs: Vec<LeftoverScanRoot> = roots
        .iter()
        .map(|r| LeftoverScanRoot {
            path: r.clone(),
            label: r
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("AppData")
                .to_string(),
            read_only_admin: false,
        })
        .collect();
    scan_leftovers_in_root_specs(app_name, publisher, &specs, &[], &[])
}

/// Full-featured root-scoped scanner supporting safety classification & cross-app checks.
pub fn scan_leftovers_in_root_specs(
    app_name: &str,
    publisher: &str,
    root_specs: &[LeftoverScanRoot],
    remaining_installed: &[InstalledComponentRef],
    running_processes: &[String],
) -> Vec<LeftoverEntry> {
    let app_token = normalize_name_token(app_name);
    let pub_token = normalize_name_token(publisher);
    if app_token.len() < 3 && pub_token.len() < 4 {
        return Vec::new();
    }

    let allowed_paths: Vec<PathBuf> = root_specs.iter().map(|r| r.path.clone()).collect();
    let norm_processes: Vec<String> = running_processes
        .iter()
        .map(|p| {
            let trimmed = p
                .strip_suffix(".exe")
                .or_else(|| p.strip_suffix(".EXE"))
                .unwrap_or(p);
            normalize_name_token(trimmed)
        })
        .filter(|t| t.len() >= 3)
        .collect();

    let norm_installed: Vec<(&str, String, String, Option<PathBuf>)> = remaining_installed
        .iter()
        .map(|inst| {
            let loc = inst
                .install_location
                .as_deref()
                .and_then(|raw| std::fs::canonicalize(raw).ok())
                .map(|p| normalize_verbatim_path(&p));
            (
                inst.name.as_str(),
                normalize_name_token(&inst.name),
                normalize_name_token(&inst.publisher),
                loc,
            )
        })
        .collect();

    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for spec in root_specs {
        let root = &spec.path;
        let Ok(root_meta) = std::fs::symlink_metadata(root) else {
            continue;
        };
        if is_reparse_or_symlink(&root_meta) || !root_meta.file_type().is_dir() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(validated) = validate_candidate_within_roots(&path, &allowed_paths) else {
                continue;
            };
            let dir_name = entry.file_name().to_string_lossy().into_owned();
            let norm = normalize_name_token(&dir_name);
            if norm.is_empty() {
                continue;
            }

            let exact_app = app_token.len() >= 3 && norm == app_token;
            let exact_pub = pub_token.len() >= 4 && norm == pub_token && pub_token != app_token;
            let cand_app = app_token.len() >= 4 && norm.contains(&app_token) && norm != app_token;
            let cand_pub = pub_token.len() >= 4 && norm.contains(&pub_token) && norm != pub_token;

            if !(exact_app || exact_pub || cand_app || cand_pub) {
                continue;
            }
            let confidence = if exact_app || exact_pub {
                LeftoverConfidence::Exact
            } else {
                LeftoverConfidence::Candidate
            };

            if !seen.insert(validated.clone()) {
                continue;
            }

            let mut shared_with: Vec<String> = Vec::new();
            let mut active_install_conflict: Option<String> = None;
            for (inst_display, inst_name_tok, inst_pub_tok, inst_loc) in &norm_installed {
                if let Some(loc) = inst_loc
                    && (validated == *loc
                        || validated.starts_with(loc)
                        || loc.starts_with(&validated))
                {
                    active_install_conflict = Some((*inst_display).to_string());
                }
                let shares_name = !inst_name_tok.is_empty()
                    && (norm == *inst_name_tok
                        || (inst_name_tok.len() >= 4
                            && norm.len() >= 4
                            && (norm.contains(inst_name_tok) || inst_name_tok.contains(&norm))));
                let shares_publisher_root = (exact_pub || cand_pub)
                    && !inst_pub_tok.is_empty()
                    && *inst_pub_tok == pub_token;
                if (shares_name || shares_publisher_root)
                    && !shared_with.iter().any(|existing| existing == inst_display)
                {
                    shared_with.push((*inst_display).to_string());
                }
            }

            let matching_proc = norm_processes.iter().find(|proc_tok| {
                **proc_tok == norm
                    || (proc_tok.len() >= 4 && norm.len() >= 4 && norm.contains(proc_tok.as_str()))
            });

            let (size_bytes, file_count, size_incomplete) = dir_size_limited(
                &validated,
                MAX_SCAN_FILES,
                MAX_SCAN_DEPTH,
                MAX_SCAN_DURATION,
            );

            let (safety, selected, reason) = if spec.read_only_admin {
                let extra = if !shared_with.is_empty() {
                    format!(
                        " Also overlaps with installed app(s): {}.",
                        shared_with.join(", ")
                    )
                } else {
                    String::new()
                };
                (
                    LeftoverSafety::NeedsAdmin,
                    false,
                    format!(
                        "Machine-wide ProgramData folder — read-only scan. Open in File Explorer to inspect or remove manually.{extra}"
                    ),
                )
            } else if let Some(active_app) = active_install_conflict {
                (
                    LeftoverSafety::SkippedInUse,
                    false,
                    format!(
                        "Points to an active install directory used by \"{active_app}\" — skipped."
                    ),
                )
            } else if matching_proc.is_some() {
                (
                    LeftoverSafety::SkippedInUse,
                    false,
                    "A matching application process is currently running — close it before removing.".to_string(),
                )
            } else if !shared_with.is_empty() {
                let preview = if shared_with.len() <= 3 {
                    shared_with.join(", ")
                } else {
                    format!(
                        "{} (+{} more)",
                        shared_with[..2].join(", "),
                        shared_with.len() - 2
                    )
                };
                (
                    LeftoverSafety::SharedCaution,
                    false,
                    format!(
                        "May be shared with still-installed app(s): {preview}. Unchecked by default."
                    ),
                )
            } else if exact_app {
                (
                    LeftoverSafety::SafeToRemove,
                    true,
                    format!(
                        "Exact {app_name} folder in {}; no running process or remaining app uses it.",
                        spec.label
                    ),
                )
            } else if exact_pub {
                (
                    LeftoverSafety::SharedCaution,
                    false,
                    "Publisher-level folder — may hold shared settings or caches for other tools. Review before selecting.".to_string(),
                )
            } else {
                (
                    LeftoverSafety::SharedCaution,
                    false,
                    "Partial folder-name match — inspect contents in File Explorer before removing.".to_string(),
                )
            };

            found.push(LeftoverEntry {
                path: validated,
                root_label: spec.label.clone(),
                size_bytes,
                file_count,
                size_incomplete,
                confidence,
                safety,
                reason,
                shared_with,
                selected,
            });
        }
    }

    found.sort_by(|a, b| {
        a.safety
            .sort_rank()
            .cmp(&b.safety.sort_rank())
            .then_with(|| {
                let ca = match a.confidence {
                    LeftoverConfidence::Exact => 0u8,
                    LeftoverConfidence::Candidate => 1u8,
                };
                let cb = match b.confidence {
                    LeftoverConfidence::Exact => 0u8,
                    LeftoverConfidence::Candidate => 1u8,
                };
                ca.cmp(&cb)
            })
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
    });
    found
}

fn dir_size_limited(
    dir: &Path,
    max_files: usize,
    max_depth: usize,
    max_elapsed: Duration,
) -> (u64, usize, bool) {
    let mut total = 0u64;
    let mut file_count = 0usize;
    let mut visited = 0usize;
    let mut incomplete = false;
    let started = Instant::now();
    let mut stack = vec![(dir.to_path_buf(), 0usize)];

    while let Some((current, depth)) = stack.pop() {
        if started.elapsed() >= max_elapsed {
            incomplete = true;
            break;
        }
        let Ok(entries) = std::fs::read_dir(&current) else {
            incomplete = true;
            continue;
        };
        for entry in entries {
            if started.elapsed() >= max_elapsed {
                return (total, file_count, true);
            }
            let Ok(entry) = entry else {
                incomplete = true;
                continue;
            };
            visited += 1;
            if visited > max_files {
                return (total, file_count, true);
            }
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                incomplete = true;
                continue;
            };
            if is_reparse_or_symlink(&meta) {
                incomplete = true;
                continue;
            }
            if meta.file_type().is_dir() {
                if depth < max_depth {
                    stack.push((path, depth + 1));
                } else {
                    incomplete = true;
                }
            } else {
                file_count = file_count.saturating_add(1);
                total = total.saturating_add(meta.len());
            }
        }
    }
    (total, file_count, incomplete)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_windows_verbatim_prefixes() {
        assert_eq!(
            normalize_verbatim_path(Path::new(r"\\?\C:\Users\Test\AppData\Local\Foo")),
            PathBuf::from(r"C:\Users\Test\AppData\Local\Foo")
        );
        assert_eq!(
            normalize_verbatim_path(Path::new(r"\\?\UNC\server\share\dir")),
            PathBuf::from(r"\\server\share\dir")
        );
    }

    #[test]
    fn separates_exact_vs_candidate_matches_and_skips_protected_dirs() {
        let base = std::env::temp_dir().join(format!("altair_cleanup_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let exact = base.join("DemoApp");
        let cand = base.join("DemoAppCacheHelper");
        let protected = base.join("Microsoft");
        std::fs::create_dir_all(&exact).unwrap();
        std::fs::create_dir_all(&cand).unwrap();
        std::fs::create_dir_all(&protected).unwrap();
        std::fs::write(exact.join("data.bin"), b"12345").unwrap();

        let entries = scan_leftovers_in_roots("DemoApp", "Vendor", std::slice::from_ref(&base));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].confidence, LeftoverConfidence::Exact);
        assert_eq!(entries[0].size_bytes, 5);
        assert!(!entries[0].size_incomplete);
        assert_eq!(entries[1].confidence, LeftoverConfidence::Candidate);
        assert!(!entries.iter().any(|e| e.path.ends_with("Microsoft")));

        // Outside-root escapes must fail revalidation.
        let outside = std::env::temp_dir();
        assert!(validate_candidate_within_roots(&outside, std::slice::from_ref(&base)).is_err());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn skips_windows_junction_reparse_points() {
        use std::os::windows::process::CommandExt;
        let base =
            std::env::temp_dir().join(format!("altair_junction_test_{}", std::process::id()));
        let outside_target =
            std::env::temp_dir().join(format!("altair_outside_target_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&outside_target);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&outside_target).unwrap();
        std::fs::write(outside_target.join("secret.txt"), b"do not touch").unwrap();

        let junction = base.join("MyLinkedApp");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&outside_target)
            .creation_flags(0x0800_0000)
            .status()
            .unwrap();
        assert!(status.success());

        let found = scan_leftovers_in_roots("MyLinkedApp", "Pub", std::slice::from_ref(&base));
        assert!(found.is_empty());
        assert!(validate_candidate_within_roots(&junction, std::slice::from_ref(&base)).is_err());

        let _ = std::fs::remove_dir(&junction);
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&outside_target);
    }

    #[test]
    fn classifies_safe_shared_in_use_and_programdata_leftovers() {
        let raw_base =
            std::env::temp_dir().join(format!("altair_cleanup_safety_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raw_base);
        std::fs::create_dir_all(&raw_base).unwrap();
        // Expand Windows 8.3 short names (e.g. RUNNER~1 -> runneradmin) so path assertions
        // match canonicalized LeftoverEntry paths on CI runners.
        let base = normalize_verbatim_path(&std::fs::canonicalize(&raw_base).unwrap());
        let user_root = base.join("AppDataRoaming");
        let program_data = base.join("ProgramData");
        let app_dir = user_root.join("AcmeReader");
        let shared_pub_dir = user_root.join("AcmeSuite");
        let running_dir = user_root.join("AcmeReaderHelper");
        let admin_dir = program_data.join("AcmeReader");

        for d in [&app_dir, &shared_pub_dir, &running_dir, &admin_dir] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(app_dir.join("prefs.json"), b"{}").unwrap();

        let root_specs = vec![
            LeftoverScanRoot {
                path: user_root.clone(),
                label: "AppData\\Roaming".to_string(),
                read_only_admin: false,
            },
            LeftoverScanRoot {
                path: program_data.clone(),
                label: "ProgramData (Read-Only)".to_string(),
                read_only_admin: true,
            },
        ];
        let remaining = vec![InstalledComponentRef {
            name: "Acme Editor".to_string(),
            publisher: "AcmeSuite".to_string(),
            install_location: None,
        }];
        let running = vec!["AcmeReaderHelper.exe".to_string()];

        let found = scan_leftovers_in_root_specs(
            "AcmeReader",
            "AcmeSuite",
            &root_specs,
            &remaining,
            &running,
        );

        let safe = found.iter().find(|e| e.path == app_dir).unwrap();
        assert_eq!(safe.safety, LeftoverSafety::SafeToRemove);
        assert!(safe.selected);
        assert!(safe.can_delete());
        assert_eq!(safe.file_count, 1);

        let shared = found.iter().find(|e| e.path == shared_pub_dir).unwrap();
        assert_eq!(shared.safety, LeftoverSafety::SharedCaution);
        assert!(!shared.selected);
        assert!(!shared.can_delete());
        assert!(shared.shared_with.iter().any(|s| s == "Acme Editor"));

        let in_use = found.iter().find(|e| e.path == running_dir).unwrap();
        assert_eq!(in_use.safety, LeftoverSafety::SkippedInUse);
        assert!(!in_use.selected);
        assert!(!in_use.can_select());

        let admin = found.iter().find(|e| e.path == admin_dir).unwrap();
        assert_eq!(admin.safety, LeftoverSafety::NeedsAdmin);
        assert!(!admin.selected);
        assert!(!admin.can_select());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn revalidation_rejects_post_scan_junction_swap_before_delete() {
        use std::os::windows::process::CommandExt;

        let base = std::env::temp_dir().join(format!("altair_toctou_test_{}", std::process::id()));
        let victim =
            std::env::temp_dir().join(format!("altair_toctou_victim_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&victim);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&victim).unwrap();
        std::fs::write(victim.join("keep.txt"), b"important").unwrap();

        let dir = base.join("DemoApp");
        std::fs::create_dir_all(&dir).unwrap();
        let scanned = scan_leftovers_in_roots("DemoApp", "Vendor", std::slice::from_ref(&base));
        assert_eq!(scanned.len(), 1);

        // Simulate TOCTOU replacement of scanned dir with a junction before deletion.
        std::fs::remove_dir_all(&dir).unwrap();
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&dir)
            .arg(&victim)
            .creation_flags(0x0800_0000)
            .status()
            .unwrap();
        assert!(status.success());

        assert!(
            validate_candidate_within_roots(&scanned[0].path, std::slice::from_ref(&base)).is_err()
        );
        assert!(victim.join("keep.txt").exists());

        let _ = std::fs::remove_dir(&dir);
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&victim);
    }
}
