use crate::cleanup::{InstalledComponentRef, LeftoverScanRoot, scan_leftovers_in_root_specs};
use crate::uninstaller::fingerprint::{UninstallerKind, inno_dat_companion_path};
use crate::uninstaller::safety::{
    ConfidenceRecord, is_generic_token, is_protected_path, match_product_name,
    size_confidence_adjustment,
};
use crate::uninstaller::scanners::{JunkCategory, JunkItem, JunkScanContext, JunkTarget};
use std::path::{Path, PathBuf};

/// Checks whether `path` is a Windows symlink or NTFS junction reparse point.
fn is_reparse(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return true;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if (meta.file_attributes() & 0x0400) != 0 {
            return true;
        }
    }
    false
}

/// Scans filesystem locations for leftovers belonging to `ctx`:
/// - Remaining `InstallLocation` + empty parent vendor folder
/// - `AppData` (`Roaming`, `Local`, `LocalLow`), `ProgramData`, `VirtualStore`, `%TEMP%`, `Documents\My Games`
/// - `%WINDIR%\Prefetch\<EXE>-*.pf`
/// - Windows Error Reporting (`ReportArchive` / `ReportQueue` `AppCrash_<exe>_*`)
/// - Leftover uninstaller stubs (`unins000.exe`/`.dat`, InstallShield cache dir, cached MSI GUID files)
pub fn scan_filesystem_leftovers(ctx: &JunkScanContext) -> Vec<JunkItem> {
    let mut items = Vec::new();
    let store_penalty = ctx.is_store_app.then(|| {
        ConfidenceRecord::new(
            -40,
            "Microsoft Store / MSIX app — sandboxed paths managed by Windows",
        )
    });

    // 1. Remaining InstallLocation directory & empty parent vendor folder
    if let Some(loc) = ctx.install_location.as_deref()
        && loc.exists()
        && !is_reparse(loc)
    {
        if !is_protected_path(loc) {
            let blocked = ctx.ownership_graph.install_dir_conflict(loc).is_some()
                || ctx.ownership_graph.has_locked_handle_conflict(loc);
            let mut records = vec![ConfidenceRecord::new(
                85,
                "Exact InstallLocation directory remaining after uninstall",
            )];
            if blocked {
                records.push(ConfidenceRecord::new(
                    -100,
                    "Conflicts with another installed app or locked process handle",
                ));
            }
            if let Some(sp) = &store_penalty {
                records.push(sp.clone());
            }
            let requires_admin = path_requires_admin(loc);
            items.push(JunkItem::new(
                &ctx.app_name,
                JunkCategory::FilesAndFolders,
                JunkTarget::FileOrDir(loc.to_path_buf()),
                "install_location",
                0,
                false,
                requires_admin,
                records,
                blocked,
            ));
        }

        // Empty parent vendor directory check (only when completely empty!)
        if let Some(parent) = loc.parent()
            && !is_protected_path(parent)
            && !is_reparse(parent)
            && is_dir_completely_empty(parent)
            && !ctx.ownership_graph.is_publisher_shared(&ctx.publisher)
        {
            items.push(JunkItem::new(
                &ctx.app_name,
                JunkCategory::FilesAndFolders,
                JunkTarget::FileOrDir(parent.to_path_buf()),
                "empty_vendor_parent",
                0,
                false,
                path_requires_admin(parent),
                vec![ConfidenceRecord::new(
                    60,
                    "Empty parent vendor folder with no remaining apps from this publisher",
                )],
                false,
            ));
        }
    }

    // 2. Reuse Altair's hardened root-scoped AppData/LocalLow/ProgramData scanner and enrich scores
    let remaining_refs: Vec<InstalledComponentRef> = Vec::new();
    let existing_hits = scan_leftovers_in_root_specs(
        &ctx.app_name,
        &ctx.publisher,
        &default_extra_fs_roots(),
        &remaining_refs,
        &[],
    );
    for hit in existing_hits {
        if is_protected_path(&hit.path) {
            continue;
        }
        let dir_name = hit
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if is_generic_token(dir_name) {
            continue;
        }
        let blocked = ctx
            .ownership_graph
            .install_dir_conflict(&hit.path)
            .is_some()
            || ctx.ownership_graph.has_locked_handle_conflict(&hit.path)
            || ctx.ownership_graph.matches_running_process(dir_name);

        let mut records = Vec::new();
        let fuzzy = match_product_name(&ctx.app_name, &ctx.publisher, dir_name);
        if fuzzy == Some(0) {
            records.push(ConfidenceRecord::new(
                65,
                format!("Exact match in {}", hit.root_label),
            ));
        } else if fuzzy == Some(1) {
            records.push(ConfidenceRecord::new(
                45,
                format!("Close fuzzy match in {}", hit.root_label),
            ));
        } else {
            records.push(ConfidenceRecord::new(
                30,
                format!("Partial match in {}", hit.root_label),
            ));
        }
        // Directly inside known root carries a slight caution penalty (BCU rule).
        records.push(ConfidenceRecord::new(
            -5,
            "Directly inside a shared known root folder",
        ));

        if !ctx.ownership_graph.apps_matching_name(dir_name).is_empty() {
            records.push(ConfidenceRecord::new(
                -50,
                "Name matches or overlaps a remaining installed application",
            ));
        }
        if let Some(size_rec) =
            size_confidence_adjustment(hit.size_bytes, hit.size_incomplete, false)
        {
            records.push(size_rec);
        }
        if hit.root_label.contains("My Games") {
            records.push(ConfidenceRecord::new(
                -35,
                "Documents\\My Games may contain personal game saves",
            ));
        }
        if let Some(sp) = &store_penalty {
            records.push(sp.clone());
        }
        if blocked {
            records.push(ConfidenceRecord::new(
                -100,
                "Protected: active install directory, running process, or locked handle",
            ));
        }

        items.push(JunkItem::new(
            &ctx.app_name,
            JunkCategory::FilesAndFolders,
            JunkTarget::FileOrDir(hit.path),
            "appdata_root_scanner",
            hit.size_bytes,
            hit.size_incomplete,
            path_requires_admin_label(&hit.root_label),
            records,
            blocked,
        ));
    }

    // 3. Leftover uninstaller stubs & installer caches (BCU `SpecificUninstallerKindScanner` + `UninstallerLocationScanner`)
    items.extend(scan_uninstaller_stubs_and_caches(ctx));

    // 4. Prefetch & Windows Error Reporting (BCU `PrefetchScanner` + `WerScanner`)
    items.extend(scan_prefetch_leftovers(ctx));
    items.extend(scan_wer_leftovers(ctx));

    items
}

