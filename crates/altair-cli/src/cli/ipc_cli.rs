use super::{
    CliExecMode, QueueCliAction, canonical_source_slug, exit_code_for_error, parse_cli_target_spec,
};
use crate::ipc_pipe::{IpcClientError, send_control_request};
use altair_catalog::CatalogDb;
use altair_core::{
    AltairSettings, AppPaths, CatalogQuery, InstallScope, IpcCommand, IpcRequest, IpcResponse,
    PackageSourceKind, QueueTaskSummary, TargetArch,
};
use altair_pm::{
    BunProvider, CargoProvider, ChocoProvider, DotNetToolProvider, InstallRequest, MsStoreProvider,
    NpmProvider, PackageProvider, PipProvider, PipxProvider, PowerShellGalleryProvider,
    ProgressEvent, ScoopProvider, UvToolProvider, VcpkgProvider, WingetProvider, concise_error,
    validate_cargo_crate_id, validate_dotnet_tool_id, validate_npm_package_id,
    validate_package_identifier, validate_psgallery_module_id, validate_python_tool_name,
    validate_scoop_target, validate_vcpkg_port_id,
};
use std::time::Duration;

const IPC_REQUEST_TIMEOUT: Duration = Duration::from_secs(6);

fn exit_code_for_client_err(err: &IpcClientError) -> i32 {
    match err {
        IpcClientError::NotRunning => 3,
        IpcClientError::Timeout | IpcClientError::AccessDenied | IpcClientError::Io(_) => 1,
        IpcClientError::Protocol(_) => 2,
    }
}

pub(super) fn validate_id_for_source(
    source: PackageSourceKind,
    raw: &str,
) -> std::result::Result<String, String> {
    match source {
        PackageSourceKind::Npm | PackageSourceKind::Bun => {
            validate_npm_package_id(raw).map_err(|e| e.to_string())
        }
        PackageSourceKind::Pipx | PackageSourceKind::UvTool | PackageSourceKind::Pip => {
            validate_python_tool_name(raw).map_err(|e| e.to_string())
        }
        PackageSourceKind::DotNet => validate_dotnet_tool_id(raw).map_err(|e| e.to_string()),
        PackageSourceKind::Cargo => validate_cargo_crate_id(raw).map_err(|e| e.to_string()),
        PackageSourceKind::PowerShellGallery => {
            validate_psgallery_module_id(raw).map_err(|e| e.to_string())
        }
        PackageSourceKind::Vcpkg => validate_vcpkg_port_id(raw).map_err(|e| e.to_string()),
        PackageSourceKind::Scoop => match validate_scoop_target(raw).map_err(|e| e.to_string())? {
            (Some(bucket), pkg) => Ok(format!("{bucket}/{pkg}")),
            (None, pkg) => Ok(pkg.to_string()),
        },
        _ => validate_package_identifier(raw, "package ID").map_err(|e| e.to_string()),
    }
}

fn print_ipc_response(resp: &IpcResponse, json: bool) -> i32 {
    match resp {
        IpcResponse::Ok {
            message,
            task_id,
            already_queued,
            data,
        } => {
            if json {
                match serde_json::to_string_pretty(resp) {
                    Ok(text) => println!("{text}"),
                    Err(err) => {
                        eprintln!("JSON serialization failed: {err}");
                        return 1;
                    }
                }
            } else {
                println!("{message}");
                if let Some(id) = task_id {
                    let suffix = if *already_queued == Some(true) {
                        " (already queued)"
                    } else {
                        ""
                    };
                    println!("  Task ID: {id}{suffix}");
                }
                if let Some(obj) = data.as_ref().and_then(|d| d.as_object()) {
                    for (k, v) in obj {
                        if matches!(k.as_str(), "id" | "source" | "name") {
                            continue;
                        }
                        println!("  {k}: {v}");
                    }
                }
            }
            0
        }
        IpcResponse::Error { code, message } => {
            eprintln!("altair error: {message}");
            code.to_cli_exit_code()
        }
    }
}

pub(super) fn run_status_cli(json: bool) -> i32 {
    match send_control_request(&IpcRequest::new(IpcCommand::Status), IPC_REQUEST_TIMEOUT) {
        Ok(resp) => print_ipc_response(&resp, json),
        Err(IpcClientError::NotRunning) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "running": false,
                        "message": "Altair GUI is not running.",
                    })
                );
            } else {
                eprintln!("Altair GUI is not running.");
            }
            3
        }
        Err(err) => {
            eprintln!("altair error: {err}");
            exit_code_for_client_err(&err)
        }
    }
}

