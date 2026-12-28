//! Shared application path resolver unifying **Storage Footprint**, **Cleaner**,
//! and **Deep Uninstaller** ownership attribution rules.
//!
//! Guarantees:
//! - High-confidence matches only for totals (fuzzy matches go to `possibly_related`).
//! - Shared roots (`Program Files`, `Common Files`, `Microsoft`, `Google`, etc.) are never
//!   attributed to an individual app.
//! - Scoop's `current` junction is explicitly skipped in favor of `<version>` directories.
//! - Zero double-counting via parent-child canonical subtraction in `footprint.rs`.

use crate::cleaner::{CleanerEnv, is_symlink_or_reparse};
use crate::uninstaller::safety::protected_paths::{
    is_generic_token, is_protected_path, normalize_path_str,
};
use altair_core::{FootprintBucket, InstalledApp, PackageSourceKind};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Known rebuildable cache subdirectories discovered inside app data / install folders.
pub const KNOWN_CACHE_SUBDIRS: &[&str] = &[
    "cache",
    "code cache",
    "gpucache",
    "dawncache",
    "cacheddata",
    "crashpad",
    "shadercache",
    "logs",
    "cache2",
];

/// Shared vendor/root folders that must NEVER be attributed directly to a single app.
const SHARED_ROOT_BLOCKLIST: &[&str] = &[
    "microsoft",
    "google",
    "mozilla",
    "adobe",
    "apple",
    "intel",
    "nvidia",
    "amd",
    "common files",
    "program files",
    "program files (x86)",
    "windows",
    "windowsapps",
    "packages",
    "temp",
    "programs",
    "appdata",
    "local",
    "roaming",
    "locallow",
    "programdata",
];

/// Single candidate directory attributed to an installed app before sizing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAppPath {
    pub path: PathBuf,
    pub bucket: FootprintBucket,
    /// `"exact"` or `"matched"`.
    pub confidence: &'static str,
}

/// Complete resolved path set for one installed application.
#[derive(Debug, Clone, Default)]
pub struct AppPathResolution {
    pub candidates: Vec<ResolvedAppPath>,
    /// Fuzzy/ambiguous folders shown only under *"Possibly related"* — never counted in totals.
    pub possibly_related: Vec<PathBuf>,
}

impl AppPathResolution {
    /// Returns all unique high-confidence paths across all 3 buckets (reusable by Deep Uninstaller).
    pub fn all_attributed_paths(&self) -> Vec<PathBuf> {
        self.candidates.iter().map(|c| c.path.clone()).collect()
    }
}

/// Normalizes a name into compact ASCII lowercase alphanumeric tokens for safe exact matching.
pub fn normalize_match_key(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Returns `true` when `dir_name` names a shared root/vendor folder that cannot belong to one app.
pub fn is_shared_root_name(dir_name: &str) -> bool {
    let low = dir_name.trim().to_ascii_lowercase();
    low.is_empty() || SHARED_ROOT_BLOCKLIST.contains(&low.as_str())
}

/// Extracts a safe parent directory from an `UninstallString` when `InstallLocation` is absent.
fn validated_uninstall_parent(cmd: &str) -> Option<PathBuf> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }
    let exe_str = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next()?
    } else {
        trimmed.split_whitespace().next()?
    };
    let lower = exe_str.to_ascii_lowercase();
    // Never treat generic OS installers as an app's own folder.
    if lower.contains("msiexec")
        || lower.contains("rundll32")
        || lower.contains("powershell")
        || lower.contains("cmd.exe")
        || !lower.ends_with(".exe")
    {
        return None;
    }
    let parent = Path::new(exe_str).parent()?;
    if is_protected_path(parent) || is_symlink_or_reparse(parent) {
        return None;
    }
    let norm = normalize_path_str(&parent.to_string_lossy());
    if norm.ends_with(r"\windows")
        || norm.ends_with(r"\windows\system32")
        || norm.ends_with(r"\windows\syswow64")
        || norm.ends_with(r"\program files")
        || norm.ends_with(r"\program files (x86)")
    {
        return None;
    }
    let base = parent.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if is_shared_root_name(base) {
        return None;
    }
    parent.is_dir().then(|| parent.to_path_buf())
}

