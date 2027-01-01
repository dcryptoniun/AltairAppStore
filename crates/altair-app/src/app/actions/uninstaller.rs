use super::*;
use altair_core::{InstalledApp, PackageSourceKind};
use altair_pm::uninstaller::{
    ConfidenceTier, JunkTarget, QuarantineManifest, RestorePointRequest, UninstallOptions,
    is_shared_runtime_package, list_backup_sessions, purge_expired_quarantine,
    restore_quarantine_session, run_deep_leftover_scan, save_quarantine_manifest,
    scan_program_files_orphans, send_to_recycle_bin_or_quarantine,
};
use altair_pm::{ElevatedCleanupOp, InstalledComponentRef};
use std::path::PathBuf;

impl AltairApp {
    /// Opens the Pre-Uninstall Confirmation Modal for one or more selected applications,
    /// computing estimated size, shared runtime warnings, and `NoRemove` protections.
    pub fn open_uninstall_confirm_modal(
        &mut self,
        targets: Vec<InstalledApp>,
        force_uninstall: bool,
        cx: &mut Context<Self>,
    ) {
        if targets.is_empty() {
            return;
        }
        let total_size_kb: u64 = targets.iter().filter_map(|t| t.estimated_size_kb).sum();
        let shared_runtime_names: Vec<String> = targets
            .iter()
            .filter(|t| is_shared_runtime_package(&t.name, &t.publisher))
            .map(|t| t.name.clone())
            .collect();
        let no_remove_names: Vec<String> = targets
            .iter()
            .filter(|t| t.no_remove)
            .map(|t| t.name.clone())
            .collect();

        self.state.uninstall_confirm_prompt = Some(crate::state::UninstallConfirmPrompt {
            targets,
            total_size_kb,
            shared_runtime_names,
            no_remove_names,
            create_restore_point: self.state.settings.uninstall_create_restore_point,
            silent_with_interactive_fallback: self
                .state
                .settings
                .uninstall_silent_fallback_interactive,
            close_running_processes: self.state.settings.uninstall_close_running_auto,
            scan_leftovers: self.state.settings.clean_uninstall_scan || force_uninstall,
            dry_run: false,
            force_uninstall,
        });
        cx.notify();
    }

