use super::actions::find_deeplink_catalog_slug;
use super::*;
use altair_core::{IpcCommand, IpcErrorCode, IpcResponse, QueueTaskSummary};
use altair_pm::{
    validate_cargo_crate_id, validate_dotnet_tool_id, validate_npm_package_id,
    validate_package_identifier, validate_psgallery_module_id, validate_python_tool_name,
    validate_scoop_target, validate_vcpkg_port_id,
};

fn validate_ipc_package_id(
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

fn source_slug_str(src: PackageSourceKind) -> &'static str {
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

fn catalog_id_for_source(app: &CatalogApp, src: PackageSourceKind) -> Option<String> {
    match src {
        PackageSourceKind::Winget => app.sources.winget.clone(),
        PackageSourceKind::Scoop => app.sources.scoop.clone(),
        PackageSourceKind::Chocolatey => app.sources.choco.clone(),
        PackageSourceKind::GitHub => app.sources.github_repo.clone(),
        _ => None,
    }
}

fn screen_name(screen: &Screen) -> &'static str {
    match screen {
        Screen::Discover => "discover",
        Screen::Browse => "browse",
        Screen::Packs => "packs",
        Screen::AppDetail(_) => "app-detail",
        Screen::Library => "library",
        Screen::Startup => "startup",
        Screen::Cleaner => "cleaner",
        Screen::Debloater => "debloater",
        Screen::Recovery => "recovery",
        Screen::Updates => "updates",
        Screen::Queue => "queue",
        Screen::Logs => "logs",
        Screen::Settings => "settings",
        Screen::Support => "support",
        Screen::About => "about",
    }
}

