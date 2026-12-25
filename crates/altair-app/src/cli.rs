use altair_catalog::{CatalogDb, DEFAULT_CATALOG_MANIFEST_URL, SyncOutcome, sync_catalog_into_db};
use altair_core::{AltairBundle, AltairSettings, AppPaths, PackageSourceKind};
use altair_pm::{
    BunProvider, CargoProvider, ChocoProvider, DotNetToolProvider, GitHubCheckOutcome,
    GitHubClientConfig, MsStoreProvider, NpmProvider, PackageProvider, PackageUpdateInfo,
    PipProvider, PipxProvider, PowerShellGalleryProvider, ProviderError, ScoopProvider,
    UvToolProvider, VcpkgProvider, WingetProvider, apply_github_outcome_to_state,
    check_github_repo_update_with_config, collect_github_check_targets, concise_error,
    export_powershell_bootstrap, export_winget_import_json, merge_installed_inventory,
    scan_portable_github_apps, scan_registry_installed_apps, validate_cargo_crate_id,
    validate_dotnet_tool_id, validate_npm_package_id, validate_package_identifier,
    validate_psgallery_module_id, validate_python_tool_name, validate_scoop_target,
    validate_vcpkg_port_id,
};
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn is_altair_protocol_uri(raw: &str) -> bool {
    let lower = raw.trim().trim_matches('"').to_ascii_lowercase();
    lower.starts_with("altair://") || lower.starts_with("altair-dev://")
}

fn build_cli_http_client(proxy_url: Option<&str>) -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .user_agent(concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")));
    if let Some(raw) = proxy_url.map(str::trim).filter(|s| !s.is_empty())
        && let Ok(proxy) = reqwest::Proxy::all(raw)
    {
        builder = builder.proxy(proxy);
    }
    builder.build().unwrap_or_else(|_| reqwest::Client::new())
}

fn flush_stdio() {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
}

/// Subcommands supported by Altair's headless terminal automation interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    LaunchUi,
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
    Debloat {
        action: DebloatCliAction,
    },
    List {
        updates_only: bool,
        source: Option<String>,
        json: bool,
    },
    Favorites {
        export_path: Option<PathBuf>,
        json: bool,
        force: bool,
    },
    ReleaseCheck {
        source: altair_pm::ExternalReleaseSource,
        target: String,
        asset: Option<String>,
        json: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DebloatCliAction {
    Status {
        json: bool,
    },
    Presets,
    Plan {
        preset_id: Option<String>,
        profile_path: Option<PathBuf>,
        json: bool,
    },
    Apply {
        preset_id: Option<String>,
        profile_path: Option<PathBuf>,
        create_restore_point: bool,
        yes: bool,
    },
    Import {
        path: PathBuf,
        apply: bool,
        yes: bool,
    },
    Undo {
        snapshot_id: Option<String>,
    },
    Export {
        out_path: PathBuf,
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
    if first.eq_ignore_ascii_case("--open-uri") || is_altair_protocol_uri(first) {
        return Ok(None);
    }
    if first.starts_with("--") && !matches!(first.as_str(), "--help" | "-h") {
        return Ok(None);
    }

    match first.to_ascii_lowercase().as_str() {
        "--help" | "-h" | "help" => Ok(Some(CliCommand::Help)),
        "ui" | "launch" => {
            if raw.len() > 1 {
                return Err(format!("Unexpected argument for `{first}`: {}", raw[1]));
            }
            Ok(Some(CliCommand::LaunchUi))
        }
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
        "list" => {
            let mut updates_only = false;
            let mut source = None;
            let mut json = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--updates" => {
                        updates_only = true;
                        idx += 1;
                    }
                    "--source" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--source requires a provider name")?;
                        let canonical = parse_cli_source_filter(val)?;
                        source = Some(canonical_source_slug(canonical).to_string());
                        idx += 2;
                    }
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    other => return Err(format!("Unknown argument for `list`: {other}")),
                }
            }
            Ok(Some(CliCommand::List {
                updates_only,
                source,
                json,
            }))
        }
        "favorites" => {
            let mut export_path = None;
            let mut json = false;
            let mut force = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "list" => idx += 1,
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    "--force" => {
                        force = true;
                        idx += 1;
                    }
                    "--export" | "export" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--export requires a destination .toml file path")?;
                        export_path = Some(PathBuf::from(val));
                        idx += 2;
                    }
                    other => return Err(format!("Unknown argument for `favorites`: {other}")),
                }
            }
            Ok(Some(CliCommand::Favorites {
                export_path,
                json,
                force,
            }))
        }
        "release-check" => {
            let mut source: Option<altair_pm::ExternalReleaseSource> = None;
            let mut target: Option<String> = None;
            let mut asset: Option<String> = None;
            let mut json = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--source" => {
                        let val = raw.get(idx + 1).ok_or("--source requires a source name")?;
                        source = Some(altair_pm::ExternalReleaseSource::parse_cli(val)?);
                        idx += 2;
                    }
                    "--id" | "--target" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--id requires a project, repo, page, or channel target")?;
                        target = Some(val.clone());
                        idx += 2;
                    }
                    "--asset" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--asset requires a substring pattern")?;
                        asset = Some(val.clone());
                        idx += 2;
                    }
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    other => {
                        return Err(format!("Unknown argument for `release-check`: {other}"));
                    }
                }
            }
            let source = source.ok_or_else(|| {
                format!(
                    "`release-check` requires --source ({})",
                    altair_pm::ExternalReleaseSource::accepted_cli_values()
                )
            })?;
            let target = target.unwrap_or_else(|| {
                if source == altair_pm::ExternalReleaseSource::Dolphin {
                    "beta".to_string()
                } else {
                    String::new()
                }
            });
            if target.trim().is_empty() {
                return Err(
                    "`release-check` requires --id (e.g. group/project, codeberg.org/owner/repo, or creator.itch.io/game)"
                        .into(),
                );
            }
            Ok(Some(CliCommand::ReleaseCheck {
                source,
                target,
                asset,
                json,
            }))
        }
        "debloat" => {
            let Some(sub) = raw.get(1) else {
                return Err(
                    "Missing subcommand for `debloat` (expected: status, presets, plan, apply, import, undo, export)"
                        .into(),
                );
            };
            match sub.to_ascii_lowercase().as_str() {
                "status" => {
                    let json = raw.get(2).is_some_and(|a| a == "--json");
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Status { json },
                    }))
                }
                "presets" => Ok(Some(CliCommand::Debloat {
                    action: DebloatCliAction::Presets,
                })),
                "plan" => {
                    let mut preset_id = None;
                    let mut profile_path = None;
                    let mut json = false;
                    let mut idx = 2;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--preset" => {
                                preset_id = Some(
                                    raw.get(idx + 1)
                                        .ok_or("--preset requires a preset ID")?
                                        .clone(),
                                );
                                idx += 2;
                            }
                            "--profile" => {
                                profile_path = Some(PathBuf::from(
                                    raw.get(idx + 1)
                                        .ok_or("--profile requires a .toml file path")?,
                                ));
                                idx += 2;
                            }
                            "--json" => {
                                json = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!(
                                    "Unknown argument for `debloat plan`: {other}"
                                ));
                            }
                        }
                    }
                    if preset_id.is_some() && profile_path.is_some() {
                        return Err("Pass either --preset or --profile, not both.".into());
                    }
                    if preset_id.is_none() && profile_path.is_none() {
                        preset_id = Some("safe-recommended".to_string());
                    }
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Plan {
                            preset_id,
                            profile_path,
                            json,
                        },
                    }))
                }
                "apply" => {
                    let mut preset_id = None;
                    let mut profile_path = None;
                    let mut create_restore_point = true;
                    let mut yes = false;
                    let mut idx = 2;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--preset" => {
                                preset_id = Some(
                                    raw.get(idx + 1)
                                        .ok_or("--preset requires a preset ID")?
                                        .clone(),
                                );
                                idx += 2;
                            }
                            "--profile" => {
                                profile_path = Some(PathBuf::from(
                                    raw.get(idx + 1)
                                        .ok_or("--profile requires a .toml file path")?,
                                ));
                                idx += 2;
                            }
                            "--no-restore-point" => {
                                create_restore_point = false;
                                idx += 1;
                            }
                            "--yes" | "-y" => {
                                yes = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!(
                                    "Unknown argument for `debloat apply`: {other}"
                                ));
                            }
                        }
                    }
                    if preset_id.is_some() && profile_path.is_some() {
                        return Err("Pass either --preset or --profile, not both.".into());
                    }
                    if preset_id.is_none() && profile_path.is_none() {
                        return Err(
                            "`debloat apply` requires --preset <id> or --profile <file.toml>."
                                .into(),
                        );
                    }
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Apply {
                            preset_id,
                            profile_path,
                            create_restore_point,
                            yes,
                        },
                    }))
                }
                "import" => {
                    let path = raw
                        .get(2)
                        .ok_or("`debloat import` requires a profile .toml file path")?;
                    let mut apply = false;
                    let mut yes = false;
                    let mut idx = 3;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--apply" => {
                                apply = true;
                                idx += 1;
                            }
                            "--dry-run" => {
                                apply = false;
                                idx += 1;
                            }
                            "--yes" | "-y" => {
                                yes = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!(
                                    "Unknown argument for `debloat import`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Import {
                            path: PathBuf::from(path),
                            apply,
                            yes,
                        },
                    }))
                }
                "undo" => {
                    let snapshot_id = match raw.get(2).map(String::as_str) {
                        None | Some("--latest") => None,
                        Some(id) => Some(id.to_string()),
                    };
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Undo { snapshot_id },
                    }))
                }
                "export" => {
                    let path = raw
                        .get(2)
                        .ok_or("`debloat export` requires an output .toml path")?;
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Export {
                            out_path: PathBuf::from(path),
                        },
                    }))
                }
                other => Err(format!("Unknown `debloat` subcommand: {other}")),
            }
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
           altair [COMMAND]\n\
         \n\
         COMMANDS:\n\
           ui, launch                               Launch or foreground the Altair GUI window\n\
           check                                    Check for pending updates across enabled providers (network)\n\
           list [--updates] [--source <p>] [--json] List unified local installed apps (or remote updates)\n\
           favorites [--json] [--export <file.toml>] [--force]\n\
                                                    List or export unified favorites bundle\n\
           release-check --source <gitlab|gitea|itchio|dolphin> --id <target> [--asset <pat>] [--json]\n\
                                                    Query latest release metadata from external hosts\n\
           sync [--url <manifest_url>]              Sync remote altair-catalog and Scoop buckets (network)\n\
           update [--all | --id <package_id>]       Run pending updates headlessly (network; may elevate)\n\
           export [--format toml|winget-json|ps1] [--out <file>]\n\
                                                    Export installed applications\n\
           debloat status [--json]                  Show cleanliness score, OS build & bloat count\n\
           debloat presets                          List curated Windows debloat presets\n\
           debloat plan [--preset <id> | --profile <file>] [--json]\n\
                                                    Dry-run diff preview (zero writes)\n\
           debloat apply (--preset <id> | --profile <file>) [--no-restore-point] [--yes]\n\
                                                    Snapshot, apply, and verify debloat changes (Admin)\n\
           debloat import <file.toml> [--dry-run | --apply] [--yes]\n\
                                                    Validate/preview (or apply) a saved profile\n\
           debloat undo [--latest | <snapshot_id>]  Roll back a saved debloat snapshot (Admin)\n\
           debloat export <file.toml>               Export applied tweaks as portable profile\n\
           help, --help                             Show this help output\n\
         \n\
         ACCEPTED --source VALUES:\n\
           winget, msstore (store), scoop, choco (chocolatey), github (gh),\n\
           npm, pipx, uv (uv-tool), dotnet (dotnet-tool), cargo,\n\
           psgallery (powershell), bun, pip, vcpkg, unknown (folder, unmanaged)\n\
         \n\
         OUTPUT CONTRACT:\n\
           --json writes ONLY machine-readable JSON to stdout; warnings & errors go to stderr.\n\
           `altair list` runs a local unified scan (Registry, GitHub portable receipts,\n\
           multi-drive & custom folders, and pinned apps). Pass --updates to query providers.\n\
           `release-check --source itchio` tracks version/date only (browser download required).\n\
         \n\
         EXAMPLES:\n\
           altair list --json\n\
           altair list --source github --json\n\
           altair list --updates --source winget\n\
           altair favorites --json\n\
           altair favorites --export favs.toml --force\n\
           altair release-check --source gitlab --id group/project --json\n\
           altair release-check --source gitea --id codeberg.org/owner/repo --json\n\
           altair release-check --source dolphin --id beta --json\n\
         \n\
         EXIT CODES:\n\
           0  Success / up to date (including empty results)\n\
           1  Operation failed\n\
           2  Invalid CLI arguments, source filter, or package identifier\n\
           3  Provider unavailable or unsupported operation\n\
           4  Partial batch update failure\n\
         \n\
         GUI FLAGS:\n\
           --open-window / --minimized / --background-check / --open-uri <altair://...>",
        env!("CARGO_PKG_VERSION")
    );
}

