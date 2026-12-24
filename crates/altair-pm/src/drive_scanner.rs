use altair_core::{
    AltairSettings, CustomAppEntry, InstallScope, InstalledApp, PackageSourceKind,
    PortableUpdateBackupMode,
};
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Default folder names auto-probed on each enabled drive when `scan_well_known_app_dirs` is active.
pub const WELL_KNOWN_APP_DIRS: &[&str] = &[
    "Program Files",
    "Program Files (x86)",
    "Apps",
    "Portable",
    "PortableApps",
    "Programs",
    "Tools",
    "Games",
    "Software",
    "Utilities",
    "Scoop",
];

/// Built-in directory names skipped during recursive app discovery for speed and OS safety.
const BUILTIN_SKIP_DIR_NAMES: &[&str] = &[
    "windows",
    "$recycle.bin",
    "system volume information",
    "windowsapps",
    "node_modules",
    ".git",
    "__pycache__",
    "cache",
    "caches",
    "temp",
    "tmp",
    "logs",
    "crashdumps",
    "recovery",
    "perflogs",
    "common files",
    "microsoft.net",
    "windows defender",
    "windows nt",
    "windows powershell",
    "windowspowershell",
    "internet explorer",
    "reference assemblies",
    "msbuild",
    "uninstall information",
];

/// Maximum directories visited across all roots in a single background scan pass.
const MAX_SCAN_DIRS_PER_PASS: usize = 4_000;

/// Maximum files copied inside a single pre-update backup snapshot.
const MAX_BACKUP_FILES: usize = 10_000;

/// Maximum total bytes copied inside a single pre-update backup snapshot (500 MiB).
const MAX_BACKUP_BYTES: u64 = 500 * 1024 * 1024;

/// A logical drive discovered on the local Windows system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedDrive {
    pub letter: String,
    pub root_path: PathBuf,
    pub label: String,
    pub is_removable: bool,
    pub is_system: bool,
    pub total_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
}

impl DetectedDrive {
    /// Human-readable short summary (e.g. `"D: (Apps) • 240 GB free"`).
    pub fn display_summary(&self) -> String {
        let mut out = if self.label.trim().is_empty() {
            self.letter.clone()
        } else {
            format!("{} ({})", self.letter, self.label.trim())
        };
        if let Some(free) = self.free_bytes {
            let gb = free as f64 / (1024.0 * 1024.0 * 1024.0);
            out.push_str(&format!(" • {gb:.0} GB free"));
        }
        if self.is_removable {
            out.push_str(" • USB");
        }
        out
    }
}

/// Resolved directory root queued for multi-drive / custom-folder scanning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedScanRoot {
    pub path: PathBuf,
    pub label: Option<String>,
    pub max_depth: u8,
    pub scan_portable_apps: bool,
    pub scan_install_receipts: bool,
    pub scan_for_orphans: bool,
    pub is_custom: bool,
}

/// Outcome returned when extracting a portable GitHub archive with preservation rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortableExtractReport {
    pub extracted_files: usize,
    pub preserved_files: usize,
    pub total_bytes: u64,
}

/// Enumerates connected Windows fixed and removable drives (`C:`, `D:`, `E:`, ...).
#[cfg(windows)]
pub fn list_available_drives() -> Vec<DetectedDrive> {
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };
    use windows::core::PCWSTR;

    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;

    let mask = unsafe { GetLogicalDrives() };
    let sys_drive = std::env::var("SystemDrive")
        .ok()
        .and_then(|s| AltairSettings::normalize_drive_letter(&s))
        .unwrap_or_else(|| "C:".to_string());

    let mut drives = Vec::new();
    for bit in 0u32..26 {
        if (mask & (1u32 << bit)) == 0 {
            continue;
        }
        let ch = (b'A' + bit as u8) as char;
        let letter = format!("{ch}:");
        let root_str = format!("{ch}:\\");
        let wide: Vec<u16> = root_str.encode_utf16().chain(std::iter::once(0)).collect();
        let dtype = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        if dtype != DRIVE_FIXED && dtype != DRIVE_REMOVABLE {
            continue;
        }

        let mut vol_name = [0u16; 260];
        let label = unsafe {
            let ok = GetVolumeInformationW(
                PCWSTR(wide.as_ptr()),
                Some(&mut vol_name),
                None,
                None,
                None,
                None,
            );
            if ok.is_ok() {
                let end = vol_name
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(vol_name.len());
                String::from_utf16_lossy(&vol_name[..end])
                    .trim()
                    .to_string()
            } else {
                String::new()
            }
        };

        let mut free_avail = 0u64;
        let mut total_bytes = 0u64;
        let mut total_free = 0u64;
        let space_ok = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total_bytes),
                Some(&mut total_free),
            )
            .is_ok()
        };

        drives.push(DetectedDrive {
            is_system: letter.eq_ignore_ascii_case(&sys_drive),
            letter,
            root_path: PathBuf::from(root_str),
            label,
            is_removable: dtype == DRIVE_REMOVABLE,
            total_bytes: space_ok.then_some(total_bytes),
            free_bytes: space_ok.then_some(free_avail),
        });
    }
    drives
}

/// Non-Windows fallback returning an empty drive list (tests inject roots directly).
#[cfg(not(windows))]
pub fn list_available_drives() -> Vec<DetectedDrive> {
    Vec::new()
}