impl AltairApp {
    /// Handles a validated `ControlPipe` RPC command on the GPUI main thread.
    pub(super) fn handle_ipc_command(
        &mut self,
        cmd: IpcCommand,
        cx: &mut Context<Self>,
    ) -> IpcResponse {
        match cmd {
            IpcCommand::Ping => IpcResponse::ok_with_data(
                "pong",
                serde_json::json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "pid": std::process::id(),
                }),
            ),
            IpcCommand::Status => {
                let active_tasks = self
                    .state
                    .queue
                    .iter()
                    .filter(|t| t.status.is_active())
                    .count();
                IpcResponse::ok_with_data(
                    "Altair GUI is running.",
                    serde_json::json!({
                        "version": env!("CARGO_PKG_VERSION"),
                        "queue_paused": self.state.queue_paused,
                        "active_tasks": active_tasks,
                        "total_tasks": self.state.queue.len(),
                        "pending_updates": self.state.actionable_updates_count(),
                        "is_online": self.state.is_effective_online(),
                        "screen": screen_name(&self.state.screen),
                    }),
                )
            }
            IpcCommand::ListQueue => {
                let items: Vec<QueueTaskSummary> = self
                    .state
                    .queue
                    .iter()
                    .map(QueueTaskSummary::from)
                    .collect();
                match serde_json::to_value(items) {
                    Ok(data) => IpcResponse::ok_with_data(
                        format!("{} task(s) in Activity Queue.", self.state.queue.len()),
                        data,
                    ),
                    Err(err) => IpcResponse::error(
                        IpcErrorCode::Internal,
                        format!("Failed to serialize queue summary: {err}"),
                    ),
                }
            }
            IpcCommand::Install {
                id,
                source,
                version,
                focus,
            } => self.handle_ipc_install(id, source, version, focus, cx),
            IpcCommand::UpdateAll { focus } => {
                if !self.state.is_effective_online() {
                    return IpcResponse::error(
                        IpcErrorCode::Offline,
                        "No internet connection — cannot queue updates.",
                    );
                }
                let pending = self.state.actionable_updates_count();
                if pending == 0 {
                    return IpcResponse::ok_with_data(
                        "All packages are up to date.",
                        serde_json::json!({ "queued": 0 }),
                    );
                }
                if focus {
                    self.restore_from_tray(cx);
                    self.navigate(Screen::Queue, cx);
                }
                self.enqueue_update_all_cx(cx);
                let active_after = self
                    .state
                    .queue
                    .iter()
                    .filter(|t| t.status.is_active())
                    .count();
                IpcResponse::ok_with_data(
                    format!("Queued pending updates ({pending} available)."),
                    serde_json::json!({
                        "pending_updates": pending,
                        "active_tasks": active_after,
                    }),
                )
            }
            IpcCommand::RefreshInventory { check_updates } => {
                self.refresh_installed_inventory(check_updates, cx);
                IpcResponse::ok_with_data(
                    if check_updates {
                        "Started full inventory and update check refresh."
                    } else {
                        "Started local inventory refresh."
                    },
                    serde_json::json!({ "check_updates": check_updates }),
                )
            }
            IpcCommand::PauseQueue => {
                self.set_queue_paused(true, cx);
                IpcResponse::ok("Activity Queue paused.")
            }
            IpcCommand::ResumeQueue => {
                self.set_queue_paused(false, cx);
                IpcResponse::ok("Activity Queue resumed.")
            }
            IpcCommand::CancelTask { task_id } => {
                let Some(task) = self.state.queue.iter().find(|t| t.id == task_id) else {
                    return IpcResponse::error(
                        IpcErrorCode::NotFound,
                        format!("No Activity Queue task found with id {task_id}."),
                    );
                };
                if !task.status.is_active() {
                    return IpcResponse::error(
                        IpcErrorCode::Conflict,
                        format!("Task {task_id} is already finished ({:?}).", task.status),
                    );
                }
                self.cancel_task(task_id, cx);
                IpcResponse::Ok {
                    message: format!("Cancellation requested for task {task_id}."),
                    task_id: Some(task_id),
                    already_queued: None,
                    data: None,
                }
            }
        }
    }

    fn handle_ipc_install(
        &mut self,
        raw_id: String,
        explicit_source: Option<PackageSourceKind>,
        raw_version: Option<String>,
        focus: bool,
        cx: &mut Context<Self>,
    ) -> IpcResponse {
        if !self.state.is_effective_online() {
            return IpcResponse::error(
                IpcErrorCode::Offline,
                "No internet connection — cannot queue install.",
            );
        }

        let clean_version = match raw_version {
            Some(v) => match validate_package_identifier(&v, "version") {
                Ok(clean) => Some(clean),
                Err(err) => {
                    return IpcResponse::error(IpcErrorCode::InvalidRequest, err.to_string());
                }
            },
            None => None,
        };

        let source_hint = explicit_source.map(source_slug_str);
        let curated_app =
            find_deeplink_catalog_slug(&self.state.curated_apps, &raw_id, source_hint)
                .and_then(|slug| self.resolve_catalog_app(&slug));

        let (app_slug, app_name, resolved_source, resolved_pkg_id, no_admin_required) =
            if let Some(app) = curated_app {
                let chosen = match explicit_source {
                    Some(src) => catalog_id_for_source(&app, src)
                        .map(|pkg_id| (src, pkg_id))
                        .or_else(|| Some((src, raw_id.clone()))),
                    None => self.state.resolve_install_source_for_app(&app, false),
                };
                let Some((src, pkg_id)) = chosen else {
                    return IpcResponse::error(
                        IpcErrorCode::NotFound,
                        format!("No enabled install source found for {}.", app.name),
                    );
                };
                let clean_id = match validate_ipc_package_id(src, &pkg_id) {
                    Ok(valid) => valid,
                    Err(err) => return IpcResponse::error(IpcErrorCode::InvalidRequest, err),
                };
                let no_admin = app.no_admin_required || src == PackageSourceKind::Scoop;
                (
                    Some(app.slug.clone()),
                    app.name.clone(),
                    src,
                    clean_id,
                    no_admin,
                )
            } else {
                let Some(src) = explicit_source else {
                    return IpcResponse::error(
                        IpcErrorCode::NotFound,
                        format!(
                            "App `{raw_id}` was not found in the local catalog. Pass --source <provider> to install an uncurated package ID."
                        ),
                    );
                };
                if src == PackageSourceKind::Unknown {
                    return IpcResponse::error(
                        IpcErrorCode::InvalidRequest,
                        "Cannot install with source `unknown`.",
                    );
                }
                let clean_id = match validate_ipc_package_id(src, &raw_id) {
                    Ok(valid) => valid,
                    Err(err) => return IpcResponse::error(IpcErrorCode::InvalidRequest, err),
                };
                let no_admin = src == PackageSourceKind::Scoop || src.is_dev_tool();
                (None, clean_id.clone(), src, clean_id, no_admin)
            };

        if let Some(existing) = self.state.active_task_for_package(
            app_slug.as_deref(),
            &resolved_pkg_id,
            resolved_source,
        ) {
            let task_id = existing.id;
            if focus {
                self.restore_from_tray(cx);
                self.navigate(Screen::Queue, cx);
            }
            return IpcResponse::Ok {
                message: format!("{app_name} is already queued or running."),
                task_id: Some(task_id),
                already_queued: Some(true),
                data: None,
            };
        }

        self.enqueue_detected_installs_cx(
            vec![PendingInstallItem {
                app_slug: app_slug.clone(),
                app_name: app_name.clone(),
                package_id: resolved_pkg_id.clone(),
                source: resolved_source,
                no_admin_required,
                custom_args: None,
                version: clean_version,
            }],
            cx,
        );
        let queued_task_id = self
            .state
            .active_task_for_package(app_slug.as_deref(), &resolved_pkg_id, resolved_source)
            .map(|t| t.id);

        if focus {
            self.restore_from_tray(cx);
            self.navigate(Screen::Queue, cx);
        } else {
            self.push_toast(
                Some("CLI Queue Request"),
                format!("Queued {app_name} ({}).", resolved_source.display_name()),
                Some(ToastLevel::Info),
                cx,
            );
        }
        self.sync_tray_status();

        IpcResponse::Ok {
            message: format!(
                "Queued {app_name} ({resolved_pkg_id}) via {}.",
                resolved_source.display_name()
            ),
            task_id: queued_task_id,
            already_queued: Some(false),
            data: Some(serde_json::json!({
                "id": resolved_pkg_id,
                "source": source_slug_str(resolved_source),
                "name": app_name,
            })),
        }
    }
}