/// Spawns the sibling GUI binary (`altair.exe`) detached with `args` when invoked from `altair.com`.
#[allow(dead_code)]
pub fn spawn_sibling_gui(args: &[String]) -> i32 {
    let Ok(curr) = std::env::current_exe() else {
        eprintln!("Failed to resolve Altair executable directory.");
        flush_stdio();
        return 1;
    };
    let gui_exe = curr.with_file_name("altair.exe");
    if !gui_exe.is_file() {
        eprintln!(
            "Could not find GUI executable alongside CLI wrapper: {}",
            gui_exe.display()
        );
        flush_stdio();
        return 3;
    }
    let effective: Vec<String> = if args.is_empty() {
        vec!["--open-window".to_string()]
    } else {
        args.to_vec()
    };
    match std::process::Command::new(&gui_exe)
        .args(&effective)
        .spawn()
    {
        Ok(_) => 0,
        Err(err) => {
            eprintln!("Failed to launch {}: {err}", gui_exe.display());
            flush_stdio();
            1
        }
    }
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

/// Runs headless CLI mode for an explicit argument iterator; when `attach_console` is true,
/// attaches to a parent Windows terminal if launched from the GUI binary.
pub fn run_cli_with_args<I, S>(args: I, attach_console: bool) -> Option<i32>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let parsed = match parse_cli_args(args) {
        Ok(Some(CliCommand::LaunchUi)) => {
            if !attach_console {
                return Some(spawn_sibling_gui(&[]));
            }
            return None;
        }
        Ok(Some(cmd)) => cmd,
        Ok(None) => return None,
        Err(err) => {
            if attach_console {
                attach_parent_console_if_present();
            }
            eprintln!("altair error: {err}");
            flush_stdio();
            return Some(2);
        }
    };

    if attach_console {
        attach_parent_console_if_present();
    }
    if matches!(parsed, CliCommand::Help) {
        print_help();
        flush_stdio();
        return Some(0);
    }

    let Ok(paths) = AppPaths::resolve() else {
        eprintln!("Failed to resolve Altair application paths.");
        flush_stdio();
        return Some(1);
    };
    let settings = {
        let outcome = AltairSettings::load_with_recovery(&paths.config_path());
        if let Some(warn) = &outcome.recovery_warning {
            eprintln!("[altair warn] {warn}");
        }
        outcome.settings
    };
    altair_pm::set_tool_custom_paths(settings.tool_custom_paths.clone());
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("Failed to initialize async runtime: {err}");
            flush_stdio();
            return Some(1);
        }
    };

    let code = rt.block_on(async move {
        match parsed {
            CliCommand::Help | CliCommand::LaunchUi => 0,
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
                let url = if let Some(u) = manifest_url {
                    u
                } else if let Some(custom) = settings.catalog_manifest_url.clone() {
                    custom
                } else if settings.use_official_catalog {
                    DEFAULT_CATALOG_MANIFEST_URL.to_string()
                } else {
                    eprintln!(
                        "Official Altair Catalog is disabled in settings and no custom --manifest URL was provided."
                    );
                    return 1;
                };
                let http = build_cli_http_client(settings.proxy_url.as_deref());
                let outcome = sync_catalog_into_db(
                    &http,
                    &url,
                    settings.synced_catalog_version.as_deref(),
                    &db,
                    &paths.catalog_db_path(),
                )
                .await;
                if settings.enable_scoop && ScoopProvider::new().is_available().await {
                    match ScoopProvider::refresh_buckets().await {
                        Ok(()) => println!("Refreshed Scoop buckets."),
                        Err(err) => eprintln!(
                            "Warning: Scoop bucket refresh failed: {}",
                            concise_error(&err)
                        ),
                    }
                }
                match outcome {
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
            CliCommand::Check => match query_all_enabled_updates(&settings).await {
                Ok(updates) => {
                    let actionable: Vec<_> = filter_actionable_updates(&settings, updates);
                    if actionable.is_empty() {
                        println!("All packages are up to date.");
                    } else {
                        println!("{} update(s) available:", actionable.len());
                        for u in actionable {
                            println!(
                                "  - [{}] {} ({}): {} -> {}",
                                u.source.display_name(),
                                u.name,
                                u.package_id,
                                u.current_version,
                                u.available_version
                            );
                        }
                    }
                    0
                }
                Err(err) => {
                    eprintln!("Update check failed: {}", concise_error(&err));
                    exit_code_for_error(&err)
                }
            },
            CliCommand::List {
                updates_only,
                source,
                json,
            } => {
                if updates_only {
                    match query_all_enabled_updates(&settings).await {
                        Ok(updates) => {
                            let filtered: Vec<_> = filter_actionable_updates(&settings, updates)
                                .into_iter()
                                .filter(|u| {
                                    source
                                        .as_deref()
                                        .is_none_or(|s| source_matches_cli_filter(u.source, s))
                                })
                                .collect();
                            if json {
                                let rows: Vec<serde_json::Value> = filtered
                                    .iter()
                                    .map(|u| {
                                        serde_json::json!({
                                            "source": canonical_source_slug(u.source),
                                            "source_label": u.source.display_name(),
                                            "name": u.name,
                                            "id": u.package_id,
                                            "current_version": u.current_version,
                                            "available_version": u.available_version,
                                        })
                                    })
                                    .collect();
                                match serde_json::to_string_pretty(&rows) {
                                    Ok(text) => println!("{text}"),
                                    Err(err) => {
                                        eprintln!("JSON serialization failed: {err}");
                                        return 1;
                                    }
                                }
                            } else if filtered.is_empty() {
                                println!("No matching pending updates.");
                            } else {
                                for u in filtered {
                                    println!(
                                        "[{}] {} ({}): {} -> {}",
                                        u.source.display_name(),
                                        u.name,
                                        u.package_id,
                                        u.current_version,
                                        u.available_version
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
                } else {
                    match collect_unified_local_inventory(&settings).await {
                        Ok(scan_res) => {
                            if !scan_res.summary.complete {
                                eprintln!(
                                    "Warning: local folder scan was partial ({} unavailable, {} limited, {} access error(s)).",
                                    scan_res.summary.roots_unavailable,
                                    scan_res.summary.roots_limited,
                                    scan_res.summary.access_errors
                                );
                            }
                            let filtered: Vec<_> = scan_res
                                .apps
                                .into_iter()
                                .filter(|a| {
                                    source
                                        .as_deref()
                                        .is_none_or(|s| source_matches_cli_filter(a.source, s))
                                })
                                .collect();
                            if json {
                                let rows: Vec<serde_json::Value> = filtered
                                    .iter()
                                    .map(|a| {
                                        serde_json::json!({
                                            "source": canonical_source_slug(a.source),
                                            "source_label": a.source.display_name(),
                                            "name": a.name,
                                            "id": a.effective_package_id(),
                                            "version": a.installed_version,
                                            "install_location": a.install_location,
                                            "detection_origin": a.detection_origin().as_cli_value(),
                                            "detection_confidence": a.detection_confidence().as_cli_value(),
                                        })
                                    })
                                    .collect();
                                match serde_json::to_string_pretty(&rows) {
                                    Ok(text) => println!("{text}"),
                                    Err(err) => {
                                        eprintln!("JSON serialization failed: {err}");
                                        return 1;
                                    }
                                }
                            } else if filtered.is_empty() {
                                println!("No matching installed applications found.");
                            } else {
                                for a in filtered {
                                    println!(
                                        "[{}] {} ({}) v{} [{}]",
                                        a.source.display_name(),
                                        a.name,
                                        a.effective_package_id(),
                                        a.installed_version,
                                        a.detection_origin().display_label()
                                    );
                                }
                            }
                            0
                        }
                        Err(err) => {
                            eprintln!("Installed inventory scan failed: {}", concise_error(&err));
                            1
                        }
                    }
                }
            }
            CliCommand::Favorites {
                export_path,
                json,
                force,
            } => {
                if let Some(path) = export_path {
                    if path.exists() && !force {
                        eprintln!(
                            "Refusing to overwrite existing file: {} (pass --force to overwrite).",
                            path.display()
                        );
                        return 1;
                    }
                    let bundle = altair_core::AltairBundle::from_favorites(
                        "Altair Favorites",
                        &settings.favorite_apps,
                    );
                    if let Err(err) = bundle.save_to_file(&path) {
                        eprintln!("Failed to export favorites: {err}");
                        return 1;
                    }
                    if json {
                        let out = serde_json::json!({
                            "exported": settings.favorite_apps.len(),
                            "path": path.display().to_string(),
                        });
                        println!("{out}");
                    } else {
                        println!(
                            "Exported {} favorite(s) to {}",
                            settings.favorite_apps.len(),
                            path.display()
                        );
                    }
                } else if json {
                    let rows: Vec<serde_json::Value> = settings
                        .favorite_apps
                        .iter()
                        .map(|fav| {
                            let src = fav
                                .preferred_source
                                .map(canonical_source_slug)
                                .unwrap_or("auto");
                            serde_json::json!({
                                "name": fav.display_name,
                                "id": fav.package_id.as_deref().unwrap_or(&fav.canonical_key),
                                "canonical_key": fav.canonical_key,
                                "source": src,
                            })
                        })
                        .collect();
                    match serde_json::to_string_pretty(&rows) {
                        Ok(text) => println!("{text}"),
                        Err(err) => {
                            eprintln!("JSON serialization failed: {err}");
                            return 1;
                        }
                    }
                } else if settings.favorite_apps.is_empty() {
                    println!("No favorite apps saved yet.");
                } else {
                    println!("{} favorite app(s):", settings.favorite_apps.len());
                    for fav in &settings.favorite_apps {
                        let src = fav
                            .preferred_source
                            .map(|s| s.display_name())
                            .unwrap_or("Auto");
                        let pkg = fav.package_id.as_deref().unwrap_or(&fav.canonical_key);
                        println!("  - [{src}] {} ({pkg})", fav.display_name);
                    }
                }
                0
            }
            CliCommand::ReleaseCheck {
                source,
                target,
                asset,
                json,
            } => {
                let client = build_cli_http_client(settings.proxy_url.as_deref());
                match altair_pm::fetch_external_release(&client, source, &target, asset.as_deref())
                    .await
                {
                    Ok(info) => {
                        if json {
                            match serde_json::to_string_pretty(&info) {
                                Ok(text) => println!("{text}"),
                                Err(err) => {
                                    eprintln!("JSON serialization failed: {err}");
                                    return 1;
                                }
                            }
                        } else {
                            println!(
                                "[{}] {} — latest version: {}",
                                info.source.display_name(),
                                info.target,
                                info.version
                            );
                            if let Some(date) = &info.published_at {
                                println!("  Published: {date}");
                            }
                            if let Some(page) = &info.page_url {
                                println!("  Page:      {page}");
                            }
                            if info.download_mode == altair_pm::ExternalDownloadMode::BrowserOnly {
                                println!(
                                    "  Download:  Browser only (open the release page to download)"
                                );
                            } else {
                                let win_assets: Vec<_> =
                                    info.assets.iter().filter(|a| a.is_windows).collect();
                                println!(
                                    "  Assets:    {} total ({} Windows)",
                                    info.assets.len(),
                                    win_assets.len()
                                );
                                for a in win_assets.iter().take(5) {
                                    println!("    - {} ({})", a.name, a.url);
                                }
                            }
                            if let Some(notes) = &info.notes {
                                let preview: String = notes.lines().next().unwrap_or("").chars().take(120).collect();
                                if !preview.is_empty() {
                                    println!("  Notes:     {preview}");
                                }
                            }
                        }
                        0
                    }
                    Err(err) => {
                        eprintln!("release-check failed: {err}");
                        1
                    }
                }
            }
            CliCommand::Update { package_id, all } => {
                let targets: Vec<(PackageSourceKind, String)> = if let Some(id) = package_id {
                    let (explicit_source, clean) = match parse_cli_target_spec(&id) {
                        Ok(parsed) => parsed,
                        Err(err) => {
                            eprintln!("altair error: {err}");
                            return 2;
                        }
                    };
                    let source = match explicit_source {
                        Some(src) => src,
                        None => detect_cli_target_source(&settings, &clean).await,
                    };
                    vec![(source, clean)]
                } else if all {
                    match query_all_enabled_updates(&settings).await {
                        Ok(list) => filter_actionable_updates(&settings, list)
                            .into_iter()
                            .map(|u| (u.source, u.package_id))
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

                let mut succeeded = 0usize;
                let mut failed = 0usize;
                let mut last_err_code = 1;
                for (source, id) in targets {
                    if altair_core::is_altair_target(Some(source), &id) {
                        println!(
                            "Skipping self-update for running Altair executable ({id}). \
                             Run `winget upgrade Mayank.Altair` / `scoop update altair` directly or update from the Altair GUI."
                        );
                        continue;
                    }
                    println!("Updating [{}] {id}...", source.display_name());
                    let eff = settings.effective_package_options(&id);
                    let snap = (eff.no_desktop_shortcut || eff.no_start_menu_shortcuts)
                        .then(altair_pm::capture_shortcut_snapshot);
                    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
                    tokio::spawn(async move {
                        while let Some(ev) = rx.recv().await {
                            if let altair_pm::ProgressEvent::LogLine(line) = ev {
                                println!("  {line}");
                            }
                        }
                    });
                    let op_res = match source {
                        PackageSourceKind::MsStore => {
                            MsStoreProvider::new().upgrade(&id, tx).await
                        }
                        PackageSourceKind::Scoop => ScoopProvider::new().upgrade(&id, tx).await,
                        PackageSourceKind::Chocolatey => {
                            ChocoProvider::new().upgrade(&id, tx).await
                        }
                        PackageSourceKind::Npm => NpmProvider::new().upgrade(&id, tx).await,
                        PackageSourceKind::Pipx => PipxProvider::new().upgrade(&id, tx).await,
                        PackageSourceKind::UvTool => UvToolProvider::new().upgrade(&id, tx).await,
                        PackageSourceKind::DotNet => {
                            DotNetToolProvider::new().upgrade(&id, tx).await
                        }
                        PackageSourceKind::Cargo => CargoProvider::new().upgrade(&id, tx).await,
                        PackageSourceKind::PowerShellGallery => {
                            PowerShellGalleryProvider::new().upgrade(&id, tx).await
                        }
                        PackageSourceKind::Bun => BunProvider::new().upgrade(&id, tx).await,
                        PackageSourceKind::Pip => PipProvider::new().upgrade(&id, tx).await,
                        PackageSourceKind::Vcpkg => VcpkgProvider::new().upgrade(&id, tx).await,
                        _ => {
                            WingetProvider
                                .upgrade_with_options(&id, eff.scope, false, false, tx)
                                .await
                        }
                    };
                    match op_res {
                        Ok(()) => {
                            if let Some(s) = snap {
                                let _ = altair_pm::prune_new_shortcuts(
                                    &s,
                                    eff.no_desktop_shortcut,
                                    eff.no_start_menu_shortcuts,
                                );
                            }
                            succeeded += 1;
                        }
                        Err(err) => {
                            eprintln!("Failed to update {id}: {}", concise_error(&err));
                            last_err_code = exit_code_for_error(&err);
                            failed += 1;
                        }
                    }
                }
                if failed == 0 {
                    0
                } else if succeeded > 0 {
                    4
                } else {
                    last_err_code
                }
            }
            CliCommand::Export { format, out_path } => {
                let reg = tokio::task::spawn_blocking(scan_registry_installed_apps)
                    .await
                    .unwrap_or_default();
                let mut installed = Vec::new();
                let mut provider_errors: Vec<String> = Vec::new();
                if settings.enable_winget {
                    let wg = WingetProvider;
                    if wg.is_available().await {
                        match wg.list_installed().await {
                            Ok(list) => installed.extend(list),
                            Err(err) => provider_errors
                                .push(format!("WinGet export scan failed: {}", concise_error(&err))),
                        }
                    }
                }
                if settings.enable_msstore {
                    let store = MsStoreProvider::new();
                    if store.is_available().await {
                        match store.list_installed().await {
                            Ok(list) => installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "Microsoft Store export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                if settings.enable_scoop {
                    let scoop = ScoopProvider::new();
                    if scoop.is_available().await {
                        match scoop.list_installed().await {
                            Ok(list) => installed.extend(list),
                            Err(err) => provider_errors
                                .push(format!("Scoop export scan failed: {}", concise_error(&err))),
                        }
                    }
                }
                if settings.enable_chocolatey {
                    let choco = ChocoProvider::new();
                    if choco.is_available().await {
                        match choco.list_installed().await {
                            Ok(list) => installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "Chocolatey export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                let mut dev_installed = Vec::new();
                if settings.enable_npm {
                    let npm = NpmProvider::new();
                    if npm.is_available().await {
                        match npm.list_installed().await {
                            Ok(list) => dev_installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "npm export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                if settings.enable_pipx {
                    let pipx = PipxProvider::new();
                    if pipx.is_available().await {
                        match pipx.list_installed().await {
                            Ok(list) => dev_installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "pipx export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                if settings.enable_uv_tool {
                    let uv = UvToolProvider::new();
                    if uv.is_available().await {
                        match uv.list_installed().await {
                            Ok(list) => dev_installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "uv export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                if settings.enable_dotnet_tools {
                    let dotnet = DotNetToolProvider::new();
                    if dotnet.is_available().await {
                        match dotnet.list_installed().await {
                            Ok(list) => dev_installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                ".NET global tools export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                if settings.enable_cargo {
                    let cargo = CargoProvider::new();
                    if cargo.is_available().await {
                        match cargo.list_installed().await {
                            Ok(list) => dev_installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "Cargo export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                if settings.enable_psgallery {
                    let psg = PowerShellGalleryProvider::new();
                    if psg.is_available().await {
                        match psg.list_installed().await {
                            Ok(list) => dev_installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "PSGallery export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                if settings.enable_bun {
                    let bun = BunProvider::new();
                    if bun.is_available().await {
                        match bun.list_installed().await {
                            Ok(list) => dev_installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "Bun export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                if settings.enable_pip {
                    let pip = PipProvider::new();
                    if pip.is_available().await {
                        match pip.list_installed().await {
                            Ok(list) => dev_installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "pip export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                if settings.enable_vcpkg {
                    let vcpkg = VcpkgProvider::new();
                    if vcpkg.is_available().await {
                        match vcpkg.list_installed().await {
                            Ok(list) => dev_installed.extend(list),
                            Err(err) => provider_errors.push(format!(
                                "vcpkg export scan failed: {}",
                                concise_error(&err)
                            )),
                        }
                    }
                }
                for warn in &provider_errors {
                    eprintln!("[altair warn] {warn}");
                }
                if installed.is_empty()
                    && dev_installed.is_empty()
                    && !provider_errors.is_empty()
                    && reg.is_empty()
                {
                    eprintln!("Export aborted because enabled package providers failed.");
                    return 1;
                }
                let mut merged = merge_installed_inventory(installed, Vec::new(), reg, &[]);
                merged.extend(dev_installed);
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
            CliCommand::Debloat { action } => run_debloat_cli(action, &paths, &settings).await,
        }
    });

    flush_stdio();
    Some(code)
}

fn build_cli_debloat_plan(
    preset_id: Option<&str>,
    profile_path: Option<&std::path::Path>,
    tweaks: &[altair_core::DebloatTweakDef],
    rules: &[altair_core::BloatAppRule],
    presets: &[altair_core::DebloatPreset],
    backend: &altair_pm::debloat::WindowsDebloatBackend,
) -> std::result::Result<altair_pm::debloat::DebloatExecutionPlan, (i32, String)> {
    use altair_core::{AppClassification, DebloatProfile};
    use altair_pm::debloat::{build_execution_plan, scan_debloat_state, stage_preset};
    use std::collections::{BTreeMap, BTreeSet, HashSet};

    let scan = scan_debloat_state(tweaks, rules, backend);

    if let Some(pid) = preset_id {
        let Some(preset) = presets.iter().find(|p| p.id == pid) else {
            return Err((
                2,
                format!("Unknown preset '{pid}'. Run `altair debloat presets` to list IDs."),
            ));
        };
        let (staged_tweaks, staged_apps) = stage_preset(preset, &scan);
        return Ok(build_execution_plan(
            &preset.name,
            tweaks,
            &staged_tweaks,
            &scan.appx_apps,
            &staged_apps,
            false,
            backend,
        ));
    }

    let Some(path) = profile_path else {
        return Err((2, "Either --preset or --profile must be provided.".into()));
    };
    let raw = std::fs::read_to_string(path).map_err(|err| {
        (
            1,
            format!("Could not read profile {}: {err}", path.display()),
        )
    })?;
    let profile = DebloatProfile::from_toml(&raw)
        .map_err(|err| (2, format!("Invalid profile TOML {}: {err}", path.display())))?;

    let valid_ids: HashSet<&str> = tweaks.iter().map(|t| t.id.as_str()).collect();
    let mut staged_tweaks = BTreeMap::new();
    let mut unknown = 0usize;
    for tid in &profile.enabled_tweak_ids {
        if valid_ids.contains(tid.as_str()) {
            staged_tweaks.insert(tid.clone(), true);
        } else {
            unknown += 1;
            eprintln!("[altair warn] Ignoring unknown tweak ID in profile: {tid}");
        }
    }
    let mut staged_apps = BTreeSet::new();
    for app in &scan.appx_apps {
        if app.is_protected || app.classification != AppClassification::BloatCandidate {
            continue;
        }
        let matched = profile.removed_app_patterns.iter().any(|pat| {
            let p = pat.to_ascii_lowercase();
            let n = app.package.name.to_ascii_lowercase();
            if p.ends_with('.') {
                n.starts_with(&p)
            } else {
                n == p
            }
        });
        if matched {
            staged_apps.insert(app.package.package_full_name.clone());
        }
    }
    if unknown > 0 && staged_tweaks.is_empty() && staged_apps.is_empty() {
        return Err((
            2,
            "Profile contained no valid tweaks or bloat app patterns for this Altair build.".into(),
        ));
    }
    Ok(build_execution_plan(
        &format!("Profile: {}", profile.name),
        tweaks,
        &staged_tweaks,
        &scan.appx_apps,
        &staged_apps,
        false,
        backend,
    ))
}

fn print_cli_debloat_plan(plan: &altair_pm::debloat::DebloatExecutionPlan) {
    println!(
        "Plan '{}': {} user op(s), {} admin op(s)",
        plan.label,
        plan.user_ops.len(),
        plan.admin_ops.len()
    );
    if !plan.warnings.is_empty() {
        let labels: Vec<&str> = plan.warnings.iter().map(|w| w.label()).collect();
        println!("Warnings: {}", labels.join(", "));
    }
    for d in &plan.diffs {
        println!(
            "  [{}]{} {}  ({}: {} -> {})",
            d.risk.label(),
            if d.requires_admin { " [Admin]" } else { "" },
            d.label,
            d.target,
            d.before,
            d.after
        );
    }
    for (target, reason) in &plan.skipped {
        println!("  [Skipped] {target}: {reason}");
    }
    if plan.reboot_recommended {
        println!("Notice: Windows restart is recommended after applying these changes.");
    }
}

async fn execute_cli_debloat_plan(
    plan: &altair_pm::debloat::DebloatExecutionPlan,
    snaps_root: &std::path::Path,
    create_restore_point: bool,
    prefer_pwsh7: bool,
) -> i32 {
    use altair_pm::debloat::{
        DebloatBackend, DebloatSnapshot, OptionalFeatureSnapshotEntry, PlannedOp,
        RegistrySnapshotEntry, RemovedAppxSnapshotEntry, ServiceSnapshotEntry, TaskSnapshotEntry,
        WindowsDebloatBackend, make_snapshot_id, parse_restore_point_sequence,
        planned_op_to_elevated, prune_old_snapshots, save_snapshot,
        update_snapshot_restore_point_seq, verify_single_op,
    };

    let mut snapshot = DebloatSnapshot {
        id: make_snapshot_id(&plan.label),
        label: plan.label.clone(),
        created_at: chrono::Utc::now(),
        restore_point_seq: None,
        reg_backup_path: None,
        registry_entries: Vec::new(),
        service_entries: Vec::new(),
        task_entries: Vec::new(),
        optional_feature_entries: Vec::new(),
        removed_apps: Vec::new(),
    };
    for op in plan.user_ops.iter().chain(plan.admin_ops.iter()) {
        match op {
            PlannedOp::WriteRegistry {
                hive,
                path,
                name,
                before,
                after,
                ..
            } => snapshot.registry_entries.push(RegistrySnapshotEntry {
                hive: *hive,
                path: path.clone(),
                name: name.clone(),
                before: before.clone(),
                after: after.clone(),
            }),
            PlannedOp::SetService {
                name,
                before,
                after,
                ..
            } => snapshot.service_entries.push(ServiceSnapshotEntry {
                name: name.clone(),
                before: *before,
                after: *after,
            }),
            PlannedOp::SetTask {
                task_path,
                before,
                after,
                ..
            } => snapshot.task_entries.push(TaskSnapshotEntry {
                task_path: task_path.clone(),
                before: *before,
                after: *after,
            }),
            PlannedOp::SetOptionalFeature {
                feature_name,
                before,
                after,
                ..
            } => snapshot
                .optional_feature_entries
                .push(OptionalFeatureSnapshotEntry {
                    feature_name: feature_name.clone(),
                    before: *before,
                    after: *after,
                }),
            PlannedOp::RemoveAppx {
                display_name,
                package_name,
                package_full_name,
                reinstall_winget_id,
                reinstall_msstore_id,
                all_users,
                ..
            } => snapshot.removed_apps.push(RemovedAppxSnapshotEntry {
                display_name: display_name.clone(),
                package_name: package_name.clone(),
                package_full_name: package_full_name.clone(),
                reinstall_winget_id: reinstall_winget_id.clone(),
                reinstall_msstore_id: reinstall_msstore_id.clone(),
                all_users: *all_users,
            }),
        }
    }

    if let Err(err) = save_snapshot(snaps_root, &mut snapshot) {
        eprintln!("Aborting: failed to save fail-closed snapshot before apply: {err}");
        return 1;
    }

    let backend = WindowsDebloatBackend::new(prefer_pwsh7);
    let mut succeeded = 0usize;
    let mut failed: Vec<(String, String)> = Vec::new();
    let mut mismatches: Vec<String> = Vec::new();
    let mut rp_message: Option<String> = None;

    for op in &plan.user_ops {
        let res = match op {
            PlannedOp::WriteRegistry {
                hive,
                path,
                name,
                after,
                ..
            } => {
                if matches!(after, altair_core::RegValue::DeleteValue) {
                    backend.delete_registry_value(*hive, path, name)
                } else {
                    backend.write_registry(*hive, path, name, after)
                }
            }
            PlannedOp::RemoveAppx {
                package_full_name,
                package_family_name,
                all_users,
                ..
            } => backend.remove_appx_package(package_full_name, package_family_name, *all_users),
            _ => Ok(()),
        };
        match res {
            Ok(()) => {
                succeeded += 1;
                if let Some(m) = verify_single_op(op, &backend) {
                    mismatches.push(m);
                }
            }
            Err(err) => failed.push(("User-scope op".into(), err.to_string())),
        }
    }

    if !plan.admin_ops.is_empty() {
        let rp_req = create_restore_point.then(|| altair_pm::uninstaller::RestorePointRequest {
            description: format!("Altair Debloater CLI — {}", plan.label),
        });
        if altair_pm::is_running_elevated() {
            if let Some(req) = rp_req {
                let outcome = tokio::task::spawn_blocking(move || {
                    altair_pm::uninstaller::create_restore_point(&req)
                })
                .await
                .ok();
                rp_message = outcome.map(|o| o.message);
            }
            for op in &plan.admin_ops {
                let res = match op {
                    PlannedOp::WriteRegistry {
                        hive,
                        path,
                        name,
                        after,
                        ..
                    } => {
                        if matches!(after, altair_core::RegValue::DeleteValue) {
                            backend.delete_registry_value(*hive, path, name)
                        } else {
                            backend.write_registry(*hive, path, name, after)
                        }
                    }
                    PlannedOp::SetService { name, after, .. } => {
                        backend.set_service_start(name, *after)
                    }
                    PlannedOp::SetTask {
                        task_path, after, ..
                    } => backend.set_scheduled_task_enabled(task_path, *after),
                    PlannedOp::SetOptionalFeature {
                        feature_name,
                        after,
                        ..
                    } => backend.set_optional_feature_enabled(feature_name, *after),
                    PlannedOp::RemoveAppx {
                        package_full_name,
                        package_family_name,
                        all_users,
                        ..
                    } => backend.remove_appx_package(
                        package_full_name,
                        package_family_name,
                        *all_users,
                    ),
                };
                match res {
                    Ok(()) => {
                        succeeded += 1;
                        if let Some(m) = verify_single_op(op, &backend) {
                            mismatches.push(m);
                        }
                    }
                    Err(err) => failed.push(("System op".into(), err.to_string())),
                }
            }
        } else {
            let mut elev_ops = Vec::with_capacity(plan.admin_ops.len());
            let mut elev_plan_indices = Vec::with_capacity(plan.admin_ops.len());
            for (plan_idx, op) in plan.admin_ops.iter().enumerate() {
                if let Some(eop) = planned_op_to_elevated(op) {
                    elev_ops.push(eop);
                    elev_plan_indices.push(plan_idx);
                }
            }
            let (rp_msg, outcomes) = altair_pm::run_elevated_debloat_ops(elev_ops, rp_req).await;
            rp_message = rp_msg;
            for (idx, r) in outcomes {
                match r {
                    Ok(()) => {
                        succeeded += 1;
                        if let Some(&plan_idx) = elev_plan_indices.get(idx)
                            && let Some(op) = plan.admin_ops.get(plan_idx)
                            && let Some(m) = verify_single_op(op, &backend)
                        {
                            mismatches.push(m);
                        }
                    }
                    Err(err) => failed.push((format!("System op #{idx}"), err.to_string())),
                }
            }
        }
    }

    if let Some(ref msg) = rp_message {
        println!("Restore Point: {msg}");
        if let Some(seq) = parse_restore_point_sequence(msg) {
            let _ = update_snapshot_restore_point_seq(snaps_root, &snapshot.id, seq);
        }
    }
    let _ = prune_old_snapshots(snaps_root, 30);

    println!(
        "Applied '{}': {succeeded} succeeded, {} failed, {} verification mismatch(es).",
        plan.label,
        failed.len(),
        mismatches.len()
    );
    println!("Snapshot ID: {}", snapshot.id);
    if let Some(reg_path) = &snapshot.reg_backup_path {
        println!(".reg Backup: {}", reg_path.display());
    }
    for (lbl, err) in &failed {
        eprintln!("  FAILED {lbl}: {err}");
    }
    for m in &mismatches {
        eprintln!("  VERIFY MISMATCH: {m}");
    }
    if plan.restart_explorer {
        println!("Tip: Restart Windows Explorer to immediately reflect taskbar/Start changes.");
    }
    if plan.reboot_recommended {
        println!("Tip: Reboot Windows to complete system-level changes.");
    }
    if failed.is_empty() && mismatches.is_empty() {
        0
    } else {
        4
    }
}

async fn run_debloat_cli(
    action: DebloatCliAction,
    paths: &AppPaths,
    settings: &AltairSettings,
) -> i32 {
    use altair_core::{
        DebloatProfile, RegHive, RegValue, load_embedded_bloat_rules, load_embedded_presets,
        load_embedded_tweaks,
    };
    use altair_pm::debloat::{
        DebloatBackend, WindowsDebloatBackend, list_snapshots, load_snapshot,
        rollback_snapshot_with_backend, scan_debloat_state,
    };

    let tweaks = match load_embedded_tweaks() {
        Ok(t) => t,
        Err(err) => {
            eprintln!("Failed to load debloat tweaks: {err}");
            return 1;
        }
    };
    let rules = load_embedded_bloat_rules().unwrap_or_default();
    let presets = load_embedded_presets().unwrap_or_default();
    let backend = WindowsDebloatBackend::new(settings.prefer_pwsh7);

    match action {
        DebloatCliAction::Presets => {
            for p in &presets {
                println!(
                    "{:<18} [{}]  {} ({} tweaks, {} promo apps)",
                    p.id,
                    p.risk_ceiling.label(),
                    p.name,
                    p.tweak_ids.len(),
                    p.bloat_app_patterns.len()
                );
            }
            0
        }
        DebloatCliAction::Status { json } => {
            let scan = scan_debloat_state(&tweaks, &rules, &backend);
            if json {
                let payload = serde_json::json!({
                    "os": scan.env.os_summary(),
                    "os_build": scan.env.os_build,
                    "mdm_or_domain_managed": scan.env.is_mdm_or_domain_managed,
                    "system_restore_enabled": scan.env.system_restore_enabled,
                    "cleanliness_score": scan.summary.cleanliness_score,
                    "applied_tweaks": scan.summary.applied_tweaks,
                    "total_tweaks": scan.summary.total_tweaks,
                    "bloat_candidates_installed": scan.summary.bloat_candidates_installed,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_default()
                );
            } else {
                println!("OS: {}", scan.env.os_summary());
                println!("Cleanliness Score: {}/100", scan.summary.cleanliness_score);
                println!(
                    "Tweaks Applied: {}/{}",
                    scan.summary.applied_tweaks, scan.summary.total_tweaks
                );
                println!(
                    "Bloat Candidates: {}",
                    scan.summary.bloat_candidates_installed
                );
                println!(
                    "System Restore Enabled: {}",
                    scan.env.system_restore_enabled
                );
                if scan.env.is_mdm_or_domain_managed {
                    println!("Notice: Domain/MDM detected — policy-managed tweaks are locked.");
                }
            }
            0
        }
        DebloatCliAction::Plan {
            preset_id,
            profile_path,
            json,
        } => {
            let plan = match build_cli_debloat_plan(
                preset_id.as_deref(),
                profile_path.as_deref(),
                &tweaks,
                &rules,
                &presets,
                &backend,
            ) {
                Ok(p) => p,
                Err((code, msg)) => {
                    eprintln!("{msg}");
                    return code;
                }
            };
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&plan.diffs).unwrap_or_default()
                );
            } else {
                print_cli_debloat_plan(&plan);
            }
            0
        }
        DebloatCliAction::Apply {
            preset_id,
            profile_path,
            create_restore_point,
            yes,
        } => {
            let plan = match build_cli_debloat_plan(
                preset_id.as_deref(),
                profile_path.as_deref(),
                &tweaks,
                &rules,
                &presets,
                &backend,
            ) {
                Ok(p) => p,
                Err((code, msg)) => {
                    eprintln!("{msg}");
                    return code;
                }
            };
            print_cli_debloat_plan(&plan);
            if plan.is_empty() {
                println!("Nothing to apply — system already matches target state.");
                return 0;
            }
            if plan.requires_advanced_confirm && !yes {
                eprintln!(
                    "Refusing to apply Advanced / All-Users changes without --yes confirmation."
                );
                return 2;
            }
            let snaps_root = paths.debloat_snapshots_dir();
            execute_cli_debloat_plan(
                &plan,
                &snaps_root,
                create_restore_point,
                settings.prefer_pwsh7,
            )
            .await
        }
        DebloatCliAction::Import { path, apply, yes } => {
            let plan = match build_cli_debloat_plan(
                None,
                Some(&path),
                &tweaks,
                &rules,
                &presets,
                &backend,
            ) {
                Ok(p) => p,
                Err((code, msg)) => {
                    eprintln!("{msg}");
                    return code;
                }
            };
            print_cli_debloat_plan(&plan);
            if !apply {
                println!("Dry-run complete. Re-run with `--apply` to execute these changes.");
                return 0;
            }
            if plan.is_empty() {
                println!("Nothing to apply — system already matches imported profile.");
                return 0;
            }
            if plan.requires_advanced_confirm && !yes {
                eprintln!(
                    "Refusing to apply Advanced / All-Users changes without --yes confirmation."
                );
                return 2;
            }
            let snaps_root = paths.debloat_snapshots_dir();
            execute_cli_debloat_plan(&plan, &snaps_root, true, settings.prefer_pwsh7).await
        }
        DebloatCliAction::Undo { snapshot_id } => {
            let snaps_root = paths.debloat_snapshots_dir();
            let target_id = match snapshot_id {
                Some(id) => id,
                None => match list_snapshots(&snaps_root).into_iter().next() {
                    Some(latest) => latest.id,
                    None => {
                        eprintln!("No debloat snapshots found.");
                        return 1;
                    }
                },
            };
            let snap = match load_snapshot(&snaps_root, &target_id) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("Could not load snapshot '{target_id}': {err}");
                    return 1;
                }
            };
            let (reverted, failed_items): (usize, Vec<(String, String)>) =
                if altair_pm::is_running_elevated() {
                    let rb = rollback_snapshot_with_backend(&snap, &backend);
                    (rb.reverted, rb.failed)
                } else {
                    let mut rev = 0usize;
                    let mut errs = Vec::new();
                    let mut elev_ops = Vec::new();
                    for entry in &snap.registry_entries {
                        match entry.hive {
                            RegHive::Hkcu => {
                                let res = match &entry.before {
                                    None | Some(RegValue::DeleteValue) => backend
                                        .delete_registry_value(
                                            entry.hive,
                                            &entry.path,
                                            &entry.name,
                                        ),
                                    Some(prev) => backend.write_registry(
                                        entry.hive,
                                        &entry.path,
                                        &entry.name,
                                        prev,
                                    ),
                                };
                                match res {
                                    Ok(()) => rev += 1,
                                    Err(err) => errs.push((
                                        format!(
                                            "{}\\{} ({})",
                                            entry.hive.display_prefix(),
                                            entry.path,
                                            entry.name
                                        ),
                                        err.to_string(),
                                    )),
                                }
                            }
                            RegHive::Hklm => {
                                elev_ops.push(match &entry.before {
                                    None | Some(RegValue::DeleteValue) => {
                                        altair_pm::ElevatedDebloatOp::DeleteRegistryValue {
                                            hive: entry.hive,
                                            path: entry.path.clone(),
                                            name: entry.name.clone(),
                                        }
                                    }
                                    Some(prev) => altair_pm::ElevatedDebloatOp::SetRegistryValue {
                                        hive: entry.hive,
                                        path: entry.path.clone(),
                                        name: entry.name.clone(),
                                        value: prev.clone(),
                                    },
                                });
                            }
                        }
                    }
                    for svc in &snap.service_entries {
                        elev_ops.push(altair_pm::ElevatedDebloatOp::SetServiceStart {
                            name: svc.name.clone(),
                            mode: svc.before,
                        });
                    }
                    for task in &snap.task_entries {
                        elev_ops.push(altair_pm::ElevatedDebloatOp::SetScheduledTaskEnabled {
                            task_path: task.task_path.clone(),
                            enabled: task.before,
                        });
                    }
                    for feat in &snap.optional_feature_entries {
                        elev_ops.push(altair_pm::ElevatedDebloatOp::SetOptionalFeatureEnabled {
                            feature_name: feat.feature_name.clone(),
                            enabled: feat.before,
                        });
                    }
                    if !elev_ops.is_empty() {
                        let (_, elev_res) =
                            altair_pm::run_elevated_debloat_ops(elev_ops, None).await;
                        for (idx, r) in elev_res {
                            match r {
                                Ok(()) => rev += 1,
                                Err(err) => {
                                    errs.push((format!("System rollback #{idx}"), err.to_string()))
                                }
                            }
                        }
                    }
                    (rev, errs)
                };
            println!(
                "Rolled back snapshot '{}': {reverted} reverted, {} failed.",
                snap.id,
                failed_items.len()
            );
            for (lbl, err) in &failed_items {
                eprintln!("  FAILED {lbl}: {err}");
            }
            if !snap.removed_apps.is_empty() {
                println!(
                    "Removed app(s) recorded in this snapshot (reinstall via Altair GUI or WinGet):"
                );
                for app in &snap.removed_apps {
                    let hint = app
                        .reinstall_winget_id
                        .as_deref()
                        .map(|w| format!("winget install --id {w} --exact"))
                        .or_else(|| {
                            app.reinstall_msstore_id
                                .as_deref()
                                .map(|m| format!("Microsoft Store ID: {m}"))
                        })
                        .unwrap_or_else(|| app.package_name.clone());
                    println!("  - {} ({hint})", app.display_name);
                }
            }
            if failed_items.is_empty() { 0 } else { 4 }
        }
        DebloatCliAction::Export { out_path } => {
            let scan = scan_debloat_state(&tweaks, &rules, &backend);
            let enabled_ids: Vec<String> = scan
                .tweaks
                .iter()
                .filter(|t| t.state.is_applied())
                .map(|t| t.def.id.clone())
                .collect();
            let profile = DebloatProfile {
                schema_version: 1,
                name: "Altair CLI Export".into(),
                created_at_utc: chrono::Utc::now().to_rfc3339(),
                enabled_tweak_ids: enabled_ids,
                removed_app_patterns: Vec::new(),
                notes: None,
            };
            match profile
                .to_toml()
                .and_then(|s| std::fs::write(&out_path, s).map_err(altair_core::AltairError::Io))
            {
                Ok(()) => {
                    println!(
                        "Exported {} applied tweak(s) to {}.",
                        profile.enabled_tweak_ids.len(),
                        out_path.display()
                    );
                    0
                }
                Err(err) => {
                    eprintln!("Export failed: {err}");
                    1
                }
            }
        }
    }
}

fn filter_actionable_updates(
    settings: &AltairSettings,
    updates: Vec<PackageUpdateInfo>,
) -> Vec<PackageUpdateInfo> {
    updates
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
                && (settings.check_edge_updates || !altair_pm::is_os_managed_edge_id(&u.package_id))
                && !(settings.auto_ignore_self_updaters
                    && (altair_pm::is_known_self_updating_id(&u.package_id)
                        || altair_core::is_altair_target(Some(u.source), &u.package_id)))
        })
        .collect()
}

async fn query_all_enabled_updates(
    settings: &AltairSettings,
) -> anyhow::Result<Vec<PackageUpdateInfo>> {
    let mut updates = Vec::new();
    let mut desktop_installed = Vec::new();
    let mut any_available = false;
    let mut errors: Vec<(String, anyhow::Error)> = Vec::new();

    if settings.enable_msstore {
        let store = MsStoreProvider::new();
        if store.is_available().await {
            any_available = true;
            match store.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("Microsoft Store".into(), err)),
            }
        }
    }
    if settings.enable_winget {
        let wg = WingetProvider;
        if wg.is_available().await {
            any_available = true;
            if settings.enable_github_releases
                && let Ok(list) = wg.list_installed().await
            {
                desktop_installed.extend(list);
            }
            match wg.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("WinGet".into(), err)),
            }
        }
    }
    if settings.enable_scoop {
        let scoop = ScoopProvider::new();
        if scoop.is_available().await {
            any_available = true;
            if settings.enable_github_releases
                && let Ok(list) = scoop.list_installed().await
            {
                desktop_installed.extend(list);
            }
            match scoop.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("Scoop".into(), err)),
            }
        }
    }
    if settings.enable_chocolatey {
        let choco = ChocoProvider::new();
        if choco.is_available().await {
            any_available = true;
            if settings.enable_github_releases
                && let Ok(list) = choco.list_installed().await
            {
                desktop_installed.extend(list);
            }
            match choco.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("Chocolatey".into(), err)),
            }
        }
    }
    if settings.enable_npm {
        let npm = NpmProvider::new();
        if npm.is_available().await {
            any_available = true;
            match npm.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("npm".into(), err)),
            }
        }
    }
    if settings.enable_pipx {
        let pipx = PipxProvider::new();
        if pipx.is_available().await {
            any_available = true;
            match pipx.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("pipx".into(), err)),
            }
        }
    }
    if settings.enable_uv_tool {
        let uv = UvToolProvider::new();
        if uv.is_available().await {
            any_available = true;
            match uv.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("uv tool".into(), err)),
            }
        }
    }
    if settings.enable_dotnet_tools {
        let dotnet = DotNetToolProvider::new();
        if dotnet.is_available().await {
            any_available = true;
            match dotnet.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push((".NET global tools".into(), err)),
            }
        }
    }
    if settings.enable_cargo {
        let cargo = CargoProvider::new();
        if cargo.is_available().await {
            any_available = true;
            match cargo.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("Cargo".into(), err)),
            }
        }
    }
    if settings.enable_psgallery {
        let psg = PowerShellGalleryProvider::new();
        if psg.is_available().await {
            any_available = true;
            match psg.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("PSGallery".into(), err)),
            }
        }
    }
    if settings.enable_bun {
        let bun = BunProvider::new();
        if bun.is_available().await {
            any_available = true;
            match bun.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("Bun".into(), err)),
            }
        }
    }
    if settings.enable_pip {
        let pip = PipProvider::new();
        if pip.is_available().await {
            any_available = true;
            match pip.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("pip".into(), err)),
            }
        }
    }
    if settings.enable_vcpkg {
        let vcpkg = VcpkgProvider::new();
        if vcpkg.is_available().await {
            any_available = true;
            match vcpkg.list_updates().await {
                Ok(list) => updates.extend(list),
                Err(err) => errors.push(("vcpkg".into(), err)),
            }
        }
    }

    if settings.enable_github_releases {
        desktop_installed.extend(scan_portable_github_apps());
        let reg = tokio::task::spawn_blocking(scan_registry_installed_apps)
            .await
            .unwrap_or_default();
        let mut merged = merge_installed_inventory(desktop_installed, updates.clone(), reg, &[]);
        let targets = collect_github_check_targets(&merged, settings);
        if !targets.is_empty() {
            any_available = true;
            let http = build_cli_http_client(settings.proxy_url.as_deref());
            let cfg = GitHubClientConfig::from_saved_credentials();
            let sem = Arc::new(tokio::sync::Semaphore::new(4));
            let mut set = tokio::task::JoinSet::new();
            for t in targets {
                let http_c = http.clone();
                let cfg_c = cfg.clone();
                let sem_c = sem.clone();
                set.spawn(async move {
                    let _permit = sem_c.acquire().await.ok();
                    let res = check_github_repo_update_with_config(
                        &http_c,
                        &t.repo,
                        &t.installed_version,
                        &cfg_c,
                    )
                    .await;
                    (t.pkg_key, res)
                });
            }
            while let Some(joined) = set.join_next().await {
                if let Ok((pkg_key, res)) = joined {
                    if let Err(err) = &res
                        && !matches!(
                            res,
                            Ok(GitHubCheckOutcome::UpToDate { .. })
                                | Ok(GitHubCheckOutcome::UpdateAvailable { .. })
                        )
                    {
                        errors.push((format!("GitHub ({pkg_key})"), anyhow::anyhow!("{err}")));
                    }
                    let _ = apply_github_outcome_to_state(
                        &mut merged,
                        &mut updates,
                        settings,
                        &pkg_key,
                        &res,
                    );
                }
            }
        }
    }

    if !any_available {
        return Err(ProviderError::Unavailable(
            "No enabled package manager or global dev-tool runtime found".into(),
        )
        .into());
    }
    if !errors.is_empty() {
        for (name, err) in &errors {
            eprintln!(
                "[altair warn] {name} update check failed: {}",
                concise_error(err)
            );
        }
        if updates.is_empty() {
            return Err(errors.remove(0).1);
        }
    }
    Ok(updates)
}