/// Resolves all non-overlapping `Install`, `UserData`, and `Cache` paths for `app` using the
/// provided environment snapshot (pure & unit-testable).
pub fn resolve_app_paths(app: &InstalledApp, env: &CleanerEnv) -> AppPathResolution {
    let mut out = AppPathResolution::default();
    let mut seen: HashSet<String> = HashSet::new();
    let mut seen_fuzzy: HashSet<String> = HashSet::new();

    let push_candidate = |out: &mut AppPathResolution,
                          seen: &mut HashSet<String>,
                          path: PathBuf,
                          bucket: FootprintBucket,
                          confidence: &'static str| {
        let norm = normalize_path_str(&path.to_string_lossy());
        if norm.is_empty() || is_protected_path(&path) {
            return;
        }
        // Reject drive roots directly.
        let b = norm.as_bytes();
        if (b.len() == 2 && b[1] == b':') || (b.len() == 3 && b[1] == b':' && b[2] == b'\\') {
            return;
        }
        // Never attribute `C:\Program Files`, `C:\Program Files\Common Files`, etc.
        let base = norm
            .trim_end_matches('\\')
            .rsplit('\\')
            .next()
            .unwrap_or("");
        if is_shared_root_name(base) {
            return;
        }
        if is_symlink_or_reparse(&path) {
            return;
        }
        if seen.insert(norm) {
            out.candidates.push(ResolvedAppPath {
                path,
                bucket,
                confidence,
            });
        }
    };

    // 1. Provider-specific EXACT Install / UserData / Cache roots.
    match app.source {
        PackageSourceKind::Scoop => {
            let scoop_pkg = app
                .id
                .split('/')
                .next_back()
                .unwrap_or(&app.id)
                .trim()
                .to_ascii_lowercase();
            if !scoop_pkg.is_empty() {
                for root in [env.scoop_root.as_ref(), env.scoop_global_root.as_ref()]
                    .into_iter()
                    .flatten()
                {
                    let app_dir = root.join("apps").join(&scoop_pkg);
                    if app_dir.is_dir()
                        && let Ok(entries) = std::fs::read_dir(&app_dir)
                    {
                        for entry in entries.flatten() {
                            let name = entry.file_name().to_string_lossy().into_owned();
                            // Explicitly skip Scoop's `current` junction to prevent double-counting.
                            if name.eq_ignore_ascii_case("current") {
                                continue;
                            }
                            let p = entry.path();
                            if p.is_dir() && !is_symlink_or_reparse(&p) {
                                push_candidate(
                                    &mut out,
                                    &mut seen,
                                    p,
                                    FootprintBucket::Install,
                                    "exact",
                                );
                            }
                        }
                    }
                    let persist = root.join("persist").join(&scoop_pkg);
                    if persist.is_dir() {
                        push_candidate(
                            &mut out,
                            &mut seen,
                            persist,
                            FootprintBucket::UserData,
                            "exact",
                        );
                    }
                }
            }
        }
        PackageSourceKind::Chocolatey => {
            if let Some(pd) = &env.program_data {
                let pkg = app.id.trim().to_ascii_lowercase();
                if !pkg.is_empty() {
                    let lib_dir = pd.join("chocolatey").join("lib").join(&pkg);
                    if lib_dir.is_dir() {
                        push_candidate(
                            &mut out,
                            &mut seen,
                            lib_dir,
                            FootprintBucket::Install,
                            "exact",
                        );
                    }
                }
            }
        }
        PackageSourceKind::MsStore => {
            if let Some(local) = &env.local_app_data {
                let pkgs_root = local.join("Packages");
                if pkgs_root.is_dir()
                    && let Ok(entries) = std::fs::read_dir(&pkgs_root)
                {
                    let app_key = normalize_match_key(&app.name);
                    let id_low = app.id.trim().to_ascii_lowercase();
                    for entry in entries.flatten() {
                        let pfn = entry.file_name().to_string_lossy().into_owned();
                        let pfn_low = pfn.to_ascii_lowercase();
                        let matches_id = id_low.len() >= 6
                            && (pfn_low == id_low || pfn_low.starts_with(&format!("{id_low}_")));
                        let pfn_pkg = pfn.split('_').next().unwrap_or(&pfn);
                        let matches_name = app_key.len() >= 5
                            && (normalize_match_key(pfn_pkg) == app_key
                                || pfn_pkg
                                    .split('.')
                                    .any(|seg| normalize_match_key(seg) == app_key));
                        if matches_id || matches_name {
                            let pkg_dir = entry.path();
                            for sub in ["LocalState", "RoamingState"] {
                                let d = pkg_dir.join(sub);
                                if d.is_dir() {
                                    push_candidate(
                                        &mut out,
                                        &mut seen,
                                        d,
                                        FootprintBucket::UserData,
                                        "exact",
                                    );
                                }
                            }
                            for sub in ["LocalCache", "TempState"] {
                                let d = pkg_dir.join(sub);
                                if d.is_dir() {
                                    push_candidate(
                                        &mut out,
                                        &mut seen,
                                        d,
                                        FootprintBucket::Cache,
                                        "exact",
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }

    // 2. Explicit InstallLocation (all providers incl. WinGet, Win32, GitHub Portable, AppX)
    if let Some(loc_raw) = app.install_location.as_deref() {
        let loc = PathBuf::from(loc_raw.trim().trim_matches('"'));
        // Do not push non-Scoop junction/symlink install locations, and keep WindowsApps paths
        // even if access is denied so the walker reports `partial_access = true`.
        let is_windows_apps = normalize_path_str(&loc.to_string_lossy()).contains(r"\windowsapps\");
        if (loc.is_dir() || is_windows_apps) && !is_symlink_or_reparse(&loc) {
            push_candidate(&mut out, &mut seen, loc, FootprintBucket::Install, "exact");
        }
    } else if let Some(cmd) = app.uninstall_command.as_deref()
        && let Some(parent) = validated_uninstall_parent(cmd)
    {
        push_candidate(
            &mut out,
            &mut seen,
            parent,
            FootprintBucket::Install,
            "matched",
        );
    }

    // 3. High-confidence UserData discovery in `%APPDATA%`, `%LOCALAPPDATA%`, `%PROGRAMDATA%`
    let name_key = normalize_match_key(&app.name);
    let slug_key = app
        .catalog_slug
        .as_deref()
        .map(normalize_match_key)
        .unwrap_or_default();
    let pub_key = normalize_match_key(&app.publisher);
    let match_name_ok = name_key.len() >= 4 && !is_generic_token(&app.name);
    let match_slug_ok = slug_key.len() >= 4 && !is_generic_token(&slug_key);
    let match_pub_ok = pub_key.len() >= 4 && !is_generic_token(&app.publisher);

    let search_roots: Vec<&PathBuf> = [
        env.app_data.as_ref(),
        env.local_app_data.as_ref(),
        env.program_data.as_ref(),
    ]
    .into_iter()
    .flatten()
    .collect();

    for root in search_roots {
        if !root.is_dir() || is_symlink_or_reparse(root) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() || is_symlink_or_reparse(&p) {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().into_owned();
            if is_shared_root_name(&dir_name) {
                continue;
            }
            let dir_key = normalize_match_key(&dir_name);
            if dir_key.len() < 3 || is_generic_token(&dir_name) {
                continue;
            }

            let exact_match =
                (match_name_ok && dir_key == name_key) || (match_slug_ok && dir_key == slug_key);
            if exact_match {
                push_candidate(&mut out, &mut seen, p, FootprintBucket::UserData, "matched");
                continue;
            }

            // Publisher/Product exact match (e.g. `%LOCALAPPDATA%\JetBrains\RustRover`)
            if match_pub_ok
                && dir_key == pub_key
                && let Ok(sub_entries) = std::fs::read_dir(&p)
            {
                for sub in sub_entries.flatten() {
                    let sp = sub.path();
                    if !sp.is_dir() || is_symlink_or_reparse(&sp) {
                        continue;
                    }
                    let sname = sub.file_name().to_string_lossy().into_owned();
                    let skey = normalize_match_key(&sname);
                    if (match_name_ok && skey == name_key) || (match_slug_ok && skey == slug_key) {
                        push_candidate(
                            &mut out,
                            &mut seen,
                            sp,
                            FootprintBucket::UserData,
                            "matched",
                        );
                    }
                }
                continue;
            }

            // Fuzzy match -> strictly excluded *"Possibly related"* list!
            if match_name_ok
                && name_key.len() >= 5
                && (dir_key.contains(&name_key)
                    || (dir_key.len() >= 5 && name_key.contains(&dir_key)))
            {
                let norm = normalize_path_str(&p.to_string_lossy());
                if !seen.contains(&norm)
                    && seen_fuzzy.insert(norm)
                    && out.possibly_related.len() < 12
                {
                    out.possibly_related.push(p);
                }
            }
        }
    }

    // 4. Known Cache subdirectories inside every attributed UserData (and Chromium/Electron) root
    let user_data_roots: Vec<(PathBuf, &'static str)> = out
        .candidates
        .iter()
        .filter(|c| c.bucket == FootprintBucket::UserData)
        .map(|c| (c.path.clone(), c.confidence))
        .collect();
    for (root, conf) in user_data_roots {
        discover_cache_subdirs(&root, conf, &mut out, &mut seen, 0);
    }

    out
}

fn discover_cache_subdirs(
    dir: &Path,
    confidence: &'static str,
    out: &mut AppPathResolution,
    seen: &mut HashSet<String>,
    depth: usize,
) {
    if depth > 2 || is_symlink_or_reparse(dir) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() || is_symlink_or_reparse(&p) {
            continue;
        }
        let name_low = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if KNOWN_CACHE_SUBDIRS.contains(&name_low.as_str()) {
            let norm = normalize_path_str(&p.to_string_lossy());
            if !is_protected_path(&p) && seen.insert(norm) {
                out.candidates.push(ResolvedAppPath {
                    path: p,
                    bucket: FootprintBucket::Cache,
                    confidence,
                });
            }
        } else if depth < 2 && matches!(name_low.as_str(), "user data" | "default" | "profiles") {
            discover_cache_subdirs(&p, confidence, out, seen, depth + 1);
        }
    }
}

/// Computes non-overlapping exclusive byte totals for a list of `(norm_path, raw_bytes)` entries
/// by subtracting every strict descendant's raw bytes from its nearest enclosing ancestor.
///
/// Guarantees `sum(exclusive_bytes) == union_bytes` with zero double-counting.
pub fn subtract_nested_sizes(entries: &mut [(String, u64)]) -> Vec<u64> {
    let raw: Vec<u64> = entries.iter().map(|(_, b)| *b).collect();
    let mut exclusive = raw.clone();

    // Sort indices deepest-first so children subtract strictly from their immediate ancestor.
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(entries[i].0.len()));

    for idx_pos in 0..order.len() {
        let child_i = order[idx_pos];
        let child_path = &entries[child_i].0;
        let child_prefix_owner = order[(idx_pos + 1)..].iter().copied().find(|&parent_i| {
            let p = &entries[parent_i].0;
            if p.len() >= child_path.len() {
                return false;
            }
            let pref = if p.ends_with('\\') {
                p.clone()
            } else {
                format!("{p}\\")
            };
            child_path.starts_with(&pref)
        });
        if let Some(parent_i) = child_prefix_owner {
            exclusive[parent_i] = exclusive[parent_i].saturating_sub(raw[child_i]);
        }
    }
    exclusive
}