/// Discovers Scoop roots located on non-system drives (e.g. `D:\scoop`, `E:\Scoop`).
pub fn discover_multi_drive_scoop_roots(
    drives: &[DetectedDrive],
    settings: &AltairSettings,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for drive in drives {
        if !settings.is_drive_enabled_for_scan(&drive.letter, drive.is_removable) {
            continue;
        }
        let candidate = drive.root_path.join("scoop");
        if candidate.join("apps").is_dir() && !is_symlink_or_reparse(&candidate) {
            let key = normalize_path_key(&candidate.to_string_lossy());
            if seen.insert(key) {
                out.push(candidate);
            }
        }
    }
    out
}

/// Validates a user-supplied custom folder path before persisting it.
pub fn validate_custom_folder_path(raw: &str) -> std::result::Result<PathBuf, &'static str> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err("Folder path cannot be empty.");
    }
    if trimmed.chars().any(char::is_control) {
        return Err("Folder path contains invalid control characters.");
    }
    let no_verb = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    if no_verb.split(['\\', '/']).any(|seg| seg == "..") {
        return Err("Relative parent traversal ('..') is not allowed.");
    }
    let path = PathBuf::from(no_verb);
    if !path.is_absolute() && !AltairSettings::is_valid_custom_path_syntax(no_verb) {
        return Err("Enter a full absolute folder path (e.g. D:\\Apps).");
    }
    if !path.exists() {
        return Err("Folder does not exist on disk.");
    }
    if !path.is_dir() {
        return Err("Selected path is not a directory.");
    }
    if is_symlink_or_reparse(&path) {
        return Err("Refusing to add a symlink or junction folder directly.");
    }
    Ok(path)
}

/// Resolves all deduplicated scan roots across enabled drives, global custom install dir,
/// portable root override, and user-configured `custom_scan_folders`.
pub fn resolve_scan_roots(
    settings: &AltairSettings,
    drives: &[DetectedDrive],
) -> Vec<ResolvedScanRoot> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let default_depth = settings.sanitized_scan_depth();

    let mut push_unique = |root: ResolvedScanRoot| {
        if !root.path.is_dir() || is_symlink_or_reparse(&root.path) {
            return;
        }
        let key = normalize_path_key(&root.path.to_string_lossy());
        if !key.is_empty() && seen.insert(key) {
            out.push(root);
        }
    };

    // 1. User-configured custom scan folders take highest priority (custom label & depth).
    for cf in &settings.custom_scan_folders {
        if !cf.enabled {
            continue;
        }
        let p = PathBuf::from(cf.path.trim());
        push_unique(ResolvedScanRoot {
            path: p,
            label: cf.label.clone(),
            max_depth: cf.sanitized_depth(),
            scan_portable_apps: cf.scan_portable_apps,
            scan_install_receipts: cf.scan_install_receipts,
            scan_for_orphans: cf.scan_for_orphans,
            is_custom: true,
        });
    }

    // 2. Custom portable root override (when configured).
    if let Some(port_root) = settings.resolve_portable_root_override() {
        push_unique(ResolvedScanRoot {
            path: port_root,
            label: Some("Custom Portable Root".to_string()),
            max_depth: default_depth.max(2),
            scan_portable_apps: settings.scan_include_unregistered_exes,
            scan_install_receipts: true,
            scan_for_orphans: false,
            is_custom: true,
        });
    }

    // 3. Global custom install directory (when configured & enabled).
    if settings.scan_custom_dir_subfolders
        && let Some(global) = settings
            .custom_install_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        push_unique(ResolvedScanRoot {
            path: PathBuf::from(global),
            label: Some("Default Custom Install Dir".to_string()),
            max_depth: default_depth.max(2),
            scan_portable_apps: settings.scan_include_unregistered_exes,
            scan_install_receipts: true,
            scan_for_orphans: true,
            is_custom: true,
        });
    }

    // 4. Well-known app folders across all enabled drives (including D:, E:, etc.).
    if settings.scan_well_known_app_dirs {
        for drive in drives {
            if !settings.is_drive_enabled_for_scan(&drive.letter, drive.is_removable) {
                continue;
            }
            for folder in WELL_KNOWN_APP_DIRS {
                let candidate = drive.root_path.join(folder);
                if candidate.is_dir() {
                    let is_pf = folder.starts_with("Program Files");
                    push_unique(ResolvedScanRoot {
                        path: candidate,
                        label: Some(format!("{} {folder}", drive.letter)),
                        max_depth: if folder.eq_ignore_ascii_case("PortableApps") {
                            default_depth.max(2)
                        } else {
                            default_depth
                        },
                        // On C:\Program Files, ARP already handles standard setups; still scan receipts
                        // and non-system drives or explicit Apps/Portable/Tools/Games folders.
                        scan_portable_apps: settings.scan_include_unregistered_exes
                            && !(drive.is_system && is_pf),
                        scan_install_receipts: true,
                        scan_for_orphans: is_pf
                            || folder.eq_ignore_ascii_case("Apps")
                            || folder.eq_ignore_ascii_case("Programs"),
                        is_custom: false,
                    });
                }
            }
        }
    }

    out
}