pub(super) fn run_refresh_cli(check_updates: bool, json: bool) -> i32 {
    let cmd = IpcCommand::RefreshInventory { check_updates };
    match send_control_request(&IpcRequest::new(cmd), IPC_REQUEST_TIMEOUT) {
        Ok(resp) => print_ipc_response(&resp, json),
        Err(err) => {
            eprintln!("altair error: {err}");
            exit_code_for_client_err(&err)
        }
    }
}

pub(super) fn run_queue_cli(action: QueueCliAction, json: bool) -> i32 {
    let cmd = match action {
        QueueCliAction::List => IpcCommand::ListQueue,
        QueueCliAction::Pause => IpcCommand::PauseQueue,
        QueueCliAction::Resume => IpcCommand::ResumeQueue,
        QueueCliAction::Cancel { task_id } => IpcCommand::CancelTask { task_id },
    };
    let is_list = matches!(cmd, IpcCommand::ListQueue);
    match send_control_request(&IpcRequest::new(cmd), IPC_REQUEST_TIMEOUT) {
        Ok(resp) => {
            if is_list
                && !json
                && let IpcResponse::Ok {
                    message,
                    data: Some(val),
                    ..
                } = &resp
                && let Ok(items) = serde_json::from_value::<Vec<QueueTaskSummary>>(val.clone())
            {
                if items.is_empty() {
                    println!("Activity Queue is empty.");
                } else {
                    println!("{message}");
                    for t in items {
                        let pct = (t.progress * 100.0).clamp(0.0, 100.0);
                        println!(
                            "  #{} [{}] {} ({}) — {:?} ({pct:.0}%)",
                            t.id,
                            t.source.display_name(),
                            t.app_name,
                            t.package_id,
                            t.status
                        );
                    }
                }
                return 0;
            }
            print_ipc_response(&resp, json)
        }
        Err(err) => {
            eprintln!("altair error: {err}");
            exit_code_for_client_err(&err)
        }
    }
}

pub(super) fn try_forward_update_all_gui(
    mode: CliExecMode,
    focus: bool,
    json: bool,
) -> Option<i32> {
    if mode == CliExecMode::Headless {
        return None;
    }
    let req = IpcRequest::new(IpcCommand::UpdateAll { focus });
    match send_control_request(&req, IPC_REQUEST_TIMEOUT) {
        Ok(resp) => Some(print_ipc_response(&resp, json)),
        Err(IpcClientError::NotRunning) if mode == CliExecMode::Auto => None,
        Err(err) => {
            eprintln!("altair error: {err}");
            Some(exit_code_for_client_err(&err))
        }
    }
}

fn resolve_headless_install_target(
    paths: &AppPaths,
    settings: &AltairSettings,
    raw_id: &str,
    explicit_source: Option<PackageSourceKind>,
) -> std::result::Result<(PackageSourceKind, String, String), (i32, String)> {
    let (prefix_src, parsed_id) = match explicit_source {
        Some(src) => {
            let clean = validate_id_for_source(src, raw_id).map_err(|e| (2, e))?;
            (Some(src), clean)
        }
        None => parse_cli_target_spec(raw_id).map_err(|e| (2, e))?,
    };

    if let Some(src) = prefix_src {
        if src == PackageSourceKind::Unknown {
            return Err((2, "Cannot install with source `unknown`.".to_string()));
        }
        return Ok((src, parsed_id.clone(), parsed_id));
    }

    // Try local catalog slug / ID resolution before falling back to WinGet.
    if let Ok(db) = CatalogDb::open(&paths.catalog_db_path()) {
        let app_opt = db
            .get_by_slug(&parsed_id.to_ascii_lowercase())
            .ok()
            .flatten()
            .or_else(|| db.find_by_winget_id(&parsed_id).ok().flatten())
            .or_else(|| {
                db.query(&CatalogQuery {
                    text: parsed_id.clone(),
                    limit: 5,
                    ..Default::default()
                })
                .ok()
                .and_then(|rows| {
                    rows.into_iter()
                        .find(|a| a.name.eq_ignore_ascii_case(&parsed_id))
                })
            });
        if let Some(app) = app_opt {
            let pick = if settings.enable_winget
                && let Some(wg) = app.sources.winget
            {
                Some((PackageSourceKind::Winget, wg))
            } else if settings.enable_scoop
                && let Some(sc) = app.sources.scoop
            {
                Some((PackageSourceKind::Scoop, sc))
            } else if settings.enable_chocolatey
                && let Some(ch) = app.sources.choco
            {
                Some((PackageSourceKind::Chocolatey, ch))
            } else {
                app.sources
                    .github_repo
                    .map(|gh| (PackageSourceKind::GitHub, gh))
            };
            if let Some((src, pkg_id)) = pick {
                let clean = validate_id_for_source(src, &pkg_id).map_err(|e| (2, e))?;
                return Ok((src, clean, app.name));
            }
        }
    }

    Ok((PackageSourceKind::Winget, parsed_id.clone(), parsed_id))
}

