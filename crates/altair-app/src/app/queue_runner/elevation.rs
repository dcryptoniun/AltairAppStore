use super::super::*;

impl AltairApp {
    pub(in crate::app) fn enqueue_tasks_elevated(
        &mut self,
        source_tasks: Vec<QueueTask>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_tasks_elevated_cx(source_tasks, cx);
    }

    pub(in crate::app) fn enqueue_tasks_elevated_cx(
        &mut self,
        source_tasks: Vec<QueueTask>,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_tasks_elevated_with_feedback(source_tasks, true, cx);
    }

    pub(in crate::app) fn enqueue_tasks_elevated_with_feedback(
        &mut self,
        source_tasks: Vec<QueueTask>,
        emit_feedback: bool,
        cx: &mut Context<Self>,
    ) -> usize {
        let mut queued_tasks: Vec<(u64, String, QueueTaskKind, ElevatedCommandSpec)> = Vec::new();
        let mut first_dup_msg: Option<String> = None;
        for task in source_tasks {
            if task.source == PackageSourceKind::Scoop {
                self.enqueue_package_op_with_options(
                    task.app_slug,
                    task.app_name,
                    task.package_id,
                    task.source,
                    task.kind,
                    false,
                    PackageOpOptions {
                        previous_version: task.previous_version,
                        quiet_queued_toast: !emit_feedback,
                        ..Default::default()
                    },
                    cx,
                );
                continue;
            }
            if let Some(existing) = self.state.active_task_for_package(
                task.app_slug.as_deref(),
                &task.package_id,
                task.source,
            ) {
                if first_dup_msg.is_none() {
                    first_dup_msg = Some(format!(
                        "{} is already queued or running for {}.",
                        existing.kind.label(),
                        task.app_name
                    ));
                }
                continue;
            }
            let effective_opts = self
                .state
                .settings
                .effective_package_options(&task.package_id);
            let scope = effective_opts
                .scope
                .unwrap_or(self.state.settings.install_scope);
            let arch = effective_opts
                .arch
                .unwrap_or(self.state.settings.target_arch);
            let inst = self
                .state
                .find_installed_by_source_and_id(task.source, &task.package_id)
                .or_else(|| self.state.find_installed_by_package_id(&task.package_id));
            let detected_scope = inst.and_then(|a| a.install_scope);
            let detected_msi = inst.is_some_and(|a| a.is_msi());
            let detected_loc = inst.and_then(|a| a.install_location.as_deref());
            let has_explicit_saved_loc = self
                .state
                .settings
                .package_options_for(&task.package_id)
                .or_else(|| {
                    task.app_slug
                        .as_deref()
                        .and_then(|s| self.state.settings.package_options_for(s))
                })
                .and_then(|o| o.custom_location.as_deref())
                .and_then(altair_core::AltairSettings::normalize_location_path)
                .is_some();
            let custom_dir = if task.kind == QueueTaskKind::Update {
                self.state
                    .settings
                    .resolve_effective_update_location(
                        &task.package_id,
                        task.app_slug.as_deref(),
                        detected_loc,
                    )
                    .0
                    .filter(|loc| {
                        has_explicit_saved_loc
                            || altair_pm::is_non_default_install_location(
                                loc,
                                &altair_pm::default_portable_root(),
                            )
                    })
            } else {
                self.state.settings.resolve_new_install_location(
                    &task.package_id,
                    task.app_slug.as_deref(),
                    task.app_slug.as_deref().unwrap_or(&task.app_name),
                )
            };
            let spec = match build_elevated_command_spec(
                &task,
                scope,
                detected_scope,
                detected_msi,
                arch,
                custom_dir,
                effective_opts.custom_args.clone(),
                effective_opts.no_desktop_shortcut && task.kind != QueueTaskKind::Uninstall,
                effective_opts.no_start_menu_shortcuts && task.kind != QueueTaskKind::Uninstall,
            ) {
                Ok(spec) => spec,
                Err(err) => {
                    self.log_audit(
                        AuditCategory::Errors,
                        AuditLevel::Error,
                        "Admin Operation Blocked",
                        Some(&task.app_name),
                        &err,
                    );
                    self.set_status_banner(err.clone(), cx);
                    self.push_toast(
                        Some("Missing Package Manager"),
                        err,
                        Some(ToastLevel::Error),
                        cx,
                    );
                    continue;
                }
            };
            let new_id = self.state.push_task(
                task.app_slug.clone(),
                task.app_name.clone(),
                task.package_id.clone(),
                task.source,
                task.kind,
                task.previous_version.clone(),
            );
            if let Some(note) = &spec.note
                && let Some(queued) = self.state.queue.iter_mut().find(|q| q.id == new_id)
            {
                queued.logs.push(note.clone());
            }
            queued_tasks.push((new_id, task.app_name, task.kind, spec));
        }

        if queued_tasks.is_empty() {
            if emit_feedback {
                let msg = first_dup_msg.unwrap_or_else(|| {
                    "Selected tasks are already queued or running in Queue.".to_string()
                });
                self.set_status_banner(msg.clone(), cx);
                self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Info), cx);
            }
            return 0;
        }
        let queued_count = queued_tasks.len();
        if emit_feedback {
            let msg = if queued_count == 1 {
                format!(
                    "Added {} (Admin) for {} to Activity Queue.",
                    queued_tasks[0].2.label().to_lowercase(),
                    queued_tasks[0].1
                )
            } else {
                format!("Added {queued_count} admin operation(s) to Activity Queue.")
            };
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(Some("Added to Queue"), msg, Some(ToastLevel::Info), cx);
        }
        cx.notify();

        let specs: Vec<ElevatedCommandSpec> =
            queued_tasks.iter().map(|(_, _, _, s)| s.clone()).collect();
        let meta: Vec<(u64, String, QueueTaskKind)> = queued_tasks
            .into_iter()
            .map(|(id, nm, kd, _)| (id, nm, kd))
            .collect();

        let rt = self.state.runtime.clone();
        let gate = self.state.queue_gate.clone();
        let paused_flag = self.queue_paused_flag.clone();
        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let (tx, mut rx) = mpsc::unbounded_channel::<ElevatedBatchEvent>();
        rt.spawn(async move {
            let Some(_permit) = gate.acquire_with_flags(&paused_flag, None).await else {
                return;
            };
            altair_pm::run_elevated_batch(specs, prefer_pwsh7, tx).await;
        });

        cx.spawn(async move |this, cx| {
            let mut succeeded = 0usize;
            let mut failed = 0usize;
            let mut last_error: Option<String> = None;
            let mut last_ui_notify = std::time::Instant::now() - std::time::Duration::from_secs(1);

            while let Some(first_ev) = rx.recv().await {
                let mut batch = vec![first_ev];
                while let Ok(more) = rx.try_recv() {
                    batch.push(more);
                }

                let mut pending_updates: Vec<ElevatedBatchEvent> = Vec::with_capacity(batch.len());
                let mut has_lifecycle_event = false;
                for ev in batch {
                    match &ev {
                        ElevatedBatchEvent::Finished { index, result } => {
                            has_lifecycle_event = true;
                            if let Some((_, name, kind)) = meta.get(*index) {
                                match result {
                                    Ok(()) => succeeded += 1,
                                    Err(e) => {
                                        failed += 1;
                                        last_error = Some(format!(
                                            "{} failed for {name}: {}",
                                            kind.label(),
                                            concise_error(e)
                                        ));
                                    }
                                }
                            }
                        }
                        ElevatedBatchEvent::Started(_) => {
                            has_lifecycle_event = true;
                        }
                        ElevatedBatchEvent::Output(_, _) => {}
                    }
                    pending_updates.push(ev);
                }

                let _ = this.update(cx, |app, cx| {
                    for ev in pending_updates {
                        match ev {
                            ElevatedBatchEvent::Started(idx) => {
                                if let Some((tid, _, _)) = meta.get(idx)
                                    && let Some(t) =
                                        app.state.queue.iter_mut().find(|q| q.id == *tid)
                                {
                                    t.status = QueueTaskStatus::Installing;
                                    t.logs.push(stamp_log_line(
                                        "[admin] Running with Administrator privileges..."
                                            .to_string(),
                                    ));
                                }
                            }
                            ElevatedBatchEvent::Output(idx, pev) => {
                                if let Some((tid, _, _)) = meta.get(idx)
                                    && let Some(t) =
                                        app.state.queue.iter_mut().find(|q| q.id == *tid)
                                {
                                    apply_progress_event_to_task(t, pev);
                                }
                            }
                            ElevatedBatchEvent::Finished { index, result } => {
                                let mut completed_pkg: Option<(String, QueueTaskKind)> = None;
                                if let Some((tid, _, _)) = meta.get(index)
                                    && let Some(t) =
                                        app.state.queue.iter_mut().find(|q| q.id == *tid)
                                {
                                    t.finished_at = Some(Utc::now());
                                    t.speed_mbps = None;
                                    match result {
                                        Ok(()) => {
                                            t.status = QueueTaskStatus::Completed;
                                            t.progress = 100.0;
                                            completed_pkg = Some((t.package_id.clone(), t.kind));
                                            if matches!(
                                                t.kind,
                                                QueueTaskKind::Install
                                                    | QueueTaskKind::Update
                                                    | QueueTaskKind::Adopt
                                            ) {
                                                let key = t.package_id.trim().to_ascii_lowercase();
                                                app.state.installer_host_changes.remove(&key);
                                                app.state.checked_host_versions.remove(&key);
                                                if let Some(new_host) = app
                                                    .state
                                                    .detected_installer_hosts
                                                    .get(&key)
                                                    .cloned()
                                                {
                                                    app.state
                                                        .settings
                                                        .installer_hosts
                                                        .insert(key, new_host);
                                                    app.state.save_settings();
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            t.status = QueueTaskStatus::Failed;
                                            t.error = Some(e.to_string());
                                        }
                                    }
                                }
                                if let Some((_, _, _)) = meta.get(index)
                                    && let Some(finished) = app
                                        .state
                                        .queue
                                        .iter()
                                        .find(|q| q.id == meta[index].0)
                                        .cloned()
                                {
                                    app.state.record_queue_history(&finished);
                                }
                                if let Some((pkg_id, kind)) = completed_pkg {
                                    app.state.mark_package_completed_for_updates(&pkg_id, kind);
                                    app.invalidate_and_rescan_footprint(&pkg_id, cx);
                                }
                            }
                        }
                    }
                    let min_interval = if app.state.screen == Screen::Queue {
                        std::time::Duration::from_millis(180)
                    } else {
                        std::time::Duration::from_millis(350)
                    };
                    if has_lifecycle_event || last_ui_notify.elapsed() >= min_interval {
                        last_ui_notify = std::time::Instant::now();
                        cx.notify();
                    }
                });
            }

            let summary = if meta.len() == 1 {
                if failed == 0 {
                    format!(
                        "Admin {} completed for {}.",
                        meta[0].2.label().to_lowercase(),
                        meta[0].1
                    )
                } else {
                    last_error.unwrap_or_else(|| format!("Admin retry failed for {}.", meta[0].1))
                }
            } else {
                format!("Admin retry finished: {succeeded} succeeded, {failed} failed.")
            };

            let _ = this.update(cx, |app, cx| {
                app.log_audit(
                    AuditCategory::Packages,
                    if failed == 0 {
                        AuditLevel::Success
                    } else {
                        AuditLevel::Error
                    },
                    "Admin Retry Batch",
                    None,
                    &summary,
                );
                app.set_status_banner(summary.clone(), cx);
                app.sync_tray_status();
                if !app.state.has_active_queue_tasks() {
                    app.refresh_installed_inventory(false, cx);
                }
                app.notify_user_for(
                    "Altair Admin Retry",
                    &summary,
                    NotificationTarget::Queue,
                    cx,
                );
                app.maybe_finish_deferred_self_update(cx);
                cx.notify();
            });
        })
        .detach();
        queued_count
    }
}

