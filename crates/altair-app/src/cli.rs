use altair_catalog::{CatalogDb, DEFAULT_CATALOG_MANIFEST_URL, SyncOutcome, sync_catalog_into_db};
use altair_core::{AltairBundle, AltairSettings, AppPaths};
use altair_pm::{
    PackageProvider, ProviderError, WingetProvider, concise_error, export_powershell_bootstrap,
    export_winget_import_json, merge_installed_inventory, scan_registry_installed_apps,
    validate_package_identifier,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Subcommands supported by Altair's headless terminal automation interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    Sync {
        manifest_url: Option<String>,
    },
    Check,
    Update {
        package_id: Option<String>,
        all: bool,
    },
    Export {
        format: ExportFormat,
        out_path: Option<PathBuf>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Toml,
    WingetJson,
    PowerShell,
}

/// Parses optional headless CLI subcommands (`sync`, `check`, `update`, `export`, `--help`).
/// Returns `None` for standard GUI or `--background-check` / `--open-window` invocations.
pub fn parse_cli_args<I, S>(args: I) -> std::result::Result<Option<CliCommand>, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let raw: Vec<String> = args
        .into_iter()
        .skip(1)
        .map(|s| s.as_ref().to_string())
        .collect();
    let Some(first) = raw.first() else {
        return Ok(None);
    };
    if first.eq_ignore_ascii_case("--open-uri")
        || crate::notifications::NotificationTarget::from_uri(first).is_some()
    {
        return Ok(None);
    }
    if first.starts_with("--") && !matches!(first.as_str(), "--help" | "-h") {
        return Ok(None);
    }

    match first.to_ascii_lowercase().as_str() {
        "--help" | "-h" | "help" => Ok(Some(CliCommand::Help)),
        "sync" => {
            let mut manifest_url = None;
            let mut idx = 1;
            while idx < raw.len() {
                if raw[idx] == "--url" {
                    let val = raw.get(idx + 1).ok_or("--url requires a URL argument")?;
                    manifest_url = Some(val.clone());
                    idx += 2;
                } else {
                    return Err(format!("Unknown argument for `sync`: {}", raw[idx]));
                }
            }
            Ok(Some(CliCommand::Sync { manifest_url }))
        }
        "check" => {
            if raw.len() > 1 {
                return Err(format!("Unexpected argument for `check`: {}", raw[1]));
            }
            Ok(Some(CliCommand::Check))
        }
        "update" => {
            let mut package_id = None;
            let mut all = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--all" => {
                        all = true;
                        idx += 1;
                    }
                    "--id" => {
                        let val = raw.get(idx + 1).ok_or("--id requires a package ID")?;
                        package_id = Some(val.clone());
                        idx += 2;
                    }
                    other => return Err(format!("Unknown argument for `update`: {other}")),
                }
            }
            if !all && package_id.is_none() {
                all = true;
            }
            Ok(Some(CliCommand::Update { package_id, all }))
        }
        "export" => {
            let mut format = ExportFormat::Toml;
            let mut out_path = None;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--format" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--format requires one of: toml, winget-json, ps1")?;
                        format = match val.to_ascii_lowercase().as_str() {
                            "toml" => ExportFormat::Toml,
                            "winget-json" | "json" => ExportFormat::WingetJson,
                            "ps1" | "powershell" => ExportFormat::PowerShell,
                            _ => return Err(format!("Unsupported export format: {val}")),
                        };
                        idx += 2;
                    }
                    "--out" => {
                        let val = raw.get(idx + 1).ok_or("--out requires a file path")?;
                        out_path = Some(PathBuf::from(val));
                        idx += 2;
                    }
                    other => return Err(format!("Unknown argument for `export`: {other}")),
                }
            }
            Ok(Some(CliCommand::Export { format, out_path }))
        }
        _ => Ok(None),
    }
}