const ACCEPTED_CLI_SOURCES: &str = "winget, msstore (store), scoop, choco (chocolatey), github (gh), npm, pipx, uv (uv-tool), dotnet (dotnet-tool), cargo, psgallery (powershell), bun, pip, vcpkg, unknown (folder, unmanaged)";

fn canonical_source_slug(src: PackageSourceKind) -> &'static str {
    match src {
        PackageSourceKind::Winget => "winget",
        PackageSourceKind::MsStore => "msstore",
        PackageSourceKind::Scoop => "scoop",
        PackageSourceKind::Chocolatey => "choco",
        PackageSourceKind::GitHub => "github",
        PackageSourceKind::Npm => "npm",
        PackageSourceKind::Pipx => "pipx",
        PackageSourceKind::UvTool => "uv",
        PackageSourceKind::DotNet => "dotnet",
        PackageSourceKind::Cargo => "cargo",
        PackageSourceKind::PowerShellGallery => "psgallery",
        PackageSourceKind::Bun => "bun",
        PackageSourceKind::Pip => "pip",
        PackageSourceKind::Vcpkg => "vcpkg",
        PackageSourceKind::Unknown => "unknown",
    }
}

fn parse_cli_source_filter(raw: &str) -> std::result::Result<PackageSourceKind, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "winget" => Ok(PackageSourceKind::Winget),
        "msstore" | "store" => Ok(PackageSourceKind::MsStore),
        "scoop" => Ok(PackageSourceKind::Scoop),
        "choco" | "chocolatey" => Ok(PackageSourceKind::Chocolatey),
        "github" | "gh" => Ok(PackageSourceKind::GitHub),
        "npm" => Ok(PackageSourceKind::Npm),
        "pipx" => Ok(PackageSourceKind::Pipx),
        "uv" | "uv-tool" => Ok(PackageSourceKind::UvTool),
        "dotnet" | "dotnet-tool" => Ok(PackageSourceKind::DotNet),
        "cargo" => Ok(PackageSourceKind::Cargo),
        "psgallery" | "powershell" => Ok(PackageSourceKind::PowerShellGallery),
        "bun" => Ok(PackageSourceKind::Bun),
        "pip" => Ok(PackageSourceKind::Pip),
        "vcpkg" => Ok(PackageSourceKind::Vcpkg),
        "unknown" | "folder" | "unmanaged" => Ok(PackageSourceKind::Unknown),
        other => Err(format!(
            "Unknown source filter `{other}`. Accepted values: {ACCEPTED_CLI_SOURCES}"
        )),
    }
}