pub(super) struct CliInstallArgs {
    pub(super) id: String,
    pub(super) source: Option<PackageSourceKind>,
    pub(super) version: Option<String>,
    pub(super) mode: CliExecMode,
    pub(super) focus: bool,
    pub(super) json: bool,
}

pub(super) async fn run_install_cli(
    paths: &AppPaths,
    settings: &AltairSettings,
    args: CliInstallArgs,
) -> i32 {
    let CliInstallArgs {
        id,
        source,
        version,
        mode,
        focus,
        json,
    } = args;
    let (forwarded_source, forwarded_id) = if source.is_some() {
        (source, id.clone())
    } else {
        match parse_cli_target_spec(&id) {
            Ok((src, clean)) => (src, clean),
            Err(err) => {
                eprintln!("altair error: {err}");
                return 2;
            }
        }
    };

    if mode != CliExecMode::Headless {
        let req = IpcRequest::new(IpcCommand::Install {
            id: forwarded_id.clone(),
            source: forwarded_source,
            version: version.clone(),
            focus,
        });
        match send_control_request(&req, IPC_REQUEST_TIMEOUT) {
            Ok(resp) => return print_ipc_response(&resp, json),
            Err(IpcClientError::NotRunning) if mode == CliExecMode::Auto => {
                // Option A: fall through cleanly to headless altair-pm install.
            }
            Err(err) => {
                eprintln!("altair error: {err}");
                return exit_code_for_client_err(&err);
            }
        }
    }

    let (resolved_source, resolved_id, app_name) =
        match resolve_headless_install_target(paths, settings, &forwarded_id, forwarded_source) {
            Ok(target) => target,
            Err((code, msg)) => {
                eprintln!("altair error: {msg}");
                return code;
            }
        };

    if resolved_source == PackageSourceKind::GitHub {
        eprintln!(
            "Headless GitHub Release installs are not supported yet for {app_name} ({resolved_id}). \
             Launch Altair GUI and run `altair install {id} --source github --gui`."
        );
        return 3;
    }

    if !json {
        println!(
            "Installing [{}] {app_name} ({resolved_id})...",
            resolved_source.display_name()
        );
    }

    let eff = settings.effective_package_options(&resolved_id);
    let scope = eff.scope.unwrap_or(InstallScope::User);
    let arch = eff.arch.unwrap_or(TargetArch::Auto);
    let req = InstallRequest {
        package_id: resolved_id.clone(),
        source: resolved_source,
        scope,
        arch,
        interactive: false,
        custom_location: eff.custom_location.clone(),
        custom_args: eff.custom_args.clone(),
        version: version.clone(),
        skip_hash_check: eff.skip_hash_check,
        prefer_portable: eff.prefer_portable,
    };

    let snap = (eff.no_desktop_shortcut || eff.no_start_menu_shortcuts)
        .then(altair_pm::capture_shortcut_snapshot);
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    let quiet = json;
    tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            if !quiet && let ProgressEvent::LogLine(line) = ev {
                println!("  {line}");
            }
        }
    });

    let op_res = match resolved_source {
        PackageSourceKind::MsStore => MsStoreProvider::new().install(&req, tx).await,
        PackageSourceKind::Scoop => ScoopProvider::new().install(&req, tx).await,
        PackageSourceKind::Chocolatey => ChocoProvider::new().install(&req, tx).await,
        PackageSourceKind::Npm => NpmProvider::new().install(&req, tx).await,
        PackageSourceKind::Pipx => PipxProvider::new().install(&req, tx).await,
        PackageSourceKind::UvTool => UvToolProvider::new().install(&req, tx).await,
        PackageSourceKind::DotNet => DotNetToolProvider::new().install(&req, tx).await,
        PackageSourceKind::Cargo => CargoProvider::new().install(&req, tx).await,
        PackageSourceKind::PowerShellGallery => {
            PowerShellGalleryProvider::new().install(&req, tx).await
        }
        PackageSourceKind::Bun => BunProvider::new().install(&req, tx).await,
        PackageSourceKind::Pip => PipProvider::new().install(&req, tx).await,
        PackageSourceKind::Vcpkg => VcpkgProvider::new().install(&req, tx).await,
        _ => WingetProvider.install(&req, tx).await,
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
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "status": "ok",
                        "mode": "headless",
                        "id": resolved_id,
                        "name": app_name,
                        "source": canonical_source_slug(resolved_source),
                        "version": version,
                    })
                );
            } else {
                println!(
                    "Installed [{}] {app_name} ({resolved_id}).",
                    resolved_source.display_name()
                );
            }
            0
        }
        Err(err) => {
            eprintln!("Failed to install {resolved_id}: {}", concise_error(&err));
            exit_code_for_error(&err)
        }
    }
}