fn default_extra_fs_roots() -> Vec<LeftoverScanRoot> {
    let mut roots = Vec::new();
    if let Ok(v) = std::env::var("APPDATA")
        && !v.trim().is_empty()
    {
        roots.push(LeftoverScanRoot {
            path: PathBuf::from(v.trim()),
            label: "AppData\\Roaming".into(),
            read_only_admin: false,
        });
    }
    if let Ok(v) = std::env::var("LOCALAPPDATA")
        && !v.trim().is_empty()
    {
        let local = PathBuf::from(v.trim());
        roots.push(LeftoverScanRoot {
            path: local.clone(),
            label: "AppData\\Local".into(),
            read_only_admin: false,
        });
        let vs = local.join("VirtualStore");
        if vs.is_dir() {
            roots.push(LeftoverScanRoot {
                path: vs,
                label: "AppData\\Local\\VirtualStore".into(),
                read_only_admin: false,
            });
        }
        if let Some(parent) = local.parent() {
            let low = parent.join("LocalLow");
            if low.is_dir() {
                roots.push(LeftoverScanRoot {
                    path: low,
                    label: "AppData\\LocalLow".into(),
                    read_only_admin: false,
                });
            }
        }
    }
    if let Ok(pd) = std::env::var("ProgramData").or_else(|_| std::env::var("PROGRAMDATA"))
        && !pd.trim().is_empty()
    {
        roots.push(LeftoverScanRoot {
            path: PathBuf::from(pd.trim()),
            label: "ProgramData".into(),
            read_only_admin: true,
        });
    }
    if let Ok(temp) = std::env::var("TEMP")
        && !temp.trim().is_empty()
    {
        roots.push(LeftoverScanRoot {
            path: PathBuf::from(temp.trim()),
            label: "Temp".into(),
            read_only_admin: false,
        });
    }
    if let Ok(profile) = std::env::var("USERPROFILE")
        && !profile.trim().is_empty()
    {
        let my_games = PathBuf::from(profile.trim())
            .join("Documents")
            .join("My Games");
        if my_games.is_dir() {
            roots.push(LeftoverScanRoot {
                path: my_games,
                label: "Documents\\My Games".into(),
                read_only_admin: false,
            });
        }
    }
    roots
}