/// Resolves roots for the Library Orphan Folder Audit across all enabled drives and custom folders.
pub fn resolve_orphan_scan_roots(
    settings: &AltairSettings,
    drives: &[DetectedDrive],
) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |p: PathBuf| {
        if p.is_dir() && !is_symlink_or_reparse(&p) {
            let k = normalize_path_key(&p.to_string_lossy());
            if seen.insert(k) {
                roots.push(p);
            }
        }
    };

    for env_var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(v) = std::env::var(env_var)
            && !v.trim().is_empty()
        {
            push(PathBuf::from(v.trim()));
        }
    }
    for root in resolve_scan_roots(settings, drives) {
        if root.scan_for_orphans {
            push(root.path);
        }
    }
    roots
}

/// Collects all unique receipt-bearing directories for `altair-portable.json` scanning & uninstall verification.
pub fn resolve_portable_roots(settings: &AltairSettings, drives: &[DetectedDrive]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |p: PathBuf| {
        if p.is_dir() && !is_symlink_or_reparse(&p) {
            let k = normalize_path_key(&p.to_string_lossy());
            if seen.insert(k) {
                roots.push(p);
            }
        }
    };

    push(crate::github::default_portable_root());
    if let Some(port) = settings.resolve_portable_root_override() {
        push(port);
    }
    if let Some(global) = settings
        .custom_install_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        push(PathBuf::from(global));
    }
    for root in resolve_scan_roots(settings, drives) {
        if root.scan_install_receipts {
            push(root.path);
        }
    }
    roots
}

/// Returns `true` when `loc` appears to be a non-default / custom installation path
/// (e.g. non-system drive, or outside standard Windows Program Files / AppData / Scoop roots).
pub fn is_non_default_install_location(loc: &str, default_portable_root: &Path) -> bool {
    let norm = normalize_path_key(loc);
    if norm.is_empty() {
        return false;
    }
    let sys_drive = AltairSettings::system_drive_letter();
    let sys_low = sys_drive.to_ascii_lowercase();
    if let Some(drive) = AltairSettings::normalize_drive_letter(loc)
        && !drive.eq_ignore_ascii_case(&sys_drive)
    {
        return true;
    }
    let def_port = normalize_path_key(&default_portable_root.to_string_lossy());
    if !def_port.is_empty() && norm.starts_with(&def_port) {
        return false;
    }
    !(norm.starts_with(&format!("{sys_low}\\program files\\"))
        || norm.starts_with(&format!("{sys_low}\\program files (x86)\\"))
        || norm.contains("\\appdata\\local\\programs\\")
        || norm.contains("\\scoop\\apps\\")
        || norm.contains("\\program files\\windowsapps\\"))
}

/// Returns `true` if `norm_key` is a bare drive root or well-known multi-app container directory
/// that should never be allowed to poison `known_locs` prefix matching.
fn is_overly_broad_known_root(norm_key: &str) -> bool {
    let bytes = norm_key.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return true;
    }
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        let rest = &norm_key[3..];
        if WELL_KNOWN_APP_DIRS
            .iter()
            .any(|d| d.eq_ignore_ascii_case(rest))
        {
            return true;
        }
    }
    false
}

/// Scans enabled drives, well-known app folders, custom scan folders, and manually pinned
/// `custom_apps` while avoiding duplicates against `known_apps` (ARP/WinGet/Scoop/Choco/GitHub).
pub fn scan_custom_and_drive_apps(
    settings: &AltairSettings,
    drives: &[DetectedDrive],
    known_apps: &[InstalledApp],
) -> Vec<InstalledApp> {
    let roots = resolve_scan_roots(settings, drives);
    scan_roots_for_apps(&roots, settings, known_apps)
}

