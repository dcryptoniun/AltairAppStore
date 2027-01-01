//! Environment-resolved target roots and strict allowlist validation for Altair Cleaner.

use crate::uninstaller::safety::protected_paths::{
    contains_parent_traversal, is_protected_path, normalize_path_str,
};
use altair_core::{AppPaths, CleanerCategoryId};
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

/// A single resolved root directory belonging to a cleaner category.
#[derive(Debug, Clone)]
pub struct CleanerTargetRoot {
    pub label: String,
    pub path: PathBuf,
    pub requires_admin: bool,
    /// When `true`, individual children inside `path` are scanned/deleted (never `path` itself).
    /// When `false`, `path` itself represents a single selectable cache folder.
    pub enumerate_children: bool,
    /// Optional executable stem (lowercase, without `.exe`) whose running state marks this item skipped.
    pub running_process_check: Option<(&'static str, &'static str)>,
    pub note: Option<String>,
}

/// Optional Windows environment snapshot so target resolution stays pure and testable.
#[derive(Debug, Clone)]
pub struct CleanerEnv {
    pub local_app_data: Option<PathBuf>,
    pub app_data: Option<PathBuf>,
    pub temp_dir: Option<PathBuf>,
    pub user_profile: Option<PathBuf>,
    pub program_data: Option<PathBuf>,
    pub system_root: PathBuf,
    pub scoop_root: Option<PathBuf>,
    pub scoop_global_root: Option<PathBuf>,
    pub cargo_home: Option<PathBuf>,
    pub npm_cache: Option<PathBuf>,
    pub pip_cache: Option<PathBuf>,
    pub nuget_cache: Option<PathBuf>,
    pub gradle_home: Option<PathBuf>,
}

impl CleanerEnv {
    pub fn from_system() -> Self {
        let env_path = |key: &str| {
            std::env::var_os(key)
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty())
        };
        let user_profile = env_path("USERPROFILE").or_else(dirs_fallback_home);
        let local_app_data = env_path("LOCALAPPDATA").or_else(|| {
            user_profile
                .as_ref()
                .map(|h| h.join("AppData").join("Local"))
        });
        let app_data = env_path("APPDATA").or_else(|| {
            user_profile
                .as_ref()
                .map(|h| h.join("AppData").join("Roaming"))
        });
        let temp_dir = env_path("TEMP")
            .or_else(|| env_path("TMP"))
            .or_else(|| local_app_data.as_ref().map(|d| d.join("Temp")));
        let program_data =
            env_path("ProgramData").or_else(|| Some(PathBuf::from(r"C:\ProgramData")));
        let system_root = env_path("SystemRoot").unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let scoop_root =
            env_path("SCOOP").or_else(|| user_profile.as_ref().map(|h| h.join("scoop")));
        let scoop_global_root =
            env_path("SCOOP_GLOBAL").or_else(|| program_data.as_ref().map(|d| d.join("scoop")));
        let cargo_home =
            env_path("CARGO_HOME").or_else(|| user_profile.as_ref().map(|h| h.join(".cargo")));
        let npm_cache = env_path("npm_config_cache")
            .or_else(|| local_app_data.as_ref().map(|d| d.join("npm-cache")))
            .or_else(|| app_data.as_ref().map(|d| d.join("npm-cache")));
        let pip_cache = env_path("PIP_CACHE_DIR")
            .or_else(|| local_app_data.as_ref().map(|d| d.join("pip").join("Cache")));
        let nuget_cache = env_path("NUGET_PACKAGES").or_else(|| {
            user_profile
                .as_ref()
                .map(|h| h.join(".nuget").join("packages"))
        });
        let gradle_home = env_path("GRADLE_USER_HOME")
            .or_else(|| user_profile.as_ref().map(|h| h.join(".gradle")));

        Self {
            local_app_data,
            app_data,
            temp_dir,
            user_profile,
            program_data,
            system_root,
            scoop_root,
            scoop_global_root,
            cargo_home,
            npm_cache,
            pip_cache,
            nuget_cache,
            gradle_home,
        }
    }
}

fn dirs_fallback_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