/// Maps a queued package operation into CLI arguments for single-UAC elevated retry execution.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_elevated_command_spec(
    task: &QueueTask,
    settings_scope: altair_core::InstallScope,
    detected_scope: Option<altair_core::InstallScope>,
    detected_msi: bool,
    arch: altair_core::TargetArch,
    custom_location: Option<String>,
    custom_args: Option<String>,
    skip_desktop_shortcut: bool,
    skip_start_menu_shortcuts: bool,
) -> Result<ElevatedCommandSpec, String> {
    let effective_scope = detected_scope.unwrap_or(settings_scope);
    let req = InstallRequest {
        package_id: task.package_id.clone(),
        source: task.source,
        scope: effective_scope,
        arch,
        interactive: false,
        custom_location,
        custom_args,
        version: task
            .previous_version
            .clone()
            .filter(|_| task.kind == QueueTaskKind::Install),
        skip_hash_check: false,
        prefer_portable: false,
    };
    match task.source {
        PackageSourceKind::Unknown if task.kind == QueueTaskKind::Uninstall => {
            if let Some(raw_guid) = task.package_id.strip_prefix("msi::")
                && let Some(guid) =
                    altair_pm::extract_msi_product_guid(&format!("msiexec.exe /X{raw_guid}"))
            {
                let args = vec![
                    format!("/X{guid}"),
                    "/qn".to_string(),
                    "/norestart".to_string(),
                ];
                return Ok(ElevatedCommandSpec {
                    display_cmd: format!("msiexec.exe {}", args.join(" ")),
                    program: "msiexec.exe".to_string(),
                    args,
                    machine_fallback_args: None,
                    follow_up_args: None,
                    note: None,
                    skip_desktop_shortcut: false,
                    skip_start_menu_shortcuts: false,
                });
            }
            Err(format!(
                "No safe elevated uninstall command available for {}.",
                task.app_name
            ))
        }
        PackageSourceKind::Chocolatey => {
            let choco_exe = altair_pm::resolve_elevated_choco_program()
                .map(|p| p.to_string_lossy().into_owned())
                .ok_or_else(|| {
                    "Chocolatey (choco.exe) was not found in a trusted system folder. Install or repair Chocolatey in Settings → Packages & Dependencies.".to_string()
                })?;
            let subcmd = match task.kind {
                QueueTaskKind::Install | QueueTaskKind::Adopt => "install",
                QueueTaskKind::Update => "upgrade",
                QueueTaskKind::Uninstall => "uninstall",
            };
            let args = vec![
                subcmd.to_string(),
                task.package_id.clone(),
                "-y".to_string(),
                "--no-progress".to_string(),
            ];
            Ok(ElevatedCommandSpec {
                display_cmd: format!("choco {}", args.join(" ")),
                program: choco_exe,
                args,
                machine_fallback_args: None,
                follow_up_args: None,
                note: None,
                skip_desktop_shortcut,
                skip_start_menu_shortcuts,
            })
        }
        _ => {
            let winget_exe = altair_pm::resolve_elevated_winget_program()
                .map(|p| p.to_string_lossy().into_owned())
                .ok_or_else(|| {
                    "WinGet (Microsoft App Installer) was not found in a trusted WindowsApps path. Install or repair WinGet in Settings → Packages & Dependencies.".to_string()
                })?;
            let err_lower = task.error.as_deref().unwrap_or("").to_ascii_lowercase();
            let is_tech_mismatch =
                altair_pm::is_clean_upgrade_error(task.error.as_deref(), &task.package_id);
            if task.kind == QueueTaskKind::Update && is_tech_mismatch {
                let uninstall_args = WingetProvider::build_uninstall_args(&task.package_id);
                let install_args = WingetProvider::build_install_args(&req);
                return Ok(ElevatedCommandSpec {
                    display_cmd: format!(
                        "winget {} && winget {}",
                        uninstall_args.join(" "),
                        install_args.join(" ")
                    ),
                    program: winget_exe,
                    args: uninstall_args,
                    machine_fallback_args: None,
                    follow_up_args: Some(install_args),
                    note: Some(
                        "[admin] Clean Upgrade removes the previous installer and installs the new release cleanly. Your app settings & %AppData% files are preserved (leftover deletion is skipped)."
                            .to_string(),
                    ),
                    skip_desktop_shortcut,
                    skip_start_menu_shortcuts,
                });
            }

            let needs_machine = detected_scope == Some(altair_core::InstallScope::Machine)
                || err_lower.contains("already installed for everyone")
                || err_lower.contains("allusers=1");
            let force_allusers = needs_machine
                && (detected_msi
                    || err_lower.contains("allusers=1")
                    || err_lower.contains("already installed for everyone"));
            let scope_arg = if needs_machine {
                Some(altair_core::InstallScope::Machine)
            } else {
                detected_scope
            };
            let args = match task.kind {
                QueueTaskKind::Install | QueueTaskKind::Adopt => {
                    WingetProvider::build_install_args(&req)
                }
                QueueTaskKind::Update => WingetProvider::build_upgrade_args_with_location(
                    &task.package_id,
                    scope_arg,
                    force_allusers,
                    false,
                    req.custom_location.as_deref(),
                ),
                QueueTaskKind::Uninstall => WingetProvider::build_uninstall_args(&task.package_id),
            };
            let machine_fallback_args = if task.kind == QueueTaskKind::Update && !force_allusers {
                Some(WingetProvider::build_upgrade_args_with_location(
                    &task.package_id,
                    Some(altair_core::InstallScope::Machine),
                    true,
                    false,
                    req.custom_location.as_deref(),
                ))
            } else if matches!(task.kind, QueueTaskKind::Install | QueueTaskKind::Adopt) {
                Some(WingetProvider::build_install_args_unscoped(&req))
            } else {
                None
            };
            Ok(ElevatedCommandSpec {
                display_cmd: format!("winget {}", args.join(" ")),
                program: winget_exe,
                args,
                machine_fallback_args,
                follow_up_args: None,
                note: None,
                skip_desktop_shortcut,
                skip_start_menu_shortcuts,
            })
        }
    }
}