/// Core testable scanner operating on explicit `ResolvedScanRoot` entries.
pub fn scan_roots_for_apps(
    roots: &[ResolvedScanRoot],
    settings: &AltairSettings,
    known_apps: &[InstalledApp],
) -> Vec<InstalledApp> {
    let mut known_locs: HashSet<String> = HashSet::new();
    let mut known_repos: HashSet<String> = HashSet::new();
    let mut known_winget_ids: HashSet<String> = HashSet::new();
    for app in known_apps {
        if let Some(loc) = app.install_location.as_deref() {
            let k = normalize_path_key(loc);
            if !k.is_empty() && !is_overly_broad_known_root(&k) {
                known_locs.insert(k);
            }
        }
        if app.source == PackageSourceKind::GitHub && app.id.contains('/') {
            known_repos.insert(app.id.to_ascii_lowercase());
        }
        if let Some(wid) = app.winget_id.as_deref().filter(|s| !s.trim().is_empty()) {
            known_winget_ids.insert(wid.trim().to_ascii_lowercase());
        }
    }

    let user_excludes: Vec<String> = settings
        .scan_exclude_patterns
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut discovered: Vec<InstalledApp> = Vec::new();
    let mut seen_locs: HashSet<String> = HashSet::new();
    let mut visited_dirs = 0usize;

    // 1. Manually pinned custom app entries (always honored if folder exists & not already known).
    for entry in &settings.custom_apps {
        if entry
            .github_repo
            .as_deref()
            .is_some_and(|r| known_repos.contains(&r.trim().to_ascii_lowercase()))
        {
            continue;
        }
        if entry
            .winget_id
            .as_deref()
            .is_some_and(|w| known_winget_ids.contains(&w.trim().to_ascii_lowercase()))
        {
            continue;
        }
        if let Some(app) = build_app_from_custom_entry(entry) {
            let key = app
                .install_location
                .as_deref()
                .map(normalize_path_key)
                .unwrap_or_default();
            if !key.is_empty()
                && !path_matches_any_known_dir(&key, &known_locs)
                && seen_locs.insert(key)
            {
                discovered.push(app);
            }
        }
    }

    // 2. Scan each resolved root (receipts, PortableApps appinfo.ini, loose portable exes).
    for root in roots {
        if visited_dirs >= MAX_SCAN_DIRS_PER_PASS {
            break;
        }
        if !root.path.is_dir() || is_symlink_or_reparse(&root.path) {
            continue;
        }
        let max_depth = root.max_depth.clamp(1, 5) as usize;
        let mut stack = vec![(root.path.clone(), 0usize)];

        while let Some((dir, depth)) = stack.pop() {
            if visited_dirs >= MAX_SCAN_DIRS_PER_PASS {
                break;
            }
            visited_dirs += 1;

            if depth > 0 {
                let dir_key = normalize_path_key(&dir.to_string_lossy());
                if dir_key.is_empty() || seen_locs.contains(&dir_key) {
                    continue;
                }

                // Skip folders already owned by an existing ARP/WinGet/Scoop/GitHub entry.
                if path_matches_any_known_dir(&dir_key, &known_locs) {
                    continue;
                }

                // 2a. Altair portable receipt (`altair-portable.json`)
                if root.scan_install_receipts {
                    let receipt_path = dir.join(crate::github::PORTABLE_RECEIPT_FILENAME);
                    if receipt_path.is_file() {
                        if let Some(app) = parse_portable_receipt_app(&dir, &receipt_path) {
                            if app.source == PackageSourceKind::GitHub
                                && known_repos.contains(&app.id.to_ascii_lowercase())
                            {
                                seen_locs.insert(dir_key);
                                continue;
                            }
                            seen_locs.insert(dir_key);
                            known_locs.insert(normalize_path_key(
                                app.install_location.as_deref().unwrap_or(""),
                            ));
                            discovered.push(app);
                            continue;
                        }
                        // Receipt belongs to an already-known GitHub repo even if exe moved: skip duplicate.
                        if receipt_matches_known_repo(&receipt_path, &known_repos) {
                            seen_locs.insert(dir_key);
                            continue;
                        }
                    }
                }

                // 2b. PortableApps.com metadata (`App\AppInfo\appinfo.ini`)
                if root.scan_portable_apps
                    && let Some(app) = parse_portableapps_ini(&dir)
                {
                    seen_locs.insert(dir_key);
                    discovered.push(app);
                    continue;
                }

                // 2c. Standalone/portable executable directory detection
                if root.scan_portable_apps
                    && let Some(app) = detect_standalone_app_dir(&dir)
                {
                    seen_locs.insert(dir_key);
                    discovered.push(app);
                    continue;
                }
            }

            if depth >= max_depth {
                continue;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let child = entry.path();
                let Ok(meta) = fs::symlink_metadata(&child) else {
                    continue;
                };
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    continue;
                }
                if is_reparse_metadata(&meta) {
                    continue;
                }
                let name_lower = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if should_skip_dir_name(&name_lower, &user_excludes) {
                    continue;
                }
                stack.push((child, depth + 1));
            }
        }
    }

    discovered.sort_by_key(|a| a.name.to_ascii_lowercase());
    discovered
}

fn build_app_from_custom_entry(entry: &CustomAppEntry) -> Option<InstalledApp> {
    let dir = Path::new(entry.install_location.trim());
    if !dir.is_dir() || is_symlink_or_reparse(dir) {
        return None;
    }
    let linked_repo = entry
        .github_repo
        .as_deref()
        .map(str::trim)
        .filter(|s| s.contains('/'))
        .map(str::to_string);
    let source = if linked_repo.is_some() {
        PackageSourceKind::GitHub
    } else if entry
        .winget_id
        .as_deref()
        .is_some_and(|w| !w.trim().is_empty())
    {
        PackageSourceKind::Winget
    } else {
        PackageSourceKind::Unknown
    };
    let id = linked_repo
        .clone()
        .or_else(|| entry.winget_id.clone().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| {
            if entry.id.trim().is_empty() {
                format!("folder::{}", normalize_path_key(&entry.install_location))
            } else {
                entry.id.clone()
            }
        });
    let name = if entry.name.trim().is_empty() {
        dir.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Custom App")
            .to_string()
    } else {
        entry.name.trim().to_string()
    };

    Some(InstalledApp {
        id,
        name,
        publisher: if entry.publisher.trim().is_empty() {
            "Custom Folder".to_string()
        } else {
            entry.publisher.trim().to_string()
        },
        installed_version: entry.version.trim().to_string(),
        available_version: None,
        source,
        update_source: None,
        winget_id: entry.winget_id.clone(),
        catalog_slug: None,
        install_location: Some(dir.to_string_lossy().into_owned()),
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
        install_date: (!entry.added_at_utc.trim().is_empty()).then(|| entry.added_at_utc.clone()),
    })
}

fn receipt_matches_known_repo(receipt_path: &Path, known_repos: &HashSet<String>) -> bool {
    if known_repos.is_empty() || is_symlink_or_reparse(receipt_path) {
        return false;
    }
    let Ok(meta) = fs::symlink_metadata(receipt_path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return false;
    }
    let Ok(raw) = fs::read_to_string(receipt_path) else {
        return false;
    };
    let Ok(receipt) = serde_json::from_str::<crate::github::PortableAppReceipt>(&raw) else {
        return false;
    };
    known_repos.contains(&receipt.github_repo.trim().to_ascii_lowercase())
}

