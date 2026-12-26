use altair_core::{InstallScope, InstalledApp, PackageSourceKind};
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use super::{PORTABLE_RECEIPT_FILENAME, PortableAppReceipt};

pub fn default_portable_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Programs")
        .join("AltairPortable")
}

/// Sanitizes an app slug or GitHub `owner/repo` into a stable folder name under `AltairPortable`.
pub fn sanitize_portable_folder_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "github-app".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Finds the primary `.exe` inside an extracted portable directory (preferring names matching `preferred_hint`).
pub fn find_primary_portable_exe(root_dir: &Path, preferred_hint: &str) -> Option<PathBuf> {
    let hint_norm = crate::registry::normalize_app_name(preferred_hint);
    let mut stack = vec![(root_dir.to_path_buf(), 0usize)];
    let mut best: Option<(i32, u64, PathBuf)> = None;
    let mut visited = 0usize;

    while let Some((dir, depth)) = stack.pop() {
        visited += 1;
        if visited > 500 || depth > 4 {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push((path, depth + 1));
                continue;
            }
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if stem.contains("unins")
                    || stem.contains("crashpad")
                    || stem.contains("createdump")
                    || stem.contains("elevat")
                {
                    continue;
                }
                let mut score = 100 - (depth as i32 * 15);
                let stem_norm = crate::registry::normalize_app_name(&stem);
                if !hint_norm.is_empty()
                    && (stem_norm == hint_norm
                        || stem_norm.contains(&hint_norm)
                        || hint_norm.contains(&stem_norm))
                {
                    score += 80;
                }
                let size = meta.len();
                let better = best
                    .as_ref()
                    .is_none_or(|(bs, bsz, _)| (score, size) > (*bs, *bsz));
                if better {
                    best = Some((score, size, path));
                }
            }
        }
    }

    best.map(|(_, _, p)| p)
}

/// Writes an `altair-portable.json` receipt into `receipt.install_dir`.
pub fn write_portable_receipt(receipt: &PortableAppReceipt) -> Result<PathBuf> {
    let dir = PathBuf::from(&receipt.install_dir);
    fs::create_dir_all(&dir)?;
    let path = dir.join(PORTABLE_RECEIPT_FILENAME);
    let body = serde_json::to_string_pretty(receipt)?;
    fs::write(&path, body)?;
    Ok(path)
}

const MAX_PORTABLE_RECEIPT_BYTES: u64 = 64 * 1024;

fn is_reparse_point_or_symlink(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return true;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

fn validate_receipt_metadata(receipt: &PortableAppReceipt) -> bool {
    let valid_text = |s: &str, max_len: usize| {
        let t = s.trim();
        !t.is_empty() && t.len() <= max_len && !t.chars().any(char::is_control)
    };
    let valid_slug = !receipt.slug.is_empty()
        && receipt.slug.len() <= 96
        && receipt
            .slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    let valid_repo = receipt.github_repo.contains('/')
        && receipt.github_repo.len() <= 160
        && !receipt
            .github_repo
            .chars()
            .any(|c| c.is_control() || c.is_whitespace());
    valid_slug && valid_repo && valid_text(&receipt.name, 160) && valid_text(&receipt.version, 64)
}

fn resolve_verified_portable_dir(canonical_root: &Path, candidate_dir: &Path) -> Option<PathBuf> {
    if is_reparse_point_or_symlink(candidate_dir) {
        return None;
    }
    let canonical_dir = fs::canonicalize(candidate_dir).ok()?;
    if !canonical_dir.is_dir() || canonical_dir.parent() != Some(canonical_root) {
        return None;
    }
    Some(canonical_dir)
}

fn validate_portable_receipt_in_dir(
    canonical_dir: &Path,
    receipt: &PortableAppReceipt,
) -> Option<PathBuf> {
    if !validate_receipt_metadata(receipt) {
        return None;
    }
    let receipt_dir = fs::canonicalize(&receipt.install_dir).ok()?;
    if receipt_dir != canonical_dir {
        return None;
    }
    if is_reparse_point_or_symlink(Path::new(&receipt.exe_path)) {
        return None;
    }
    let exe_canon = fs::canonicalize(&receipt.exe_path).ok()?;
    if !exe_canon.is_file() || !exe_canon.starts_with(canonical_dir) {
        return None;
    }
    Some(exe_canon)
}

fn read_validated_receipt_file(receipt_path: &Path) -> Option<PortableAppReceipt> {
    if is_reparse_point_or_symlink(receipt_path) {
        return None;
    }
    let meta = fs::symlink_metadata(receipt_path).ok()?;
    if !meta.is_file() || meta.len() > MAX_PORTABLE_RECEIPT_BYTES {
        return None;
    }
    let raw = fs::read_to_string(receipt_path).ok()?;
    serde_json::from_str::<PortableAppReceipt>(&raw).ok()
}

fn is_safe_start_menu_shortcut(sc_path: &Path) -> bool {
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return false;
    };
    let programs_dir = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs");
    let Ok(canon_programs) = fs::canonicalize(&programs_dir) else {
        return false;
    };
    if is_reparse_point_or_symlink(sc_path) {
        return false;
    }
    let Ok(canon_sc) = fs::canonicalize(sc_path) else {
        return false;
    };
    canon_sc.is_file()
        && canon_sc.starts_with(&canon_programs)
        && canon_sc
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
}