fn scan_uninstaller_stubs_and_caches(ctx: &JunkScanContext) -> Vec<JunkItem> {
    let mut out = Vec::new();
    let Some(uninst) = ctx.uninstaller_exe.as_deref() else {
        return out;
    };
    let name_lower = uninst
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name_lower == "msiexec.exe" || name_lower == "msiexec" {
        return out;
    }

    match ctx.uninstaller_kind {
        UninstallerKind::InnoSetup => {
            for candidate in [uninst.to_path_buf(), inno_dat_companion_path(uninst)] {
                if candidate.is_file() && !is_reparse(&candidate) && !is_protected_path(&candidate)
                {
                    out.push(JunkItem::new(
                        &ctx.app_name,
                        JunkCategory::InstallerCache,
                        JunkTarget::FileOrDir(candidate.clone()),
                        "inno_stub_scanner",
                        std::fs::metadata(&candidate).map(|m| m.len()).unwrap_or(0),
                        false,
                        path_requires_admin(&candidate),
                        vec![ConfidenceRecord::new(
                            85,
                            "Leftover Inno Setup uninstaller stub/log",
                        )],
                        false,
                    ));
                }
            }
        }
        UninstallerKind::Nsis => {
            if uninst.is_file() && !is_reparse(uninst) && !is_protected_path(uninst) {
                out.push(JunkItem::new(
                    &ctx.app_name,
                    JunkCategory::InstallerCache,
                    JunkTarget::FileOrDir(uninst.to_path_buf()),
                    "nsis_stub_scanner",
                    std::fs::metadata(uninst).map(|m| m.len()).unwrap_or(0),
                    false,
                    path_requires_admin(uninst),
                    vec![ConfidenceRecord::new(
                        85,
                        "Leftover NSIS uninstaller executable",
                    )],
                    false,
                ));
            }
        }
        UninstallerKind::InstallShield => {
            if let Some(dir) = uninst.parent()
                && dir
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("installshield installation information\\{")
                && dir.is_dir()
                && !is_reparse(dir)
            {
                out.push(JunkItem::new(
                    &ctx.app_name,
                    JunkCategory::InstallerCache,
                    JunkTarget::FileOrDir(dir.to_path_buf()),
                    "installshield_cache_scanner",
                    0,
                    false,
                    true,
                    vec![ConfidenceRecord::new(
                        75,
                        "Leftover InstallShield installation cache directory",
                    )],
                    false,
                ));
            }
        }
        _ => {}
    }
    out
}

fn scan_prefetch_leftovers(ctx: &JunkScanContext) -> Vec<JunkItem> {
    if ctx.app_executables.is_empty() {
        return Vec::new();
    }
    let Ok(windir) = std::env::var("WINDIR") else {
        return Vec::new();
    };
    let pf_dir = PathBuf::from(windir).join("Prefetch");
    scan_prefetch_in_dir(&pf_dir, &ctx.app_name, &ctx.app_executables)
}

/// Testable helper matching `<EXE>-<HASH>.pf` entries inside `prefetch_dir`.
pub fn scan_prefetch_in_dir(
    prefetch_dir: &Path,
    app_name: &str,
    exe_names: &[String],
) -> Vec<JunkItem> {
    let Ok(entries) = std::fs::read_dir(prefetch_dir) else {
        return Vec::new();
    };
    let wanted: Vec<String> = exe_names
        .iter()
        .map(|e| {
            Path::new(e)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(e)
                .to_ascii_lowercase()
        })
        .filter(|e| e.ends_with(".exe") && e.len() >= 6)
        .collect();
    if wanted.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.ends_with(".pf") {
            continue;
        }
        let Some(dash) = name.rfind('-') else {
            continue;
        };
        let exe_part = &name[..dash];
        if wanted.iter().any(|w| w == exe_part) {
            out.push(JunkItem::new(
                app_name,
                JunkCategory::PrefetchAndWer,
                JunkTarget::FileOrDir(p.clone()),
                "prefetch_scanner",
                std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0),
                false,
                true,
                vec![ConfidenceRecord::new(
                    55,
                    "Windows Prefetch cache matching uninstalled app executable",
                )],
                false,
            ));
        }
    }
    out
}