fn parse_portable_receipt_app(dir: &Path, receipt_path: &Path) -> Option<InstalledApp> {
    if is_symlink_or_reparse(receipt_path) {
        return None;
    }
    let meta = fs::symlink_metadata(receipt_path).ok()?;
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return None;
    }
    let raw = fs::read_to_string(receipt_path).ok()?;
    let receipt: crate::github::PortableAppReceipt = serde_json::from_str(&raw).ok()?;
    if receipt.name.trim().is_empty() || !receipt.github_repo.contains('/') {
        return None;
    }
    let canon_dir = fs::canonicalize(dir).ok()?;
    let exe_ok = {
        let exe_p = Path::new(&receipt.exe_path);
        exe_p.is_file()
            && !is_symlink_or_reparse(exe_p)
            && fs::canonicalize(exe_p)
                .ok()
                .is_some_and(|c| c.starts_with(&canon_dir))
    };
    if !exe_ok {
        return None;
    }
    let clean_dir = AltairSettings::normalize_location_path(&canon_dir.to_string_lossy())
        .unwrap_or_else(|| canon_dir.to_string_lossy().into_owned());
    Some(InstalledApp {
        id: receipt.github_repo.clone(),
        name: receipt.name,
        publisher: receipt.publisher,
        installed_version: receipt.version,
        available_version: None,
        source: PackageSourceKind::GitHub,
        update_source: None,
        winget_id: None,
        catalog_slug: (!receipt.slug.trim().is_empty()).then_some(receipt.slug),
        install_location: Some(clean_dir),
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
        install_date: (!receipt.installed_at.trim().is_empty()).then_some(receipt.installed_at),
    })
}

fn parse_portableapps_ini(dir: &Path) -> Option<InstalledApp> {
    let ini_path = dir.join("App").join("AppInfo").join("appinfo.ini");
    if !ini_path.is_file() || is_symlink_or_reparse(&ini_path) {
        return None;
    }
    let meta = fs::symlink_metadata(&ini_path).ok()?;
    if meta.len() > 64 * 1024 {
        return None;
    }
    let text = fs::read_to_string(&ini_path).ok()?;
    let mut name = None;
    let mut publisher = None;
    let mut version = None;
    for line in text.lines() {
        let trimmed = line.trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let val = v.trim();
        if val.is_empty() {
            continue;
        }
        match k.trim().to_ascii_lowercase().as_str() {
            "name" if name.is_none() => name = Some(val.to_string()),
            "publisher" if publisher.is_none() => publisher = Some(val.to_string()),
            "displayversion" => version = Some(val.to_string()),
            "packageversion" if version.is_none() => version = Some(val.to_string()),
            _ => {}
        }
    }
    let app_name = name?;
    let loc = dir.to_string_lossy().into_owned();
    Some(InstalledApp {
        id: format!("folder::{}", normalize_path_key(&loc)),
        name: app_name,
        publisher: publisher.unwrap_or_else(|| "PortableApps".to_string()),
        installed_version: version.unwrap_or_default(),
        available_version: None,
        source: PackageSourceKind::Unknown,
        update_source: None,
        winget_id: None,
        catalog_slug: None,
        install_location: Some(loc),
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
        install_date: None,
    })
}