/// Resolves target roots for a given cleaner category (excluding Recycle Bin & Orphaned Leftovers
/// which have dedicated specialized scanners).
pub fn resolve_category_roots(
    category: CleanerCategoryId,
    env: &CleanerEnv,
    app_paths: &AppPaths,
) -> Vec<CleanerTargetRoot> {
    let mut roots = Vec::new();
    match category {
        CleanerCategoryId::AltairInternalCache => {
            roots.push(CleanerTargetRoot {
                label: "Altair Cache (icons, downloads, snapshots)".to_string(),
                path: app_paths.cache_dir.clone(),
                requires_admin: false,
                enumerate_children: true,
                running_process_check: None,
                note: Some(
                    "Safe to clear; icons and catalog data re-fetch automatically.".to_string(),
                ),
            });
            roots.push(CleanerTargetRoot {
                label: "Altair Logs".to_string(),
                path: app_paths.logs_dir(),
                requires_admin: false,
                enumerate_children: true,
                running_process_check: None,
                note: Some("Old local diagnostic & queue logs (recent <24h kept).".to_string()),
            });
        }
        CleanerCategoryId::WingetTemp => {
            if let Some(local) = &env.local_app_data {
                roots.push(CleanerTargetRoot {
                    label: "WinGet Temp Downloads".to_string(),
                    path: local.join("Temp").join("WinGet"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
            if let Some(temp) = &env.temp_dir {
                let cand = temp.join("WinGet");
                let already = roots.iter().any(|r| {
                    normalize_path_str(&r.path.to_string_lossy())
                        == normalize_path_str(&cand.to_string_lossy())
                });
                if !already {
                    roots.push(CleanerTargetRoot {
                        label: "WinGet Temp Downloads".to_string(),
                        path: cand,
                        requires_admin: false,
                        enumerate_children: true,
                        running_process_check: None,
                        note: None,
                    });
                }
            }
        }
        CleanerCategoryId::ScoopChocoCache => {
            if let Some(scoop) = &env.scoop_root {
                roots.push(CleanerTargetRoot {
                    label: "Scoop Download Cache".to_string(),
                    path: scoop.join("cache"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
            if let Some(sg) = &env.scoop_global_root {
                roots.push(CleanerTargetRoot {
                    label: "Scoop Global Cache".to_string(),
                    path: sg.join("cache"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
            if let Some(temp) = &env.temp_dir {
                roots.push(CleanerTargetRoot {
                    label: "Chocolatey Temp Cache".to_string(),
                    path: temp.join("chocolatey"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
        }
        CleanerCategoryId::UserTemp => {
            if let Some(temp) = &env.temp_dir {
                roots.push(CleanerTargetRoot {
                    label: "User Temp Folder".to_string(),
                    path: temp.clone(),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
        }
        CleanerCategoryId::SystemTemp => {
            roots.push(CleanerTargetRoot {
                label: "Windows System Temp".to_string(),
                path: env.system_root.join("Temp"),
                requires_admin: true,
                enumerate_children: true,
                running_process_check: None,
                note: None,
            });
        }
        CleanerCategoryId::CrashDumpsWer => {
            if let Some(local) = &env.local_app_data {
                roots.push(CleanerTargetRoot {
                    label: "User Crash Dumps".to_string(),
                    path: local.join("CrashDumps"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
                roots.push(CleanerTargetRoot {
                    label: "User Error Reports (WER)".to_string(),
                    path: local
                        .join("Microsoft")
                        .join("Windows")
                        .join("WER")
                        .join("ReportArchive"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
            if let Some(pd) = &env.program_data {
                roots.push(CleanerTargetRoot {
                    label: "System Error Reports (WER)".to_string(),
                    path: pd
                        .join("Microsoft")
                        .join("Windows")
                        .join("WER")
                        .join("ReportArchive"),
                    requires_admin: true,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
        }
        CleanerCategoryId::ThumbnailShaderCache => {
            if let Some(local) = &env.local_app_data {
                roots.push(CleanerTargetRoot {
                    label: "Direct3D Shader Cache".to_string(),
                    path: local.join("D3DSCache"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: Some("Rebuilt automatically on next launch.".to_string()),
                });
                roots.push(CleanerTargetRoot {
                    label: "NVIDIA DX Cache".to_string(),
                    path: local.join("NVIDIA").join("DXCache"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
                roots.push(CleanerTargetRoot {
                    label: "AMD DxCache".to_string(),
                    path: local.join("AMD").join("DxCache"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
                roots.push(CleanerTargetRoot {
                    label: "Explorer Thumbnail Cache".to_string(),
                    path: local.join("Microsoft").join("Windows").join("Explorer"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: Some("Only thumbcache_*.db files are targeted.".to_string()),
                });
            }
        }
        CleanerCategoryId::WindowsUpdateCache => {
            roots.push(CleanerTargetRoot {
                label: "Windows Update Downloads".to_string(),
                path: env
                    .system_root
                    .join("SoftwareDistribution")
                    .join("Download"),
                requires_admin: true,
                enumerate_children: false,
                running_process_check: None,
                note: Some("Pauses wuauserv briefly while cleaning, then restarts it.".to_string()),
            });
            if let Some(pd) = &env.program_data {
                roots.push(CleanerTargetRoot {
                    label: "Delivery Optimization Cache".to_string(),
                    path: pd
                        .join("Microsoft")
                        .join("Windows")
                        .join("DeliveryOptimization")
                        .join("Cache"),
                    requires_admin: true,
                    enumerate_children: false,
                    running_process_check: None,
                    note: None,
                });
            }
        }
        CleanerCategoryId::BrowserCaches => {
            if let Some(local) = &env.local_app_data {
                // Strictly HTTP/Code/GPU caches only — NEVER Cookies, Login Data, History, or Sessions.
                let chromium_browsers = [
                    (
                        "Google Chrome",
                        "chrome",
                        r"Google\Chrome\User Data\Default",
                    ),
                    (
                        "Microsoft Edge",
                        "msedge",
                        r"Microsoft\Edge\User Data\Default",
                    ),
                    (
                        "Brave Browser",
                        "brave",
                        r"BraveSoftware\Brave-Browser\User Data\Default",
                    ),
                ];
                for (display, proc_stem, rel) in chromium_browsers {
                    let base = local.join(rel);
                    for sub in ["Cache", "Code Cache", "GPUCache"] {
                        roots.push(CleanerTargetRoot {
                            label: format!("{display} — {sub}"),
                            path: base.join(sub),
                            requires_admin: false,
                            enumerate_children: false,
                            running_process_check: Some((proc_stem, display)),
                            note: Some(
                                "HTTP/GPU cache only (cookies & logins untouched).".to_string(),
                            ),
                        });
                    }
                }
                let ff_profiles = local.join("Mozilla").join("Firefox").join("Profiles");
                if ff_profiles.is_dir()
                    && let Ok(entries) = std::fs::read_dir(&ff_profiles)
                {
                    for entry in entries.flatten() {
                        let p = entry.path().join("cache2");
                        if p.is_dir() {
                            let prof_name = entry.file_name().to_string_lossy().into_owned();
                            roots.push(CleanerTargetRoot {
                                label: format!("Firefox ({prof_name}) — cache2"),
                                path: p,
                                requires_admin: false,
                                enumerate_children: false,
                                running_process_check: Some(("firefox", "Mozilla Firefox")),
                                note: Some(
                                    "HTTP cache only (cookies & logins untouched).".to_string(),
                                ),
                            });
                        }
                    }
                }
            }
        }
        CleanerCategoryId::DevPackageCaches => {
            if let Some(cargo) = &env.cargo_home {
                roots.push(CleanerTargetRoot {
                    label: "Cargo Registry Cache".to_string(),
                    path: cargo.join("registry").join("cache"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: Some("Downloaded .crate tarballs; re-downloaded on demand.".to_string()),
                });
            }
            if let Some(npm) = &env.npm_cache {
                roots.push(CleanerTargetRoot {
                    label: "npm Cache".to_string(),
                    path: npm.clone(),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
            if let Some(local) = &env.local_app_data {
                roots.push(CleanerTargetRoot {
                    label: "pnpm Store Cache".to_string(),
                    path: local.join("pnpm-cache"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
                roots.push(CleanerTargetRoot {
                    label: "Yarn Cache".to_string(),
                    path: local.join("Yarn").join("Cache"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
            if let Some(pip) = &env.pip_cache {
                roots.push(CleanerTargetRoot {
                    label: "pip HTTP Cache".to_string(),
                    path: pip.clone(),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
            if let Some(nuget) = &env.nuget_cache {
                roots.push(CleanerTargetRoot {
                    label: "NuGet Packages Cache".to_string(),
                    path: nuget.clone(),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
            if let Some(gradle) = &env.gradle_home {
                roots.push(CleanerTargetRoot {
                    label: "Gradle Caches".to_string(),
                    path: gradle.join("caches"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: None,
                    note: None,
                });
            }
        }
        CleanerCategoryId::AppMediaCaches => {
            if let Some(app_data) = &env.app_data {
                for (name, app_display, stem, rel) in [
                    ("Discord Cache", "Discord", "discord", r"discord\Cache"),
                    (
                        "Discord Code Cache",
                        "Discord",
                        "discord",
                        r"discord\Code Cache",
                    ),
                    ("Slack Cache", "Slack", "slack", r"Slack\Cache"),
                    ("Slack Code Cache", "Slack", "slack", r"Slack\Code Cache"),
                    ("VS Code CachedData", "VS Code", "code", r"Code\CachedData"),
                    ("VS Code Cache", "VS Code", "code", r"Code\Cache"),
                ] {
                    roots.push(CleanerTargetRoot {
                        label: name.to_string(),
                        path: app_data.join(rel),
                        requires_admin: false,
                        enumerate_children: false,
                        running_process_check: Some((stem, app_display)),
                        note: None,
                    });
                }
            }
            if let Some(local) = &env.local_app_data {
                roots.push(CleanerTargetRoot {
                    label: "Spotify Data Cache".to_string(),
                    path: local.join("Spotify").join("Data"),
                    requires_admin: false,
                    enumerate_children: true,
                    running_process_check: Some(("spotify", "Spotify")),
                    note: None,
                });
            }
            // Standard Steam download cache location
            for pf in [r"C:\Program Files (x86)", r"C:\Program Files"] {
                let p = PathBuf::from(pf)
                    .join("Steam")
                    .join("steamapps")
                    .join("downloading");
                if p.is_dir() {
                    roots.push(CleanerTargetRoot {
                        label: "Steam Download Cache".to_string(),
                        path: p,
                        requires_admin: false,
                        enumerate_children: true,
                        running_process_check: Some(("steam", "Steam")),
                        note: None,
                    });
                }
            }
        }
        CleanerCategoryId::OrphanedLeftovers | CleanerCategoryId::RecycleBin => {}
    }
    roots
}

/// Checks whether a candidate path is a symlink or NTFS reparse point without following it.
/// Returns `true` when already-fetched filesystem metadata represents a symlink or Windows reparse point.
#[inline]
pub fn is_metadata_symlink_or_reparse(meta: &std::fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        if (meta.file_attributes() & 0x0400) != 0 {
            return true;
        }
    }
    false
}

pub fn is_symlink_or_reparse(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    is_metadata_symlink_or_reparse(&meta)
}

/// Returns `true` when `path` is strictly inside `root` (never equal to `root`).
pub fn is_strict_child_of(path: &Path, root: &Path) -> bool {
    let p_norm = normalize_path_str(&path.to_string_lossy());
    let r_norm = normalize_path_str(&root.to_string_lossy());
    if p_norm.is_empty() || r_norm.is_empty() {
        return false;
    }
    let prefix = if r_norm.ends_with('\\') {
        r_norm.clone()
    } else {
        format!("{r_norm}\\")
    };
    p_norm.len() > prefix.len() && p_norm.starts_with(&prefix)
}

/// Returns `true` for forbidden cleaner targets (explicit exclusions & critical OS/user paths).
pub fn is_forbidden_cleaner_path(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    if raw.trim().is_empty() || raw.contains('\0') || contains_parent_traversal(&raw) {
        return true;
    }
    let norm = normalize_path_str(&raw);
    if norm.is_empty() {
        return true;
    }
    let b = norm.as_bytes();
    if (b.len() == 2 && b[1] == b':') || (b.len() == 3 && b[1] == b':' && b[2] == b'\\') {
        return true;
    }
    let without_drive =
        if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' {
            &norm[3..]
        } else {
            norm.as_str()
        };

    // Explicit plan exclusions: Prefetch, Downloads, Cookies/Login Data/Sessions, critical OS dirs.
    for blocked in [
        "windows\\prefetch",
        "windows\\system32",
        "windows\\syswow64",
        "windows\\winsxs",
        "windows\\boot",
        "windows\\fonts",
        "windows\\inf",
        "windows\\installer",
        "windows\\servicing",
        "program files\\windowsapps",
        "program files\\microsoft.net",
        "recovery",
        "system volume information",
    ] {
        if without_drive == blocked || without_drive.starts_with(&format!("{blocked}\\")) {
            return true;
        }
    }

    if without_drive
        .split('\\')
        .any(|seg| matches!(seg, "downloads" | "cookies" | "sessions"))
    {
        return true;
    }
    if let Some(name) = norm.trim_end_matches('\\').rsplit('\\').next()
        && matches!(
            name,
            "cookies"
                | "login data"
                | "login data for account"
                | "web data"
                | "bookmarks"
                | "history"
                | "downloads"
                | "local state"
                | "key4.db"
                | "logins.json"
                | "places.sqlite"
        )
    {
        return true;
    }
    false
}

/// Validates a non-elevated cleaner deletion candidate strictly against allowed roots.
pub fn validate_cleaner_path(
    category: CleanerCategoryId,
    candidate: &Path,
    allowed_roots: &[CleanerTargetRoot],
) -> Result<()> {
    if is_forbidden_cleaner_path(candidate) {
        bail!("Refusing forbidden cleaner target: {}", candidate.display());
    }
    if is_symlink_or_reparse(candidate) {
        bail!(
            "Refusing symlink/reparse cleaner target: {}",
            candidate.display()
        );
    }
    // Thumbnail cache root only permits `thumbcache_*.db` files.
    if category == CleanerCategoryId::ThumbnailShaderCache {
        let norm = normalize_path_str(&candidate.to_string_lossy());
        if norm.contains(r"\microsoft\windows\explorer\") {
            let fname = candidate
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if !(fname.starts_with("thumbcache_") && fname.ends_with(".db")) {
                bail!("Only thumbcache_*.db files may be cleaned in Explorer folder: {fname}");
            }
        }
    }
    let matches_root = allowed_roots.iter().any(|r| {
        if r.enumerate_children {
            is_strict_child_of(candidate, &r.path)
        } else {
            normalize_path_str(&candidate.to_string_lossy())
                == normalize_path_str(&r.path.to_string_lossy())
                || is_strict_child_of(candidate, &r.path)
        }
    });
    if !matches_root {
        bail!(
            "Cleaner target {} is outside allowlisted roots for {:?}",
            candidate.display(),
            category
        );
    }
    Ok(())
}

/// Strict allowlist re-validation executed **inside `altair-elevator.exe`** before any
/// privileged deletion takes place.
pub fn validate_elevated_cleaner_path(category_id: &str, candidate: &Path) -> Result<()> {
    let Some(cat) = CleanerCategoryId::parse(category_id) else {
        bail!("Unknown cleaner category for elevated deletion: '{category_id}'");
    };
    if is_forbidden_cleaner_path(candidate) {
        bail!(
            "Refusing forbidden elevated cleaner target: {}",
            candidate.display()
        );
    }
    if is_symlink_or_reparse(candidate) {
        bail!(
            "Refusing symlink/reparse elevated cleaner target: {}",
            candidate.display()
        );
    }
    let norm = normalize_path_str(&candidate.to_string_lossy());
    let env = CleanerEnv::from_system();
    let allowed = match cat {
        CleanerCategoryId::SystemTemp => {
            let root = env.system_root.join("Temp");
            is_strict_child_of(candidate, &root)
        }
        CleanerCategoryId::CrashDumpsWer => env.program_data.as_ref().is_some_and(|pd| {
            let wer = pd
                .join("Microsoft")
                .join("Windows")
                .join("WER")
                .join("ReportArchive");
            is_strict_child_of(candidate, &wer)
        }),
        CleanerCategoryId::WindowsUpdateCache => {
            let sd = env
                .system_root
                .join("SoftwareDistribution")
                .join("Download");
            let do_cache = env.program_data.as_ref().map(|pd| {
                pd.join("Microsoft")
                    .join("Windows")
                    .join("DeliveryOptimization")
                    .join("Cache")
            });
            let in_sd = is_strict_child_of(candidate, &sd)
                || norm == normalize_path_str(&sd.to_string_lossy());
            let in_do = do_cache.as_ref().is_some_and(|d| {
                is_strict_child_of(candidate, d) || norm == normalize_path_str(&d.to_string_lossy())
            });
            in_sd || in_do
        }
        CleanerCategoryId::OrphanedLeftovers => {
            let pf = std::env::var_os("ProgramFiles")
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
            let pf86 = std::env::var_os("ProgramFiles(x86)")
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
            let in_pf = is_strict_child_of(candidate, &pf) || is_strict_child_of(candidate, &pf86);
            // Re-use the uninstaller's shared protected_path check for any Program Files orphan.
            in_pf && !is_protected_path(candidate)
        }
        _ => false,
    };
    if !allowed {
        bail!(
            "Elevated cleaner refused target {} for category '{}'",
            candidate.display(),
            category_id
        );
    }
    Ok(())
}