/// Scans `root` (`%LOCALAPPDATA%\Programs\AltairPortable` by default) for installed portable receipts.
pub fn scan_portable_github_apps_in_root(root: &Path) -> Vec<InstalledApp> {
    if !root.is_dir() || is_reparse_point_or_symlink(root) {
        return Vec::new();
    }
    let Ok(canonical_root) = fs::canonicalize(root) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&canonical_root) else {
        return Vec::new();
    };
    let mut apps = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        let Some(canonical_dir) = resolve_verified_portable_dir(&canonical_root, &dir) else {
            continue;
        };
        let receipt_path = canonical_dir.join(PORTABLE_RECEIPT_FILENAME);
        let Some(receipt) = read_validated_receipt_file(&receipt_path) else {
            continue;
        };
        let Some(_exe_path) = validate_portable_receipt_in_dir(&canonical_dir, &receipt) else {
            tracing::warn!(
                "Skipping invalid or missing-executable portable receipt at {}",
                receipt_path.display()
            );
            continue;
        };
        apps.push(InstalledApp {
            id: receipt.github_repo.clone(),
            name: receipt.name,
            publisher: receipt.publisher,
            installed_version: receipt.version,
            available_version: None,
            source: PackageSourceKind::GitHub,
            update_source: None,
            winget_id: None,
            catalog_slug: (!receipt.slug.is_empty()).then_some(receipt.slug),
            install_location: Some(canonical_dir.to_string_lossy().into_owned()),
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::User),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: Some(receipt.installed_at),
        });
    }
    apps
}

/// Scans `%LOCALAPPDATA%\Programs\AltairPortable` for Altair-managed portable GitHub apps.
pub fn scan_portable_github_apps() -> Vec<InstalledApp> {
    scan_portable_github_apps_in_root(&default_portable_root())
}

/// Scans multiple roots (default + custom portable root + custom scan folders + other drives)
/// for validated `altair-portable.json` receipts, deduplicating by canonical install directory.
pub fn scan_portable_github_apps_in_roots(roots: &[PathBuf]) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let mut seen_dirs = std::collections::HashSet::new();
    for root in roots {
        for app in scan_portable_github_apps_in_root(root) {
            let key = app
                .install_location
                .as_deref()
                .map(|s| {
                    s.trim()
                        .trim_end_matches(['\\', '/'])
                        .replace('/', "\\")
                        .to_ascii_lowercase()
                })
                .unwrap_or_else(|| app.id.to_ascii_lowercase());
            if seen_dirs.insert(key) {
                apps.push(app);
            }
        }
    }
    apps
}