#[cfg(windows)]
fn attach_parent_console_if_present() {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: Attaches to caller terminal stdout/stderr when launched from cmd/PowerShell.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console_if_present() {}

fn print_help() {
    println!(
        "Altair App Store CLI v{}\n\
         \n\
         USAGE:\n\
           altair.exe [COMMAND]\n\
         \n\
         COMMANDS:\n\
           check                                    Check for pending WinGet updates\n\
           sync [--url <manifest_url>]              Sync remote altair-catalog database\n\
           update [--all | --id <package_id>]       Run pending updates headlessly\n\
           export [--format toml|winget-json|ps1] [--out <file>]\n\
                                                    Export installed applications\n\
           help, --help                             Show this help output\n\
         \n\
         EXIT CODES:\n\
           0  Success / up to date\n\
           1  Operation failed\n\
           2  Invalid CLI arguments or package identifier\n\
           3  Provider unavailable or unsupported operation\n\
           4  Partial batch update failure\n\
         \n\
         GUI FLAGS:\n\
           --open-window / --minimized / --background-check / --open-uri <altair://...>",
        env!("CARGO_PKG_VERSION")
    );
}

fn exit_code_for_error(err: &anyhow::Error) -> i32 {
    if let Some(pe) = err.downcast_ref::<ProviderError>() {
        return match pe {
            ProviderError::Unavailable(_) | ProviderError::Unsupported(_) => 3,
            ProviderError::PartialFailure { .. } => 4,
            ProviderError::InvalidInput(_) => 2,
            _ => 1,
        };
    }
    1
}

/// Runs headless CLI mode when invoked with a CLI command; returns `Some(exit_code)` if handled.
pub fn maybe_run_cli() -> Option<i32> {
    let parsed = match parse_cli_args(std::env::args()) {
        Ok(Some(cmd)) => cmd,
        Ok(None) => return None,
        Err(err) => {
            attach_parent_console_if_present();
            eprintln!("altair error: {err}");
            return Some(2);
        }
    };

    attach_parent_console_if_present();
    if matches!(parsed, CliCommand::Help) {
        print_help();
        return Some(0);
    }

    let Ok(paths) = AppPaths::resolve() else {
        eprintln!("Failed to resolve Altair application paths.");
        return Some(1);
    };
    let settings = AltairSettings::load(&paths.config_path()).unwrap_or_default();
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("Failed to initialize async runtime: {err}");
            return Some(1);
        }
    };

    let code = rt.block_on(async move {
        match parsed {
            CliCommand::Help => 0,
            CliCommand::Sync { manifest_url } => {
                let db = match CatalogDb::open(&paths.catalog_db_path()) {
                    Ok(mut db) => {
                        let _ = db.seed_bundled_if_needed();
                        Arc::new(Mutex::new(db))
                    }
                    Err(err) => {
                        eprintln!("Failed to open local catalog database: {err}");
                        return 1;
                    }
                };
                let url = manifest_url
                    .or_else(|| settings.catalog_manifest_url.clone())
                    .unwrap_or_else(|| DEFAULT_CATALOG_MANIFEST_URL.to_string());
                let http = crate::state::build_http_client(settings.proxy_url.as_deref());
                match sync_catalog_into_db(
                    &http,
                    &url,
                    settings.synced_catalog_version.as_deref(),
                    &db,
                    &paths.catalog_db_path(),
                )
                .await
                {
                    Ok(SyncOutcome::Updated { version, bytes }) => {
                        let mut updated = settings;
                        updated.synced_catalog_version = Some(version.clone());
                        let _ = updated.save(&paths.config_path());
                        println!("Synced remote catalog to v{version} ({} KB).", bytes / 1024);
                        0
                    }
                    Ok(SyncOutcome::UpToDate(v)) => {
                        println!("Catalog is already up to date (v{v}).");
                        0
                    }
                    Ok(SyncOutcome::NoRemoteFeed(v)) => {
                        println!("No remote feed published yet; using local catalog ({v}).");
                        0
                    }
                    Err(err) => {
                        eprintln!("Catalog sync failed: {}", concise_error(&err));
                        exit_code_for_error(&err)
                    }
                }
            }
            CliCommand::Check => {
                let wg = WingetProvider;
                match wg.list_updates().await {
                    Ok(updates) => {
                        let actionable: Vec<_> = updates
                            .into_iter()
                            .filter(|u| {
                                !settings
                                    .ignored_packages
                                    .iter()
                                    .any(|p| p.eq_ignore_ascii_case(&u.package_id))
                                    && !settings
                                        .pinned_packages
                                        .iter()
                                        .any(|p| p.eq_ignore_ascii_case(&u.package_id))
                            })
                            .collect();
                        if actionable.is_empty() {
                            println!("All packages are up to date.");
                        } else {
                            println!("{} update(s) available:", actionable.len());
                            for u in actionable {
                                println!(
                                    "  - {} ({}): {} -> {}",
                                    u.name, u.package_id, u.current_version, u.available_version
                                );
                            }
                        }
                        0
                    }
                    Err(err) => {
                        eprintln!("Update check failed: {}", concise_error(&err));
                        exit_code_for_error(&err)
                    }
                }
            }
            CliCommand::Update { package_id, all } => {
                let wg = WingetProvider;
                let targets: Vec<String> = if let Some(id) = package_id {
                    match validate_package_identifier(&id, "package ID") {
                        Ok(clean) => vec![clean],
                        Err(err) => {
                            eprintln!("altair error: {err}");
                            return 2;
                        }
                    }
                } else if all {
                    match wg.list_updates().await {
                        Ok(list) => list
                            .into_iter()
                            .filter(|u| {
                                !settings
                                    .ignored_packages
                                    .iter()
                                    .any(|p| p.eq_ignore_ascii_case(&u.package_id))
                                    && !settings
                                        .pinned_packages
                                        .iter()
                                        .any(|p| p.eq_ignore_ascii_case(&u.package_id))
                            })
                            .map(|u| u.package_id)
                            .collect(),
                        Err(err) => {
                            eprintln!("Failed to query updates: {}", concise_error(&err));
                            return exit_code_for_error(&err);
                        }
                    }
                } else {
                    Vec::new()
                };

                if targets.is_empty() {
                    println!("No actionable updates to install.");
                    return 0;
                }

                let total_targets = targets.len();
                let mut succeeded = 0usize;
                let mut failed = 0usize;
                let mut last_err_code = 1;
                for id in targets {
                    println!("Updating {id}...");
                    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
                    tokio::spawn(async move {
                        while let Some(ev) = rx.recv().await {
                            if let altair_pm::ProgressEvent::LogLine(line) = ev {
                                println!("  {line}");
                            }
                        }
                    });
                    match wg.upgrade(&id, tx).await {
                        Ok(()) => succeeded += 1,
                        Err(err) => {
                            eprintln!("Failed to update {id}: {}", concise_error(&err));
                            last_err_code = exit_code_for_error(&err);
                            failed += 1;
                        }
                    }
                }
                if failed == 0 {
                    0
                } else if succeeded > 0 || total_targets > 1 && failed < total_targets {
                    4
                } else {
                    last_err_code
                }
            }
            CliCommand::Export { format, out_path } => {
                let reg = tokio::task::spawn_blocking(scan_registry_installed_apps)
                    .await
                    .unwrap_or_default();
                let wg_list = WingetProvider.list_installed().await.unwrap_or_default();
                let merged = merge_installed_inventory(wg_list, Vec::new(), reg, &[]);
                let content = match format {
                    ExportFormat::Toml => {
                        let bundle = AltairBundle::from_installed("Altair CLI Snapshot", &merged);
                        match bundle.to_toml() {
                            Ok(t) => t,
                            Err(err) => {
                                eprintln!("Failed to serialize TOML bundle: {err}");
                                return 1;
                            }
                        }
                    }
                    ExportFormat::WingetJson => match export_winget_import_json(&merged) {
                        Ok(j) => j,
                        Err(err) => {
                            eprintln!("Failed to serialize WinGet JSON: {err}");
                            return 1;
                        }
                    },
                    ExportFormat::PowerShell => {
                        export_powershell_bootstrap("Altair CLI Export", &merged)
                    }
                };
                if let Some(path) = out_path {
                    if let Err(err) = std::fs::write(&path, &content) {
                        eprintln!("Failed to write {}: {err}", path.display());
                        return 1;
                    }
                    println!("Exported {} app(s) to {}.", merged.len(), path.display());
                } else {
                    println!("{content}");
                }
                0
            }
        }
    });

    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_subcommands_and_ignores_gui_flags() {
        assert_eq!(parse_cli_args(["altair.exe"]).unwrap(), None);
        assert_eq!(parse_cli_args(["altair.exe", "--minimized"]).unwrap(), None);
        assert_eq!(
            parse_cli_args(["altair.exe", "--open-uri", "altair://updates"]).unwrap(),
            None
        );
        assert_eq!(
            parse_cli_args(["altair.exe", "altair://open"]).unwrap(),
            None
        );
        assert_eq!(
            parse_cli_args(["altair.exe", "--background-check"]).unwrap(),
            None
        );
        assert_eq!(
            parse_cli_args(["altair.exe", "check"]).unwrap(),
            Some(CliCommand::Check)
        );
        assert_eq!(
            parse_cli_args([
                "altair.exe",
                "export",
                "--format",
                "winget-json",
                "--out",
                "apps.json"
            ])
            .unwrap(),
            Some(CliCommand::Export {
                format: ExportFormat::WingetJson,
                out_path: Some(PathBuf::from("apps.json"))
            })
        );
        assert_eq!(
            parse_cli_args(["altair.exe", "update", "--id", "Git.Git"]).unwrap(),
            Some(CliCommand::Update {
                package_id: Some("Git.Git".into()),
                all: false
            })
        );
    }
}
