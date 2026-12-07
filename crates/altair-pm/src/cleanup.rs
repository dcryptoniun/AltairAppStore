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

/// A candidate leftover directory discovered after uninstalling an application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftoverEntry {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub size_incomplete: bool,
    pub confidence: LeftoverConfidence,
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

fn appdata_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for env_key in ["APPDATA", "LOCALAPPDATA"] {
        if let Ok(val) = std::env::var(env_key)
            && !val.trim().is_empty()
        {
            roots.push(PathBuf::from(val));
        }
    }
    roots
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

/// Safely scans `%AppData%` and `%LocalAppData%` for leftover candidate folders matching `app_name` or `publisher`.
pub fn scan_leftovers(app_name: &str, publisher: &str) -> Vec<LeftoverEntry> {
    scan_leftovers_in_roots(app_name, publisher, &appdata_roots())
}

/// Testable root-scoped leftover scanner skipping symlinks, NTFS junctions, protected names, and traversal overflows.
pub fn scan_leftovers_in_roots(
    app_name: &str,
    publisher: &str,
    roots: &[PathBuf],
) -> Vec<LeftoverEntry> {
    let needles: Vec<String> = [app_name, publisher]
        .into_iter()
        .map(normalize_name_token)
        .filter(|s| s.len() >= 4)
        .collect();

    if needles.is_empty() {
        return Vec::new();
    }

    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for root in roots {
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
            let Ok(validated) = validate_candidate_within_roots(&path, roots) else {
                continue;
            };
            let dir_name = entry.file_name().to_string_lossy().into_owned();
            let norm = normalize_name_token(&dir_name);
            if norm.is_empty() {
                continue;
            }

            let confidence = if needles.contains(&norm) {
                Some(LeftoverConfidence::Exact)
            } else if needles.iter().any(|n| norm.contains(n)) {
                Some(LeftoverConfidence::Candidate)
            } else {
                None
            };

            if let Some(conf) = confidence
                && seen.insert(validated.clone())
            {
                let (size_bytes, size_incomplete) = dir_size_limited(
                    &validated,
                    MAX_SCAN_FILES,
                    MAX_SCAN_DEPTH,
                    MAX_SCAN_DURATION,
                );
                found.push(LeftoverEntry {
                    path: validated,
                    size_bytes,
                    size_incomplete,
                    confidence: conf,
                });
            }
        }
    }

    found.sort_by_key(|e| match e.confidence {
        LeftoverConfidence::Exact => 0,
        LeftoverConfidence::Candidate => 1,
    });
    found
}

fn dir_size_limited(
    dir: &Path,
    max_files: usize,
    max_depth: usize,
    max_elapsed: Duration,
) -> (u64, bool) {
    let mut total = 0u64;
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
                return (total, true);
            }
            let Ok(entry) = entry else {
                incomplete = true;
                continue;
            };
            visited += 1;
            if visited > max_files {
                return (total, true);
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
                total = total.saturating_add(meta.len());
            }
        }
    }
    (total, incomplete)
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
}