    /// Opens the Pre-Uninstall Confirmation Modal for all currently checked Library rows.
    pub fn open_deep_uninstall_for_selected(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<InstalledApp> = self
            .state
            .installed
            .iter()
            .filter(|app| {
                let key = if app.source == PackageSourceKind::Unknown {
                    app.id.as_str()
                } else {
                    app.effective_package_id()
                };
                self.state.selected_library_ids.contains(key)
                    && (app.source != PackageSourceKind::Unknown
                        || app.uninstall_command.is_some()
                        || app.quiet_uninstall_command.is_some()
                        || app.install_location.is_some())
            })
            .cloned()
            .collect();
        if targets.is_empty() {
            self.push_toast(
                None,
                "Select one or more installed apps first.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        self.open_uninstall_confirm_modal(targets, false, cx);
    }

    /// Executes the active Pre-Uninstall Confirmation Modal:
    /// - When `dry_run` or `force_uninstall` is set, runs the full deep leftover scanner
    ///   without running any uninstaller binary and opens the grouped Review Tree.
    /// - Otherwise optionally closes running processes, persists user defaults, and dispatches
    ///   the uninstall batch through the Activity Queue.
    pub fn confirm_uninstall_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.state.uninstall_confirm_prompt.take() else {
            return;
        };

        if prompt.dry_run || prompt.force_uninstall {
            let Some(first) = prompt.targets.first().cloned() else {
                cx.notify();
                return;
            };
            let opts = UninstallOptions {
                create_restore_point: prompt.create_restore_point,
                silent_with_interactive_fallback: prompt.silent_with_interactive_fallback,
                close_running_processes: prompt.close_running_processes,
                scan_leftovers: true,
                dry_run: prompt.dry_run,
                force_uninstall: prompt.force_uninstall,
                msi_basic_ui: false,
                quarantine_retention_days: self.state.settings.uninstall_quarantine_retention_days,
            };
            self.start_deep_leftover_scan_for_app(first, opts, cx);
            return;
        }

        // Persist user's preferred defaults for future uninstall prompts.
        self.state.settings.uninstall_create_restore_point = prompt.create_restore_point;
        self.state.settings.uninstall_silent_fallback_interactive =
            prompt.silent_with_interactive_fallback;
        self.state.settings.uninstall_close_running_auto = prompt.close_running_processes;
        self.state.save_settings();

        let targets: Vec<(Option<String>, String, String, PackageSourceKind)> = prompt
            .targets
            .iter()
            .map(|a| {
                let pkg = if a.source == PackageSourceKind::Unknown {
                    a.id.clone()
                } else {
                    a.effective_package_id().to_string()
                };
                (a.catalog_slug.clone(), a.name.clone(), pkg, a.source)
            })
            .collect();

        if prompt.close_running_processes {
            let running = altair_pm::running_process_names();
            let mut stems = Vec::new();
            for app in &prompt.targets {
                for s in altair_pm::matched_running_processes(app, &running) {
                    if !stems.contains(&s) {
                        stems.push(s);
                    }
                }
            }
            if !stems.is_empty() {
                let _ = altair_pm::close_processes_gracefully_then_force(&stems);
            }
        }

        let skip_leftover_scan = !prompt.scan_leftovers;
        self.state.selected_library_ids.clear();
        let _ = window;
        let _ = self.enqueue_uninstall_targets_with_cleanup(
            targets,
            !prompt.close_running_processes,
            skip_leftover_scan,
            cx,
        );
        cx.notify();
    }

    /// Launches the BCUninstaller-grade deep leftover scanner in the background for `app`
    /// and displays the grouped review tree in Library.
    pub fn start_deep_leftover_scan_for_app(
        &mut self,
        app: InstalledApp,
        options: UninstallOptions,
        cx: &mut Context<Self>,
    ) {
        let target_id = app.effective_package_id().to_string();
        let remaining: Vec<InstalledComponentRef> = self
            .state
            .installed
            .iter()
            .filter(|inst| {
                !(inst.source == app.source
                    && inst.effective_package_id().eq_ignore_ascii_case(&target_id))
            })
            .map(|inst| InstalledComponentRef {
                name: inst.name.clone(),
                publisher: inst.publisher.clone(),
                install_location: inst.install_location.clone(),
            })
            .collect();

        let mode_lbl = if options.dry_run {
            "Dry-run leftover scan"
        } else {
            "Deep leftover scan"
        };
        self.set_status_banner(format!("{mode_lbl} running for {}...", app.name), cx);
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let result = tokio::task::spawn_blocking(move || {
                let running: Vec<String> = altair_pm::running_process_names().into_iter().collect();
                let mut locked = Vec::new();
                if let Some(loc) = app.install_location.as_deref() {
                    let p = PathBuf::from(loc);
                    let lock_report = altair_pm::uninstaller::inspect_app_running_and_locks(
                        &app,
                        std::slice::from_ref(&p),
                    );
                    if !lock_report.locking_processes.is_empty() {
                        locked.push(loc.to_string());
                    }
                }
                run_deep_leftover_scan(&app, &remaining, &running, &locked, &options)
            })
            .await;
            let _ = tx.send(result);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(Ok(res)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let count = res.items.len();
                    let name = res.app_name.clone();
                    let dry = res.dry_run;
                    app.state.show_risky_leftovers = false;
                    app.state.deep_cleanup_preview = Some(res);
                    app.state.screen = Screen::Library;
                    let msg = if count == 0 {
                        format!("No leftovers found for {name}.")
                    } else if dry {
                        format!("Dry-run complete: {count} candidate item(s) found for {name} (nothing modified).")
                    } else {
                        format!("Found {count} leftover candidate(s) for {name}. Review and confirm cleanup.")
                    };
                    app.set_status_banner(msg.clone(), cx);
                    app.push_toast(
                        Some("Deep Leftover Scan"),
                        msg,
                        Some(if count == 0 {
                            ToastLevel::Success
                        } else {
                            ToastLevel::Info
                        }),
                        cx,
                    );
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub fn toggle_deep_leftover_item(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(preview) = self.state.deep_cleanup_preview.as_mut()
            && let Some(item) = preview.items.get_mut(idx)
            && item.can_select()
        {
            item.selected = !item.selected;
            preview.total_selected_bytes = preview
                .items
                .iter()
                .filter(|i| i.selected && i.can_select())
                .map(|i| i.size_bytes)
                .sum();
            cx.notify();
        }
    }

    pub fn select_deep_leftovers_safe_only(&mut self, cx: &mut Context<Self>) {
        if let Some(preview) = self.state.deep_cleanup_preview.as_mut() {
            for item in &mut preview.items {
                item.selected = !item.requires_admin
                    && matches!(
                        item.confidence.tier,
                        ConfidenceTier::VeryGood | ConfidenceTier::Good
                    );
            }
            preview.total_selected_bytes = preview
                .items
                .iter()
                .filter(|i| i.selected && i.can_select())
                .map(|i| i.size_bytes)
                .sum();
            cx.notify();
        }
    }

    pub fn select_deep_leftovers_none(&mut self, cx: &mut Context<Self>) {
        if let Some(preview) = self.state.deep_cleanup_preview.as_mut() {
            for item in &mut preview.items {
                item.selected = false;
            }
            preview.total_selected_bytes = 0;
            cx.notify();
        }
    }

    pub fn toggle_show_risky_leftovers(&mut self, cx: &mut Context<Self>) {
        self.state.show_risky_leftovers = !self.state.show_risky_leftovers;
        cx.notify();
    }

    /// Applies selected deep leftover deletions:
    /// - Writes Quarantine `manifest.json` for user-scoped filesystem items moved to Recycle Bin / Quarantine.
    /// - Prepares a single-UAC `ElevatedJobManifest` (zero shell strings) for any selected admin-scoped items.
    pub fn apply_deep_leftover_cleanup(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.state.deep_cleanup_preview.take() else {
            return;
        };
        if preview.dry_run {
            self.push_toast(
                Some("Dry Run Mode"),
                "Simulation only — no files or registry keys were modified.",
                Some(ToastLevel::Info),
                cx,
            );
            cx.notify();
            return;
        }

        let selected: Vec<_> = preview
            .items
            .iter()
            .filter(|i| i.selected && i.can_select())
            .cloned()
            .collect();
        if selected.is_empty() {
            self.state.deep_cleanup_preview = Some(preview);
            self.push_toast(
                None,
                "No leftover items are selected for cleanup.",
                Some(ToastLevel::Warning),
                cx,
            );
            cx.notify();
            return;
        }

        let app_name = preview.app_name.clone();
        let slug = altair_pm::uninstaller::sanitize_session_slug(&app_name);
        let session_id = format!("{}_{}", Utc::now().format("%Y%m%d_%H%M%S"), slug);
        let q_root = self.state.paths.quarantine_dir();
        let q_session_dir = q_root.join(&session_id);
        let retention_days = self.state.settings.uninstall_quarantine_retention_days;
        let create_rp = self.state.settings.uninstall_create_restore_point;
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let outcome = tokio::task::spawn_blocking(move || {
                let mut removed = 0usize;
                let mut errors = Vec::new();
                let mut quarantined = Vec::new();
                let mut elevated_ops: Vec<ElevatedCleanupOp> = Vec::new();

                for (idx, item) in selected.into_iter().enumerate() {
                    if item.requires_admin {
                        match item.target {
                            JunkTarget::FileOrDir(path) => {
                                elevated_ops.push(ElevatedCleanupOp::RemovePath { path });
                            }
                            JunkTarget::RegistryKey(key_path) => {
                                elevated_ops
                                    .push(ElevatedCleanupOp::DeleteRegistryKey { key_path });
                            }
                            JunkTarget::RegistryValue {
                                key_path,
                                value_name,
                            } => {
                                elevated_ops.push(ElevatedCleanupOp::DeleteRegistryValue {
                                    key_path,
                                    value_name,
                                });
                            }
                            _ => {}
                        }
                        continue;
                    }

                    match item.target {
                        JunkTarget::FileOrDir(path) => {
                            if altair_pm::uninstaller::is_protected_path(&path) {
                                continue;
                            }
                            match send_to_recycle_bin_or_quarantine(&path, &q_session_dir, idx) {
                                Ok(Some(q_item)) => {
                                    quarantined.push(q_item);
                                    removed += 1;
                                }
                                Ok(None) => removed += 1,
                                Err(err) => errors.push(format!(
                                    "{}: {}",
                                    path.display(),
                                    concise_error(&err)
                                )),
                            }
                        }
                        JunkTarget::RegistryKey(key_path) => {
                            if altair_pm::uninstaller::is_protected_registry_key(&key_path) {
                                continue;
                            }
                            elevated_ops.push(ElevatedCleanupOp::DeleteRegistryKey { key_path });
                        }
                        JunkTarget::RegistryValue {
                            key_path,
                            value_name,
                        } => {
                            if altair_pm::uninstaller::is_protected_registry_key(&key_path) {
                                continue;
                            }
                            elevated_ops.push(ElevatedCleanupOp::DeleteRegistryValue {
                                key_path,
                                value_name,
                            });
                        }
                        _ => {}
                    }
                }

                if !quarantined.is_empty() {
                    let manifest = QuarantineManifest {
                        session_id: session_id.clone(),
                        app_name: app_name.clone(),
                        created_at: Utc::now(),
                        retention_days,
                        reg_backup_path: None,
                        items: quarantined,
                    };
                    let _ = save_quarantine_manifest(&q_session_dir, &manifest);
                }

                let mut elevated_manifest_path: Option<PathBuf> = None;
                let mut elevated_count = 0usize;
                if !elevated_ops.is_empty() {
                    elevated_count = elevated_ops.len();
                    let manifest = altair_pm::elevated::ElevatedJobManifest {
                        version: 1,
                        log_path: q_session_dir.join("elevated_cleanup.log"),
                        specs: Vec::new(),
                        startup_ops: Vec::new(),
                        restore_point: create_rp.then(|| RestorePointRequest {
                            description: format!("Altair App Store — Deep Cleanup ({app_name})"),
                        }),
                        restore_point_ops: Vec::new(),
                        cleanup_ops: elevated_ops,
                        debloat_ops: Vec::new(),
                        cleaner_ops: Vec::new(),
                        cleaner_age_filter_hours: 0,
                        cleaner_use_recycle_bin: false,
                    };
                    let _ = std::fs::create_dir_all(&q_session_dir);
                    let m_path = q_session_dir.join("cleanup_manifest.json");
                    if let Ok(json) = serde_json::to_string_pretty(&manifest)
                        && std::fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(&m_path)
                            .and_then(|mut f| {
                                use std::io::Write as _;
                                f.write_all(json.as_bytes())
                            })
                            .is_ok()
                    {
                        elevated_manifest_path = Some(m_path);
                    } else {
                        errors.push("Failed to write elevated cleanup manifest.".to_string());
                        elevated_count = 0;
                    }
                }

                (removed, elevated_count, errors, elevated_manifest_path)
            })
            .await
            .unwrap_or_default();
            let (removed, mut elevated_count, mut errors, elevated_manifest_path) = outcome;
            if let Some(m_path) = elevated_manifest_path {
                if let Some(elevator) = altair_pm::elevated::find_elevator_executable() {
                    let args = vec!["--job".to_string(), m_path.to_string_lossy().into_owned()];
                    match altair_pm::run_elevated_executable(&elevator, &args, false).await {
                        Ok(0) => {}
                        Ok(code) => {
                            errors.push(format!(
                                "Elevated cleanup finished with warnings/errors (exit {code})."
                            ));
                        }
                        Err(err) => {
                            elevated_count = 0;
                            errors.push(format!("Elevated cleanup cancelled or failed: {err}"));
                        }
                    }
                } else {
                    elevated_count = 0;
                    errors.push(
                        "altair-elevator.exe was not found; elevated cleanup items were skipped."
                            .to_string(),
                    );
                }
            }
            let _ = tx.send((removed, elevated_count, errors));
        });

        let app_label = preview.app_name;
        cx.spawn(async move |this, cx| {
            if let Ok((removed, elevated_count, errors)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let msg = if errors.is_empty() {
                        if elevated_count > 0 {
                            format!("Cleaned {removed} user item(s) and dispatched {elevated_count} elevated item(s) for {app_label}.")
                        } else {
                            format!("Cleaned {removed} leftover item(s) for {app_label} (Recycle Bin / Quarantine).")
                        }
                    } else {
                        format!("Cleaned {removed} item(s) for {app_label}; {} failed: {}", errors.len(), errors.join("; "))
                    };
                    app.log_audit(
                        AuditCategory::Packages,
                        if errors.is_empty() {
                            AuditLevel::Success
                        } else {
                            AuditLevel::Warning
                        },
                        "Deep Leftover Cleanup",
                        Some(&app_label),
                        &msg,
                    );
                    app.set_status_banner(msg.clone(), cx);
                    app.push_toast(
                        Some("Deep Cleanup"),
                        msg,
                        Some(if errors.is_empty() {
                            ToastLevel::Success
                        } else {
                            ToastLevel::Warning
                        }),
                        cx,
                    );
                    app.refresh_uninstall_backup_sessions(cx);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// Re-runs a single failed uninstall interactively using the raw `UninstallString`.
    pub fn retry_task_interactive(
        &mut self,
        task_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.state.queue.iter().find(|t| t.id == task_id).cloned() else {
            return;
        };
        self.state.interactive_fallback_queue.retain(|f| {
            !(f.package_id.eq_ignore_ascii_case(&task.package_id) && f.source == task.source)
        });
        let _ = self.enqueue_package_op_with_options(
            task.app_slug,
            task.app_name,
            task.package_id,
            task.source,
            QueueTaskKind::Uninstall,
            true,
            PackageOpOptions::default(),
            cx,
        );
        let _ = window;
        cx.notify();
    }

    /// Launches interactive fallback wizards for every failed silent uninstall parked in the batch bucket.
    pub fn run_interactive_fallback_batch(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let items = std::mem::take(&mut self.state.interactive_fallback_queue);
        let count = items.len();
        if count == 0 {
            return;
        }
        for item in items {
            let _ = self.enqueue_package_op_with_options(
                item.app_slug,
                item.app_name,
                item.package_id,
                item.source,
                QueueTaskKind::Uninstall,
                true,
                PackageOpOptions {
                    quiet_queued_toast: true,
                    ..Default::default()
                },
                cx,
            );
        }
        let msg = format!("Queued {count} failed uninstaller(s) in interactive mode.");
        self.set_status_banner(msg.clone(), cx);
        self.push_toast(
            Some("Interactive Fallback"),
            msg,
            Some(ToastLevel::Info),
            cx,
        );
        cx.notify();
    }

    pub fn dismiss_interactive_fallback(&mut self, cx: &mut Context<Self>) {
        self.state.interactive_fallback_queue.clear();
        cx.notify();
    }

    /// Refreshes the list of uninstall backup / quarantine sessions shown in `Settings → Backup & Data`.
    pub fn refresh_uninstall_backup_sessions(&mut self, cx: &mut Context<Self>) {
        let q_root = self.state.paths.quarantine_dir();
        let rx = altair_pm::spawn_low_priority_blocking("altair-backup-scan", move || {
            list_backup_sessions(&q_root)
        });
        cx.spawn(async move |this, cx| {
            if let Ok(sessions) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.uninstall_backup_sessions = sessions;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Restores quarantined files from a previous uninstall session back to their original paths.
    pub fn restore_uninstall_backup_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        let q_dir = self.state.paths.quarantine_dir().join(&session_id);
        let manifest_path = q_dir.join("manifest.json");
        let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
            self.push_toast(
                None,
                "Quarantine manifest could not be read.",
                Some(ToastLevel::Error),
                cx,
            );
            return;
        };
        let Ok(manifest) = serde_json::from_str::<QuarantineManifest>(&raw) else {
            self.push_toast(
                None,
                "Quarantine manifest is corrupted.",
                Some(ToastLevel::Error),
                cx,
            );
            return;
        };
        match restore_quarantine_session(&manifest) {
            Ok(restored) => {
                let msg = format!(
                    "Restored {restored} quarantined item(s) for {}.",
                    manifest.app_name
                );
                self.push_toast(
                    Some("Quarantine Restore"),
                    msg,
                    Some(ToastLevel::Success),
                    cx,
                );
                self.refresh_uninstall_backup_sessions(cx);
            }
            Err(err) => {
                self.push_toast(
                    Some("Restore Failed"),
                    concise_error(&err),
                    Some(ToastLevel::Error),
                    cx,
                );
            }
        }
        cx.notify();
    }

    /// Purges quarantine sessions older than the configured retention window.
    pub fn purge_expired_uninstall_backups(&mut self, cx: &mut Context<Self>) {
        let q_root = self.state.paths.quarantine_dir();
        let days = self.state.settings.uninstall_quarantine_retention_days;
        let purged = purge_expired_quarantine(&q_root, Utc::now(), days);
        self.refresh_uninstall_backup_sessions(cx);
        let msg = if purged == 0 {
            format!("No quarantine sessions older than {days} days found.")
        } else {
            format!("Purged {purged} expired quarantine session(s) older than {days} days.")
        };
        self.push_toast(Some("Quarantine Cleanup"), msg, Some(ToastLevel::Info), cx);
        cx.notify();
    }

    /// Runs the standalone Orphaned / Empty `Program Files` scanner asynchronously.
    pub fn scan_program_files_orphans_now(&mut self, cx: &mut Context<Self>) {
        if self.state.scanning_program_orphans {
            return;
        }
        self.state.scanning_program_orphans = true;
        self.state.program_files_orphans_open = true;
        let remaining: Vec<InstalledComponentRef> = self
            .state
            .installed
            .iter()
            .map(|inst| InstalledComponentRef {
                name: inst.name.clone(),
                publisher: inst.publisher.clone(),
                install_location: inst.install_location.clone(),
            })
            .collect();
        let settings_snap = self.state.settings.clone();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let found = tokio::task::spawn_blocking(move || {
                let drives = altair_pm::list_available_drives();
                let roots = altair_pm::resolve_orphan_scan_roots(&settings_snap, &drives);
                let running: Vec<String> = altair_pm::running_process_names().into_iter().collect();
                let graph =
                    altair_pm::uninstaller::OwnershipGraph::build(&remaining, &running, &[]);
                scan_program_files_orphans(&roots, &graph)
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(found);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(found) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.scanning_program_orphans = false;
                    let count = found.len();
                    app.state.program_files_orphans = found;
                    app.push_toast(
                        Some("Program Files Audit"),
                        format!("Found {count} unreferenced/empty Program Files folder(s)."),
                        Some(ToastLevel::Info),
                        cx,
                    );
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// Queries Windows System Restore Points directly when elevated or via a single UAC
    /// `altair-elevator.exe` call when unelevated.
    pub fn refresh_restore_points(&mut self, cx: &mut Context<Self>) {
        if self.state.loading_restore_points {
            return;
        }
        self.state.loading_restore_points = true;
        let is_elevated = altair_pm::is_running_elevated();
        let rx = if is_elevated {
            Some(altair_pm::spawn_low_priority_blocking(
                "altair-restore-scan",
                altair_pm::uninstaller::list_restore_points,
            ))
        } else {
            None
        };
        let rt = self.state.runtime.clone();
        let (tx, elev_rx) = tokio::sync::oneshot::channel();
        if let Some(bg_rx) = rx {
            rt.spawn(async move {
                let status =
                    bg_rx
                        .await
                        .unwrap_or_else(|e| altair_pm::uninstaller::SystemRestoreStatus {
                            error: Some(e.to_string()),
                            ..Default::default()
                        });
                let _ = tx.send(status);
            });
        } else {
            rt.spawn(async move {
                let status = match altair_pm::elevated::run_elevated_restore_point_op(
                    altair_pm::uninstaller::RestorePointBatchOp::List,
                )
                .await
                {
                    Ok(json) => {
                        serde_json::from_str::<altair_pm::uninstaller::SystemRestoreStatus>(&json)
                            .unwrap_or_else(|e| altair_pm::uninstaller::SystemRestoreStatus {
                                error: Some(format!("Failed to parse restore point output: {e}")),
                                ..Default::default()
                            })
                    }
                    Err(err) => altair_pm::uninstaller::SystemRestoreStatus {
                        requires_admin: true,
                        error: Some(concise_error(&err)),
                        ..Default::default()
                    },
                };
                let _ = tx.send(status);
            });
        }

        cx.spawn(async move |this, cx| {
            if let Ok(status) = elev_rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_restore_points = false;
                    let count = status.points.len();
                    let err_msg = status.error.clone();
                    app.state.restore_points_status = Some(status);
                    if let Some(err) = err_msg {
                        app.push_toast(Some("Restore Points"), err, Some(ToastLevel::Warning), cx);
                    } else {
                        app.push_toast(
                            Some("Restore Points"),
                            format!("Loaded {count} Windows System Restore Point(s)."),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// Creates a manual Windows System Restore Point using the description from `restore_point_desc_input`
    /// (prefixing `"Altair — "` if omitted so Altair-created points are cleanly badged).
    pub fn create_named_restore_point(&mut self, cx: &mut Context<Self>) {
        if self.state.creating_restore_point {
            return;
        }
        let raw_desc = self
            .restore_point_desc_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let description = if raw_desc.is_empty() {
            format!(
                "Altair App Store — Manual ({})",
                Utc::now().format("%Y-%m-%d %H:%M")
            )
        } else if raw_desc.to_ascii_lowercase().starts_with("altair") {
            raw_desc
        } else {
            format!("Altair — {raw_desc}")
        };
        let description = altair_pm::uninstaller::sanitize_restore_point_description(&description);
        self.state.creating_restore_point = true;
        let is_elevated = altair_pm::is_running_elevated();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let desc_bg = description.clone();

        rt.spawn(async move {
            let outcome = if is_elevated {
                tokio::task::spawn_blocking(move || {
                    altair_pm::uninstaller::create_restore_point(
                        &altair_pm::uninstaller::RestorePointRequest {
                            description: desc_bg,
                        },
                    )
                })
                .await
                .unwrap_or_else(|e| altair_pm::uninstaller::RestorePointOutcome {
                    created: false,
                    skipped_throttled: false,
                    disabled_by_os: false,
                    sequence_number: None,
                    message: e.to_string(),
                })
            } else {
                match altair_pm::elevated::run_elevated_restore_point_op(
                    altair_pm::uninstaller::RestorePointBatchOp::Create {
                        description: desc_bg,
                    },
                )
                .await
                {
                    Ok(json) => {
                        serde_json::from_str::<altair_pm::uninstaller::RestorePointOutcome>(&json)
                            .unwrap_or_else(|e| altair_pm::uninstaller::RestorePointOutcome {
                                created: false,
                                skipped_throttled: false,
                                disabled_by_os: false,
                                sequence_number: None,
                                message: format!("Failed to parse restore point result: {e}"),
                            })
                    }
                    Err(err) => altair_pm::uninstaller::RestorePointOutcome {
                        created: false,
                        skipped_throttled: false,
                        disabled_by_os: false,
                        sequence_number: None,
                        message: concise_error(&err),
                    },
                }
            };
            let _ = tx.send(outcome);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(outcome) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.creating_restore_point = false;
                    app.log_audit(
                        AuditCategory::System,
                        if outcome.created {
                            AuditLevel::Success
                        } else {
                            AuditLevel::Warning
                        },
                        "Create Restore Point",
                        Some(&description),
                        &outcome.message,
                    );
                    app.push_toast(
                        Some("System Restore Point"),
                        outcome.message.clone(),
                        Some(if outcome.created {
                            ToastLevel::Success
                        } else {
                            ToastLevel::Warning
                        }),
                        cx,
                    );
                    if outcome.created && altair_pm::is_running_elevated() {
                        app.refresh_restore_points(cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// Deletes a specific Windows System Restore Point by sequence number via `SRRemoveRestorePoint`.
    pub fn delete_restore_point_seq(&mut self, sequence_number: u32, cx: &mut Context<Self>) {
        if self.state.deleting_restore_point.is_some() {
            return;
        }
        self.state.deleting_restore_point = Some(sequence_number);
        self.state.confirm_delete_rp = None;
        let is_elevated = altair_pm::is_running_elevated();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let res: anyhow::Result<()> = if is_elevated {
                tokio::task::spawn_blocking(move || {
                    altair_pm::uninstaller::delete_restore_point(sequence_number)
                })
                .await
                .unwrap_or_else(|e| Err(anyhow::anyhow!(e.to_string())))
            } else {
                match altair_pm::elevated::run_elevated_restore_point_op(
                    altair_pm::uninstaller::RestorePointBatchOp::Delete { sequence_number },
                )
                .await
                {
                    Ok(marker) if marker.starts_with("0:") => Ok(()),
                    Ok(marker) => {
                        let msg = marker.strip_prefix("1:").unwrap_or(&marker);
                        Err(anyhow::anyhow!("{msg}"))
                    }
                    Err(err) => Err(err),
                }
            };
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.deleting_restore_point = None;
                    match res {
                        Ok(()) => {
                            if let Some(st) = app.state.restore_points_status.as_mut() {
                                st.points.retain(|p| p.sequence_number != sequence_number);
                            }
                            let msg = format!("Deleted restore point #{sequence_number}.");
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Success,
                                "Delete Restore Point",
                                Some(&format!("#{sequence_number}")),
                                &msg,
                            );
                            app.push_toast(
                                Some("Restore Point Deleted"),
                                msg,
                                Some(ToastLevel::Success),
                                cx,
                            );
                        }
                        Err(err) => {
                            let msg = concise_error(&err);
                            app.push_toast(Some("Delete Failed"), msg, Some(ToastLevel::Error), cx);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// Launches Microsoft's official System Restore wizard (`rstrui.exe`).
    pub fn open_rstrui_wizard(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = altair_pm::uninstaller::launch_system_restore_wizard() {
            self.push_toast(
                Some("System Restore Wizard"),
                concise_error(&err),
                Some(ToastLevel::Warning),
                cx,
            );
        }
    }

    /// Opens Windows System Protection settings (`SystemPropertiesProtection.exe`).
    pub fn open_system_protection(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = altair_pm::uninstaller::open_system_protection_settings() {
            self.push_toast(
                Some("System Protection"),
                concise_error(&err),
                Some(ToastLevel::Warning),
                cx,
            );
        }
    }
}