fn source_matches_cli_filter(src: PackageSourceKind, filter_slug: &str) -> bool {
    canonical_source_slug(src).eq_ignore_ascii_case(filter_slug)
}

/// Collects the unified local installed-app inventory matching the GUI Library pipeline:
/// Registry ARP + GitHub portable receipts across all enabled drives/roots + Scoop local installs
/// + multi-drive/custom scan folders & pinned single-app folders.
async fn collect_unified_local_inventory(
    settings: &AltairSettings,
) -> anyhow::Result<altair_pm::DriveScanResult> {
    let settings_bg = settings.clone();
    let scoop_res = if settings.enable_scoop {
        match altair_pm::ScoopProvider::new().list_installed().await {
            Ok(list) => list,
            Err(err) => {
                tracing::warn!(error = %err, "CLI Scoop local inventory scan unavailable");
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };

    tokio::task::spawn_blocking(move || {
        let drives = altair_pm::list_available_drives();
        let portable_roots = altair_pm::resolve_portable_roots(&settings_bg, &drives);
        let reg = altair_pm::scan_registry_installed_apps();
        let portable_gh = altair_pm::scan_portable_github_apps_in_roots(&portable_roots);

        let checked_hms = chrono::Local::now().format("%H:%M:%S").to_string();
        let mut partitions = vec![altair_pm::ProviderScanPartition {
            source: PackageSourceKind::GitHub,
            diagnostic: altair_pm::ProviderDiagnosticEntry {
                source: PackageSourceKind::GitHub,
                label: "GitHub Portable".to_string(),
                inventory_state: altair_pm::ProviderHealthState::Ready,
                update_state: altair_pm::ProviderHealthState::Ready,
                inventory_count: portable_gh.len(),
                update_count: 0,
                error_summary: None,
                last_checked_hms: Some(checked_hms.clone()),
            },
            installed: portable_gh,
            updates: Vec::new(),
        }];
        if !scoop_res.is_empty() {
            partitions.push(altair_pm::ProviderScanPartition {
                source: PackageSourceKind::Scoop,
                diagnostic: altair_pm::ProviderDiagnosticEntry {
                    source: PackageSourceKind::Scoop,
                    label: "Scoop".to_string(),
                    inventory_state: altair_pm::ProviderHealthState::Ready,
                    update_state: altair_pm::ProviderHealthState::Ready,
                    inventory_count: scoop_res.len(),
                    update_count: 0,
                    error_summary: None,
                    last_checked_hms: Some(checked_hms),
                },
                installed: scoop_res,
                updates: Vec::new(),
            });
        }

        let mut merged = altair_pm::merge_provider_partitions(&partitions, reg, &[], &[], &[]);
        let mut fs_res = altair_pm::scan_custom_and_drive_apps_with_report(
            &settings_bg,
            &drives,
            &merged.installed,
        );
        merged.installed.extend(fs_res.apps);
        merged
            .installed
            .sort_by_key(|a| a.name.to_ascii_lowercase());
        fs_res.apps = merged.installed;
        fs_res
    })
    .await
    .map_err(|join_err| anyhow::anyhow!("Local inventory scan task failed: {join_err}"))
}

fn parse_cli_target_spec(
    raw: &str,
) -> std::result::Result<(Option<PackageSourceKind>, String), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Package ID cannot be empty".into());
    }
    if let Some((prefix, rest)) = trimmed.split_once(':') {
        let source = match prefix.to_ascii_lowercase().as_str() {
            "msstore" | "store" => PackageSourceKind::MsStore,
            "npm" => PackageSourceKind::Npm,
            "pipx" => PackageSourceKind::Pipx,
            "uv" | "uv-tool" => PackageSourceKind::UvTool,
            "dotnet" | "dotnet-tool" => PackageSourceKind::DotNet,
            "cargo" => PackageSourceKind::Cargo,
            "psgallery" | "powershell" => PackageSourceKind::PowerShellGallery,
            "bun" => PackageSourceKind::Bun,
            "pip" => PackageSourceKind::Pip,
            "vcpkg" => PackageSourceKind::Vcpkg,
            "scoop" => PackageSourceKind::Scoop,
            "choco" | "chocolatey" => PackageSourceKind::Chocolatey,
            "winget" => PackageSourceKind::Winget,
            _ => {
                return Err(format!("Unknown source prefix `{prefix}:` in `{trimmed}`"));
            }
        };
        let clean = match source {
            PackageSourceKind::Npm | PackageSourceKind::Bun => {
                validate_npm_package_id(rest).map_err(|e| e.to_string())?
            }
            PackageSourceKind::Pipx | PackageSourceKind::UvTool | PackageSourceKind::Pip => {
                validate_python_tool_name(rest).map_err(|e| e.to_string())?
            }
            PackageSourceKind::DotNet => {
                validate_dotnet_tool_id(rest).map_err(|e| e.to_string())?
            }
            PackageSourceKind::Cargo => validate_cargo_crate_id(rest).map_err(|e| e.to_string())?,
            PackageSourceKind::PowerShellGallery => {
                validate_psgallery_module_id(rest).map_err(|e| e.to_string())?
            }
            PackageSourceKind::Vcpkg => validate_vcpkg_port_id(rest).map_err(|e| e.to_string())?,
            PackageSourceKind::Scoop => {
                match validate_scoop_target(rest).map_err(|e| e.to_string())? {
                    (Some(b), p) => format!("{b}/{p}"),
                    (None, p) => p.to_string(),
                }
            }
            _ => validate_package_identifier(rest, "package ID").map_err(|e| e.to_string())?,
        };
        return Ok((Some(source), clean));
    }

    if trimmed.starts_with('@') {
        let clean = validate_npm_package_id(trimmed).map_err(|e| e.to_string())?;
        return Ok((Some(PackageSourceKind::Npm), clean));
    }
    if trimmed.contains('/') {
        let clean = match validate_scoop_target(trimmed).map_err(|e| e.to_string())? {
            (Some(b), p) => format!("{b}/{p}"),
            (None, p) => p.to_string(),
        };
        return Ok((Some(PackageSourceKind::Scoop), clean));
    }
    let clean = validate_package_identifier(trimmed, "package ID").map_err(|e| e.to_string())?;
    Ok((None, clean))
}