fn detect_standalone_app_dir(dir: &Path) -> Option<InstalledApp> {
    let dir_name = dir.file_name()?.to_str()?.trim();
    if dir_name.len() < 2 {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    let mut best_exe: Option<(i32, u64, String)> = None;
    let mut has_uninstaller = false;
    let dir_norm = crate::registry::normalize_app_name(dir_name);

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() || is_reparse_metadata(&meta) {
            continue;
        }
        let is_exe = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if !is_exe {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .trim();
        let lower = stem.to_ascii_lowercase();
        if lower.starts_with("unins") || lower.contains("uninstall") {
            has_uninstaller = true;
            continue;
        }
        if is_noise_executable(&lower, &dir_norm) {
            continue;
        }
        let size = meta.len();
        if size < 64 * 1024 {
            continue;
        }
        let stem_norm = crate::registry::normalize_app_name(stem);
        let mut score = 10i32;
        if !dir_norm.is_empty() && stem_norm == dir_norm {
            score += 60;
        } else if !dir_norm.is_empty()
            && (stem_norm.contains(&dir_norm) || dir_norm.contains(&stem_norm))
        {
            score += 35;
        }
        if lower.contains("portable") {
            score += 15;
        }
        if best_exe
            .as_ref()
            .is_none_or(|(bs, bsz, _)| (score, size) > (*bs, *bsz))
        {
            best_exe = Some((score, size, stem.to_string()));
        }
    }

    let (_, _, exe_stem) = best_exe?;
    let loc = dir.to_string_lossy().into_owned();
    let display_name = clean_display_name(dir_name, &exe_stem);
    let version = read_hint_version_file(dir).unwrap_or_default();

    Some(InstalledApp {
        id: format!("folder::{}", normalize_path_key(&loc)),
        name: display_name,
        publisher: if has_uninstaller {
            "Custom Install".to_string()
        } else {
            "Portable Folder".to_string()
        },
        installed_version: version,
        available_version: None,
        source: PackageSourceKind::Unknown,
        update_source: None,
        winget_id: None,
        catalog_slug: None,
        install_location: Some(loc),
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
        install_date: None,
    })
}

/// Attempts to infer `(name, publisher, version)` hints for a user-pinned custom app folder
/// from `App\AppInfo\appinfo.ini` or `version.txt` / `VERSION`.
pub fn read_folder_metadata_hint(dir: &Path) -> (Option<String>, Option<String>, Option<String>) {
    if let Some(pa) = parse_portableapps_ini(dir) {
        let ver = (!pa.installed_version.trim().is_empty()).then_some(pa.installed_version);
        let pub_name = (!pa.publisher.trim().is_empty()).then_some(pa.publisher);
        return (Some(pa.name), pub_name, ver);
    }
    let ver = read_hint_version_file(dir);
    (None, None, ver)
}

fn clean_display_name(dir_name: &str, exe_stem: &str) -> String {
    let d_clean = dir_name.replace(['_', '.'], " ");
    let trimmed = d_clean.trim();
    if trimmed.len() >= 3
        && !trimmed.eq_ignore_ascii_case("bin")
        && !trimmed.eq_ignore_ascii_case("app")
    {
        trimmed.to_string()
    } else {
        exe_stem.to_string()
    }
}

fn read_hint_version_file(dir: &Path) -> Option<String> {
    for candidate in ["version.txt", "VERSION"] {
        let p = dir.join(candidate);
        if p.is_file()
            && !is_symlink_or_reparse(&p)
            && fs::symlink_metadata(&p).is_ok_and(|m| m.len() <= 128)
            && let Ok(text) = fs::read_to_string(&p)
        {
            let first = text.lines().next().unwrap_or("").trim();
            if !first.is_empty()
                && first.len() <= 32
                && first.chars().any(|c| c.is_ascii_digit())
                && first
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
            {
                return Some(first.trim_start_matches(['v', 'V']).to_string());
            }
        }
    }
    None
}

fn is_noise_executable(stem_lower: &str, dir_norm: &str) -> bool {
    let always_skip = [
        "setup",
        "installer",
        "crashpad",
        "createdump",
        "elevat",
        "updater",
        "update",
        "vc_redist",
        "vcredist",
        "helper",
        "service",
        "dotnet",
        "notification_helper",
        "chrome_proxy",
    ];
    if always_skip.iter().any(|bad| stem_lower.contains(bad)) {
        return true;
    }
    // Helper CLI tools (ffmpeg, curl, aria2c, 7za) are noise inside another app's folder,
    // but legitimate when the folder itself is named after that tool (e.g. D:\Tools\ffmpeg\ffmpeg.exe).
    let stem_norm = crate::registry::normalize_app_name(stem_lower);
    let tool_matches_folder = !dir_norm.is_empty() && stem_norm == dir_norm;
    if tool_matches_folder {
        return false;
    }
    ["7za", "curl", "aria2c", "ffmpeg"]
        .iter()
        .any(|bad| stem_lower.contains(bad))
}

fn should_skip_dir_name(name_lower: &str, user_excludes: &[String]) -> bool {
    if name_lower.starts_with('.') {
        return true;
    }
    if BUILTIN_SKIP_DIR_NAMES.contains(&name_lower) {
        return true;
    }
    user_excludes.iter().any(|pat| {
        if pat.contains('*') {
            wildcard_match_icase(pat, name_lower)
        } else {
            name_lower == pat || name_lower.contains(pat)
        }
    })
}

fn path_matches_any_known_dir(dir_key: &str, known_locs: &HashSet<String>) -> bool {
    if known_locs.contains(dir_key) {
        return true;
    }
    let prefix = format!("{dir_key}\\");
    known_locs
        .iter()
        .any(|known| known.starts_with(&prefix) || dir_key.starts_with(&format!("{known}\\")))
}

/// Returns `true` when `rel_path` matches any user-data preservation pattern
/// (folder name prefix like `"data"` / `"profiles"`, filename like `"portable.txt"`,
/// or wildcard glob like `"*.ini"`, `"*.db"`, `"config/*.json"`).
pub fn match_data_preserve_pattern(rel_path: &Path, patterns: &[String]) -> bool {
    if patterns.is_empty() {
        return false;
    }
    let rel_str = rel_path
        .to_string_lossy()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase();
    let file_name = rel_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let first_seg = rel_str.split('/').next().unwrap_or("");
    let all_segs: Vec<&str> = rel_str.split('/').collect();

    for raw in patterns {
        let pat = raw
            .trim()
            .replace('\\', "/")
            .trim_matches('/')
            .to_ascii_lowercase();
        if pat.is_empty() {
            continue;
        }
        if pat.contains('/') {
            if wildcard_match_icase(&pat, &rel_str) || rel_str.starts_with(&format!("{pat}/")) {
                return true;
            }
        } else if pat.contains('*') {
            if wildcard_match_icase(&pat, &file_name) || wildcard_match_icase(&pat, &rel_str) {
                return true;
            }
        } else if file_name == pat || first_seg == pat || all_segs.contains(&pat.as_str()) {
            return true;
        }
    }
    false
}

/// Creates a timestamped safety backup of user-data files (or full folder snapshot) inside
/// `backup_root\portable-pre-update\<app_folder>\backup-<stamp>` before updating a portable app in-place.
pub fn backup_portable_dir_before_update(
    install_dir: &Path,
    backup_root: &Path,
    app_folder: &str,
    mode: PortableUpdateBackupMode,
    data_patterns: &[String],
    retention_keep: usize,
) -> Result<Option<PathBuf>> {
    const MAX_BACKUP_SCAN_DIRS: usize = 4_000;
    if mode == PortableUpdateBackupMode::Off || !install_dir.is_dir() {
        return Ok(None);
    }
    if is_symlink_or_reparse(install_dir) {
        anyhow::bail!("Refusing to back up symlink or reparse-point install directory.");
    }
    let canon_install_dir = fs::canonicalize(install_dir)
        .with_context(|| format!("Failed to resolve {}", install_dir.display()))?;

    let safe_app = crate::github::sanitize_portable_folder_name(app_folder);
    let app_backup_parent = backup_root.join("portable-pre-update").join(safe_app);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut dest_root = app_backup_parent.join(format!("backup-{stamp}"));
    let mut suffix = 1u32;
    while dest_root.exists() && suffix <= 99 {
        dest_root = app_backup_parent.join(format!("backup-{stamp}-{suffix}"));
        suffix += 1;
    }

    let mut copied_files = 0usize;
    let mut copied_bytes = 0u64;
    let mut scanned_dirs = 0usize;
    let mut created_dest = false;
    let mut stack = vec![install_dir.to_path_buf()];

    while let Some(cur) = stack.pop() {
        if scanned_dirs >= MAX_BACKUP_SCAN_DIRS {
            break;
        }
        scanned_dirs += 1;
        let Ok(entries) = fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            if copied_files >= MAX_BACKUP_FILES || copied_bytes >= MAX_BACKUP_BYTES {
                break;
            }
            let src = entry.path();
            let Ok(meta) = fs::symlink_metadata(&src) else {
                continue;
            };
            if meta.file_type().is_symlink() || is_reparse_metadata(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(src);
                continue;
            }
            let Ok(rel) = src.strip_prefix(install_dir) else {
                continue;
            };
            let include = match mode {
                PortableUpdateBackupMode::Off => false,
                PortableUpdateBackupMode::FullSnapshot => true,
                PortableUpdateBackupMode::DataOnly => {
                    match_data_preserve_pattern(rel, data_patterns)
                }
            };
            if !include {
                continue;
            }
            if !fs::canonicalize(&src)
                .ok()
                .is_some_and(|c| c.starts_with(&canon_install_dir))
            {
                continue;
            }
            let size = meta.len();
            if copied_bytes.saturating_add(size) > MAX_BACKUP_BYTES {
                break;
            }
            let dst = dest_root.join(rel);
            if let Some(parent) = dst.parent() {
                if let Err(err) = fs::create_dir_all(parent) {
                    if created_dest && copied_files == 0 {
                        let _ = fs::remove_dir_all(&dest_root);
                    }
                    return Err(err).with_context(|| {
                        format!("Failed to create backup directory {}", parent.display())
                    });
                }
                created_dest = true;
            }
            if let Err(err) = fs::copy(&src, &dst) {
                if created_dest && copied_files == 0 {
                    let _ = fs::remove_dir_all(&dest_root);
                }
                return Err(err)
                    .with_context(|| format!("Failed to back up {} before update", src.display()));
            }
            copied_files += 1;
            copied_bytes = copied_bytes.saturating_add(size);
        }
    }

    if copied_files == 0 {
        if created_dest {
            let _ = fs::remove_dir_all(&dest_root);
        }
        return Ok(None);
    }

    // Prune older pre-update snapshots beyond `retention_keep`.
    let keep = retention_keep.clamp(1, 30);
    if let Ok(entries) = fs::read_dir(&app_backup_parent) {
        let mut snaps: Vec<(String, PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.is_dir() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    name.starts_with("backup-").then_some((name, p))
                } else {
                    None
                }
            })
            .collect();
        snaps.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, old_dir) in snaps.into_iter().skip(keep) {
            let _ = fs::remove_dir_all(old_dir);
        }
    }

    Ok(Some(dest_root))
}