/// Applies a streamed provider progress event onto a queued task without mislabeling uninstalls.
pub(super) fn apply_progress_event_to_task(task: &mut QueueTask, ev: ProgressEvent) {
    if !task.status.is_active() {
        return;
    }
    match ev {
        ProgressEvent::Status(status_text) => {
            let lower = status_text.to_ascii_lowercase();
            task.status = if task.kind != QueueTaskKind::Uninstall && lower.contains("downloading")
            {
                QueueTaskStatus::Downloading
            } else {
                QueueTaskStatus::Installing
            };
        }
        ProgressEvent::Progress {
            percent,
            speed_mbps,
        } => {
            task.status = if task.kind == QueueTaskKind::Uninstall {
                QueueTaskStatus::Installing
            } else if percent < 60.0 {
                QueueTaskStatus::Downloading
            } else {
                QueueTaskStatus::Installing
            };
            task.progress = percent;
            task.speed_mbps = speed_mbps;
        }
        ProgressEvent::LogLine(line) => {
            if task.status == QueueTaskStatus::Queued {
                task.status = if task.kind == QueueTaskKind::Uninstall {
                    QueueTaskStatus::Installing
                } else {
                    QueueTaskStatus::Downloading
                };
            }
            task.logs.push(stamp_log_line(line));
        }
    }
}

/// Prefixes a log line with a local wall-clock `[HH:MM:SS]` timestamp when not already stamped.
pub(super) fn stamp_log_line(line: String) -> String {
    let b = line.as_bytes();
    let already_stamped = b.len() >= 11
        && b[0] == b'['
        && b[3] == b':'
        && b[6] == b':'
        && b[9] == b']'
        && b[10] == b' ';
    if already_stamped {
        line
    } else {
        format!("[{}] {line}", chrono::Local::now().format("%H:%M:%S"))
    }
}