async fn detect_cli_target_source(settings: &AltairSettings, id: &str) -> PackageSourceKind {
    if id.starts_with('@') {
        return PackageSourceKind::Npm;
    }
    if id.contains('/') {
        return PackageSourceKind::Scoop;
    }
    if settings.enable_scoop {
        let scoop = ScoopProvider::new();
        if scoop.is_available().await
            && let Ok(installed) = scoop.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Scoop;
        }
    }
    if settings.enable_chocolatey && !id.contains('.') {
        let choco = ChocoProvider::new();
        if choco.is_available().await
            && let Ok(installed) = choco.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Chocolatey;
        }
    }
    if settings.enable_npm {
        let npm = NpmProvider::new();
        if npm.is_available().await
            && let Ok(installed) = npm.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Npm;
        }
    }
    if settings.enable_pipx {
        let pipx = PipxProvider::new();
        if pipx.is_available().await
            && let Ok(installed) = pipx.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Pipx;
        }
    }
    if settings.enable_uv_tool {
        let uv = UvToolProvider::new();
        if uv.is_available().await
            && let Ok(installed) = uv.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::UvTool;
        }
    }
    if settings.enable_dotnet_tools {
        let dotnet = DotNetToolProvider::new();
        if dotnet.is_available().await
            && let Ok(installed) = dotnet.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::DotNet;
        }
    }
    if settings.enable_cargo {
        let cargo = CargoProvider::new();
        if cargo.is_available().await
            && let Ok(installed) = cargo.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Cargo;
        }
    }
    if settings.enable_bun {
        let bun = BunProvider::new();
        if bun.is_available().await
            && let Ok(installed) = bun.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Bun;
        }
    }
    if settings.enable_psgallery {
        let psg = PowerShellGalleryProvider::new();
        if psg.is_available().await
            && let Ok(installed) = psg.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::PowerShellGallery;
        }
    }
    if settings.enable_pip {
        let pip = PipProvider::new();
        if pip.is_available().await
            && let Ok(installed) = pip.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Pip;
        }
    }
    if settings.enable_vcpkg {
        let vcpkg = VcpkgProvider::new();
        if vcpkg.is_available().await
            && let Ok(installed) = vcpkg.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Vcpkg;
        }
    }
    if settings.enable_msstore {
        let store = MsStoreProvider::new();
        if store.is_available().await
            && let Ok(installed) = store.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::MsStore;
        }
    }
    PackageSourceKind::Winget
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
            parse_cli_args(["altair.com", "ui"]).unwrap(),
            Some(CliCommand::LaunchUi)
        );
        assert_eq!(
            parse_cli_args(["altair.com", "launch"]).unwrap(),
            Some(CliCommand::LaunchUi)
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
        assert_eq!(
            parse_cli_args([
                "altair.exe",
                "list",
                "--updates",
                "--source",
                "winget",
                "--json"
            ])
            .unwrap(),
            Some(CliCommand::List {
                updates_only: true,
                source: Some("winget".into()),
                json: true
            })
        );
        assert_eq!(
            parse_cli_args(["altair.exe", "favorites", "--export", "favs.toml"]).unwrap(),
            Some(CliCommand::Favorites {
                export_path: Some(PathBuf::from("favs.toml")),
                json: false,
                force: false,
            })
        );
        assert_eq!(
            parse_cli_args([
                "altair.exe",
                "favorites",
                "--json",
                "--export",
                "favs.toml",
                "--force"
            ])
            .unwrap(),
            Some(CliCommand::Favorites {
                export_path: Some(PathBuf::from("favs.toml")),
                json: true,
                force: true,
            })
        );
        assert_eq!(
            parse_cli_source_filter("GH").unwrap(),
            PackageSourceKind::GitHub
        );
        assert_eq!(
            parse_cli_source_filter("Chocolatey").unwrap(),
            PackageSourceKind::Chocolatey
        );
        assert!(parse_cli_args(["altair.exe", "list", "--source", "bogus"]).is_err());
        assert!(parse_cli_args(["altair.exe", "list", "--bogus"]).is_err());
        assert!(parse_cli_args(["altair.exe", "favorites", "--export"]).is_err());
        assert!(parse_cli_args(["altair.exe", "update", "--unknown"]).is_err());
        assert!(parse_cli_args(["altair.exe", "export", "--format", "xml"]).is_err());
    }

    #[test]
    fn exit_code_for_error_maps_contract_codes() {
        let invalid: anyhow::Error = ProviderError::InvalidInput("bad id".into()).into();
        assert_eq!(exit_code_for_error(&invalid), 2);

        let unavailable: anyhow::Error = ProviderError::Unavailable("scoop".into()).into();
        assert_eq!(exit_code_for_error(&unavailable), 3);

        let unsupported: anyhow::Error = ProviderError::Unsupported("not supported".into()).into();
        assert_eq!(exit_code_for_error(&unsupported), 3);

        let partial: anyhow::Error = ProviderError::PartialFailure {
            succeeded: 2,
            failed: 1,
            summary: "2 succeeded, 1 failed".into(),
        }
        .into();
        assert_eq!(exit_code_for_error(&partial), 4);

        let cmd_fail: anyhow::Error = ProviderError::CommandFailed {
            program: "winget".into(),
            code: Some(1),
            summary: "failed".into(),
            detail: String::new(),
        }
        .into();
        assert_eq!(exit_code_for_error(&cmd_fail), 1);

        let generic = anyhow::anyhow!("unexpected failure");
        assert_eq!(exit_code_for_error(&generic), 1);
    }

    #[test]
    fn parses_prefixed_and_scoped_cli_targets() {
        assert_eq!(
            parse_cli_target_spec("npm:@typescript/native-preview").unwrap(),
            (
                Some(PackageSourceKind::Npm),
                "@typescript/native-preview".into()
            )
        );
        assert_eq!(
            parse_cli_target_spec("@eslint/js").unwrap(),
            (Some(PackageSourceKind::Npm), "@eslint/js".into())
        );
        assert_eq!(
            parse_cli_target_spec("pipx:black").unwrap(),
            (Some(PackageSourceKind::Pipx), "black".into())
        );
        assert_eq!(
            parse_cli_target_spec("uv:ruff").unwrap(),
            (Some(PackageSourceKind::UvTool), "ruff".into())
        );
        assert_eq!(
            parse_cli_target_spec("dotnet:dotnet-ef").unwrap(),
            (Some(PackageSourceKind::DotNet), "dotnet-ef".into())
        );
        assert_eq!(
            parse_cli_target_spec("extras/lazygit").unwrap(),
            (Some(PackageSourceKind::Scoop), "extras/lazygit".into())
        );
        assert!(parse_cli_target_spec("npm:bad;cmd").is_err());
        assert!(parse_cli_target_spec("unknown:pkg").is_err());
    }

    #[test]
    fn parses_debloat_subcommands() {
        assert_eq!(
            parse_cli_args(["altair", "debloat", "status", "--json"]).unwrap(),
            Some(CliCommand::Debloat {
                action: DebloatCliAction::Status { json: true }
            })
        );
        assert_eq!(
            parse_cli_args(["altair", "debloat", "presets"]).unwrap(),
            Some(CliCommand::Debloat {
                action: DebloatCliAction::Presets
            })
        );
        assert_eq!(
            parse_cli_args(["altair", "debloat", "plan", "--preset", "privacy-no-ai"]).unwrap(),
            Some(CliCommand::Debloat {
                action: DebloatCliAction::Plan {
                    preset_id: Some("privacy-no-ai".into()),
                    profile_path: None,
                    json: false,
                }
            })
        );
        assert_eq!(
            parse_cli_args([
                "altair",
                "debloat",
                "plan",
                "--profile",
                "custom.toml",
                "--json"
            ])
            .unwrap(),
            Some(CliCommand::Debloat {
                action: DebloatCliAction::Plan {
                    preset_id: None,
                    profile_path: Some(PathBuf::from("custom.toml")),
                    json: true,
                }
            })
        );
        assert_eq!(
            parse_cli_args([
                "altair",
                "debloat",
                "apply",
                "--preset",
                "safe-recommended",
                "--no-restore-point",
                "--yes"
            ])
            .unwrap(),
            Some(CliCommand::Debloat {
                action: DebloatCliAction::Apply {
                    preset_id: Some("safe-recommended".into()),
                    profile_path: None,
                    create_restore_point: false,
                    yes: true,
                }
            })
        );
        assert_eq!(
            parse_cli_args(["altair", "debloat", "import", "profile.toml"]).unwrap(),
            Some(CliCommand::Debloat {
                action: DebloatCliAction::Import {
                    path: PathBuf::from("profile.toml"),
                    apply: false,
                    yes: false,
                }
            })
        );
        assert_eq!(
            parse_cli_args([
                "altair",
                "debloat",
                "import",
                "profile.toml",
                "--apply",
                "-y"
            ])
            .unwrap(),
            Some(CliCommand::Debloat {
                action: DebloatCliAction::Import {
                    path: PathBuf::from("profile.toml"),
                    apply: true,
                    yes: true,
                }
            })
        );
        assert_eq!(
            parse_cli_args(["altair", "debloat", "undo", "--latest"]).unwrap(),
            Some(CliCommand::Debloat {
                action: DebloatCliAction::Undo { snapshot_id: None }
            })
        );
        assert_eq!(
            parse_cli_args(["altair", "debloat", "export", "profile.toml"]).unwrap(),
            Some(CliCommand::Debloat {
                action: DebloatCliAction::Export {
                    out_path: PathBuf::from("profile.toml")
                }
            })
        );
        assert!(
            parse_cli_args([
                "altair",
                "debloat",
                "plan",
                "--preset",
                "safe-recommended",
                "--profile",
                "a.toml"
            ])
            .is_err()
        );
        assert!(parse_cli_args(["altair", "debloat", "apply"]).is_err());
        assert!(parse_cli_args(["altair", "debloat", "import"]).is_err());
        assert!(parse_cli_args(["altair", "debloat"]).is_err());
        assert!(parse_cli_args(["altair", "debloat", "unknown"]).is_err());
    }

    #[test]
    fn parses_release_check_args() {
        assert_eq!(
            parse_cli_args([
                "altair",
                "release-check",
                "--source",
                "gitlab",
                "--id",
                "org/app",
                "--json"
            ])
            .unwrap(),
            Some(CliCommand::ReleaseCheck {
                source: altair_pm::ExternalReleaseSource::GitLab,
                target: "org/app".to_string(),
                asset: None,
                json: true,
            })
        );
        assert_eq!(
            parse_cli_args([
                "altair",
                "release-check",
                "--source",
                "codeberg",
                "--id",
                "o/r"
            ])
            .unwrap(),
            Some(CliCommand::ReleaseCheck {
                source: altair_pm::ExternalReleaseSource::Gitea,
                target: "o/r".to_string(),
                asset: None,
                json: false,
            })
        );
        assert_eq!(
            parse_cli_args(["altair", "release-check", "--source", "dolphin"]).unwrap(),
            Some(CliCommand::ReleaseCheck {
                source: altair_pm::ExternalReleaseSource::Dolphin,
                target: "beta".to_string(),
                asset: None,
                json: false,
            })
        );
        assert_eq!(
            parse_cli_args([
                "altair",
                "release-check",
                "--source",
                "itchio",
                "--id",
                "maker.itch.io/game",
                "--asset",
                "win64"
            ])
            .unwrap(),
            Some(CliCommand::ReleaseCheck {
                source: altair_pm::ExternalReleaseSource::ItchIo,
                target: "maker.itch.io/game".to_string(),
                asset: Some("win64".to_string()),
                json: false,
            })
        );
        assert!(parse_cli_args(["altair", "release-check"]).is_err());
        assert!(parse_cli_args(["altair", "release-check", "--source", "gitlab"]).is_err());
        assert!(
            parse_cli_args([
                "altair",
                "release-check",
                "--source",
                "bogus",
                "--id",
                "a/b"
            ])
            .is_err()
        );
    }
}