/// Creates a per-user Start Menu `.lnk` shortcut for an Altair-managed portable app.
#[cfg(windows)]
pub fn create_start_menu_shortcut(app_name: &str, exe_path: &Path) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    let appdata = std::env::var_os("APPDATA")?;
    let programs_dir = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs");
    let _ = fs::create_dir_all(&programs_dir);
    let safe_name: String = app_name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let lnk_path = programs_dir.join(format!("{}.lnk", safe_name.trim()));
    let ps_exe = crate::powershell::resolve_powershell_exe(true);
    let work_dir = exe_path.parent().unwrap_or_else(|| Path::new(""));
    let script = concat!(
        "$ws = New-Object -ComObject WScript.Shell; ",
        "$sc = $ws.CreateShortcut($env:ALTAIR_LNK_PATH); ",
        "$sc.TargetPath = $env:ALTAIR_LNK_TARGET; ",
        "$sc.WorkingDirectory = $env:ALTAIR_LNK_WORKDIR; ",
        "$sc.Save()"
    );
    let status = std::process::Command::new(ps_exe)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ALTAIR_LNK_PATH", &lnk_path)
        .env("ALTAIR_LNK_TARGET", exe_path)
        .env("ALTAIR_LNK_WORKDIR", work_dir)
        .creation_flags(crate::process::CREATE_NO_WINDOW)
        .status()
        .ok()?;
    status.success().then_some(lnk_path)
}

#[cfg(not(windows))]
pub fn create_start_menu_shortcut(_app_name: &str, _exe_path: &Path) -> Option<PathBuf> {
    None
}

/// Uninstalls an Altair-managed portable GitHub app inside `managed_root` matching `github_repo` or `install_location`.
pub fn uninstall_github_portable_app_in_root(
    managed_root: &Path,
    github_repo: &str,
    install_location: Option<&str>,
) -> Result<bool> {
    if !managed_root.is_dir() || is_reparse_point_or_symlink(managed_root) {
        return Ok(false);
    }
    let canonical_root = fs::canonicalize(managed_root)?;
    let mut candidate_dirs: Vec<PathBuf> = Vec::new();
    if let Some(loc) = install_location.map(str::trim).filter(|s| !s.is_empty())
        && let Some(c) = resolve_verified_portable_dir(&canonical_root, Path::new(loc))
    {
        candidate_dirs.push(c);
    }
    if let Ok(entries) = fs::read_dir(&canonical_root) {
        for entry in entries.flatten() {
            if let Some(c) = resolve_verified_portable_dir(&canonical_root, &entry.path())
                && !candidate_dirs.contains(&c)
            {
                candidate_dirs.push(c);
            }
        }
    }

    for dir in candidate_dirs {
        let receipt_path = dir.join(PORTABLE_RECEIPT_FILENAME);
        let Some(receipt) = read_validated_receipt_file(&receipt_path) else {
            continue;
        };
        if !validate_receipt_metadata(&receipt) {
            continue;
        }
        let Ok(receipt_dir) = fs::canonicalize(&receipt.install_dir) else {
            continue;
        };
        if receipt_dir != dir {
            continue;
        }
        let matches_repo = receipt.github_repo.eq_ignore_ascii_case(github_repo)
            || receipt.slug.eq_ignore_ascii_case(github_repo);
        let matches_loc = install_location
            .and_then(|loc| fs::canonicalize(loc.trim()).ok())
            .is_some_and(|loc_canon| loc_canon == dir);
        if !matches_repo && !matches_loc {
            continue;
        }

        // Re-validate containment and absence of junctions/symlinks immediately prior to deletion.
        let Some(verified_dir) = resolve_verified_portable_dir(&canonical_root, &dir) else {
            anyhow::bail!("Refusing to delete unsafe or escaped portable directory.");
        };
        if let Some(sc) = receipt.shortcut_path.as_deref() {
            let sc_path = Path::new(sc);
            if is_safe_start_menu_shortcut(sc_path) {
                let _ = fs::remove_file(sc_path);
            }
        }
        fs::remove_dir_all(&verified_dir).with_context(|| {
            format!(
                "Failed to remove portable app folder {}. Close the app and retry.",
                verified_dir.display()
            )
        })?;
        return Ok(true);
    }

    Ok(false)
}

/// Uninstalls an Altair-managed portable GitHub app matching `github_repo` or `install_location`.
pub fn uninstall_github_portable_app(
    github_repo: &str,
    install_location: Option<&str>,
) -> Result<bool> {
    uninstall_github_portable_app_in_root(&default_portable_root(), github_repo, install_location)
}

/// Uninstalls an Altair-managed portable GitHub app across default and custom verified roots.
pub fn uninstall_github_portable_app_in_roots(
    roots: &[PathBuf],
    github_repo: &str,
    install_location: Option<&str>,
) -> Result<bool> {
    for root in roots {
        if uninstall_github_portable_app_in_root(root, github_repo, install_location)? {
            return Ok(true);
        }
    }
    Ok(false)
}