fn normalize_path_key(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"').trim_end_matches(['\\', '/']);
    let no_verb = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    no_verb.replace('/', "\\").to_ascii_lowercase()
}

fn is_symlink_or_reparse(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    meta.file_type().is_symlink() || is_reparse_metadata(&meta)
}

#[cfg(windows)]
fn is_reparse_metadata(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

#[cfg(not(windows))]
fn is_reparse_metadata(_meta: &fs::Metadata) -> bool {
    false
}

fn wildcard_match_icase(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_data_preserve_pattern_covers_dirs_files_and_globs() {
        let pats = altair_core::default_portable_preserve_patterns();
        assert!(match_data_preserve_pattern(
            Path::new("data/settings.json"),
            &pats
        ));
        assert!(match_data_preserve_pattern(
            Path::new("app/config.ini"),
            &pats
        ));
        assert!(match_data_preserve_pattern(Path::new("user.db"), &pats));
        assert!(match_data_preserve_pattern(
            Path::new("portable.txt"),
            &pats
        ));
        assert!(match_data_preserve_pattern(
            Path::new("altair-portable.json"),
            &pats
        ));
        assert!(!match_data_preserve_pattern(Path::new("MyApp.exe"), &pats));
        assert!(!match_data_preserve_pattern(
            Path::new("lib/core.dll"),
            &pats
        ));
    }

    #[test]
    fn scan_roots_discovers_receipts_portableapps_and_standalone_without_duplicating_known() {
        let root = std::env::temp_dir().join(format!(
            "altair_drive_scan_test_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let _ = fs::remove_dir_all(&root);
        let apps_dir = root.join("Apps");
        fs::create_dir_all(&apps_dir).unwrap();

        // 1. PortableApps layout
        let pa_dir = apps_dir.join("KeePassPortable");
        fs::create_dir_all(pa_dir.join("App").join("AppInfo")).unwrap();
        fs::write(
            pa_dir.join("App").join("AppInfo").join("appinfo.ini"),
            "[Details]\nName=KeePass\nPublisher=Dominik Reichl\n[Version]\nDisplayVersion=2.57\n",
        )
        .unwrap();

        // 2. Standalone EXE app with version.txt
        let sa_dir = apps_dir.join("TinyTool");
        fs::create_dir_all(&sa_dir).unwrap();
        fs::write(sa_dir.join("TinyTool.exe"), vec![0u8; 80 * 1024]).unwrap();
        fs::write(sa_dir.join("version.txt"), "1.4.2\n").unwrap();

        // 3. Already-known ARP app (must NOT duplicate)
        let known_dir = apps_dir.join("KnownApp");
        fs::create_dir_all(&known_dir).unwrap();
        fs::write(known_dir.join("KnownApp.exe"), vec![0u8; 80 * 1024]).unwrap();
        let known = vec![InstalledApp {
            id: "Known.App".into(),
            name: "KnownApp".into(),
            publisher: "Acme".into(),
            installed_version: "1.0.0".into(),
            available_version: None,
            source: PackageSourceKind::Winget,
            update_source: None,
            winget_id: Some("Known.App".into()),
            catalog_slug: None,
            install_location: Some(known_dir.to_string_lossy().into_owned()),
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
            install_date: None,
        }];

        let scan_root = ResolvedScanRoot {
            path: apps_dir.clone(),
            label: Some("Test Apps".into()),
            max_depth: 2,
            scan_portable_apps: true,
            scan_install_receipts: true,
            scan_for_orphans: false,
            is_custom: true,
        };
        let settings = AltairSettings::default();
        let found = scan_roots_for_apps(&[scan_root], &settings, &known);
        assert_eq!(found.len(), 2);
        assert!(
            found
                .iter()
                .any(|a| a.name == "KeePass" && a.installed_version == "2.57")
        );
        assert!(
            found
                .iter()
                .any(|a| a.name == "TinyTool" && a.installed_version == "1.4.2")
        );
        assert!(!found.iter().any(|a| a.name == "KnownApp"));

        // Backup DataOnly preserves data/config and skips exe.
        let backup_root = root.join("backups");
        fs::create_dir_all(sa_dir.join("data")).unwrap();
        fs::write(sa_dir.join("data").join("prefs.json"), "{\"ok\":true}").unwrap();
        let snap = backup_portable_dir_before_update(
            &sa_dir,
            &backup_root,
            "tinytool",
            PortableUpdateBackupMode::DataOnly,
            &altair_core::default_portable_preserve_patterns(),
            3,
        )
        .unwrap()
        .expect("backup created");
        assert!(snap.join("data").join("prefs.json").is_file());
        assert!(!snap.join("TinyTool.exe").exists());

        // Standalone CLI tool matching its own folder name should be discovered.
        let ff_dir = apps_dir.join("ffmpeg");
        fs::create_dir_all(&ff_dir).unwrap();
        fs::write(ff_dir.join("ffmpeg.exe"), vec![0u8; 80 * 1024]).unwrap();
        let found_ff = scan_roots_for_apps(
            &[ResolvedScanRoot {
                path: apps_dir.clone(),
                label: None,
                max_depth: 2,
                scan_portable_apps: true,
                scan_install_receipts: true,
                scan_for_orphans: false,
                is_custom: true,
            }],
            &settings,
            &[],
        );
        assert!(
            found_ff
                .iter()
                .any(|a| a.name.eq_ignore_ascii_case("ffmpeg"))
        );

        // Metadata hint helper reads PortableApps appinfo.ini and version.txt cleanly.
        let (pa_name, pa_pub, pa_ver) = read_folder_metadata_hint(&pa_dir);
        assert_eq!(pa_name.as_deref(), Some("KeePass"));
        assert_eq!(pa_pub.as_deref(), Some("Dominik Reichl"));
        assert_eq!(pa_ver.as_deref(), Some("2.57"));
        let (_, _, sa_ver) = read_folder_metadata_hint(&sa_dir);
        assert_eq!(sa_ver.as_deref(), Some("1.4.2"));

        // Overly broad roots like bare drive or C:\Program Files must not poison known_locs.
        assert!(is_overly_broad_known_root("d:"));
        assert!(is_overly_broad_known_root("c:\\program files"));
        assert!(!is_overly_broad_known_root("c:\\program files\\7-zip"));

        // Folder names containing ".." inside the name pass; parent traversal components fail.
        assert!(AltairSettings::is_valid_custom_path_syntax(
            r"D:\Apps\My..App"
        ));
        assert!(!AltairSettings::is_valid_custom_path_syntax(
            r"D:\Apps\..\Windows"
        ));

        let _ = fs::remove_dir_all(&root);
    }
}