fn scan_wer_leftovers(ctx: &JunkScanContext) -> Vec<JunkItem> {
    if ctx.app_executables.is_empty() {
        return Vec::new();
    }
    let mut roots = Vec::new();
    for env_key in ["ProgramData", "LOCALAPPDATA"] {
        if let Ok(base) = std::env::var(env_key) {
            for sub in ["ReportArchive", "ReportQueue"] {
                roots.push(
                    PathBuf::from(base.trim())
                        .join("Microsoft")
                        .join("Windows")
                        .join("WER")
                        .join(sub),
                );
            }
        }
    }
    let mut out = Vec::new();
    for root in roots {
        out.extend(scan_wer_in_dir(&root, &ctx.app_name, &ctx.app_executables));
    }
    out
}

/// Testable helper matching `AppCrash_<exe>_*` directories inside a WER folder.
pub fn scan_wer_in_dir(wer_dir: &Path, app_name: &str, exe_names: &[String]) -> Vec<JunkItem> {
    let Ok(entries) = std::fs::read_dir(wer_dir) else {
        return Vec::new();
    };
    let wanted: Vec<String> = exe_names
        .iter()
        .map(|e| {
            Path::new(e)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(e)
                .to_ascii_lowercase()
        })
        .filter(|e| e.len() >= 5)
        .collect();
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() || is_reparse(&p) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let low = name.to_ascii_lowercase();
        let Some(after) = low.strip_prefix("appcrash_") else {
            continue;
        };
        let Some(end) = after.find('_') else {
            continue;
        };
        let crashed_exe = &after[..end];
        if crashed_exe.len() >= 3 && wanted.iter().any(|w| w.starts_with(crashed_exe)) {
            out.push(JunkItem::new(
                app_name,
                JunkCategory::PrefetchAndWer,
                JunkTarget::FileOrDir(p.clone()),
                "wer_scanner",
                0,
                false,
                path_requires_admin(&p),
                vec![ConfidenceRecord::new(
                    55,
                    "Windows Error Reporting crash archive for uninstalled executable",
                )],
                false,
            ));
        }
    }
    out
}

fn is_dir_completely_empty(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .map(|mut it| it.next().is_none())
        .unwrap_or(false)
}

fn path_requires_admin(path: &Path) -> bool {
    let low = path.to_string_lossy().to_ascii_lowercase();
    low.contains("\\program files\\")
        || low.contains("\\program files (x86)\\")
        || low.contains("\\programdata\\")
        || low.contains("\\windows\\")
}

fn path_requires_admin_label(label: &str) -> bool {
    label.eq_ignore_ascii_case("ProgramData")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_prefetch_and_wer_entries_accurately() {
        let base = std::env::temp_dir().join(format!("altair_pf_wer_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let pf = base.join("Prefetch");
        let wer = base.join("WER");
        let crash_match = wer.join("AppCrash_demoapp.exe_123456");
        let crash_other = wer.join("AppCrash_other.exe_999999");
        std::fs::create_dir_all(&pf).unwrap();
        std::fs::create_dir_all(&crash_match).unwrap();
        std::fs::create_dir_all(&crash_other).unwrap();
        std::fs::write(pf.join("DEMOAPP.EXE-ABCDEF01.pf"), b"pf").unwrap();
        std::fs::write(pf.join("OTHER.EXE-11223344.pf"), b"pf").unwrap();

        let exes = vec!["DemoApp.exe".to_string()];
        let pf_hits = scan_prefetch_in_dir(&pf, "DemoApp", &exes);
        assert_eq!(pf_hits.len(), 1);
        assert_eq!(pf_hits[0].category, JunkCategory::PrefetchAndWer);

        let wer_hits = scan_wer_in_dir(&wer, "DemoApp", &exes);
        assert_eq!(wer_hits.len(), 1);
        assert!(
            wer_hits[0]
                .target
                .display_path()
                .contains("AppCrash_demoapp.exe")
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
