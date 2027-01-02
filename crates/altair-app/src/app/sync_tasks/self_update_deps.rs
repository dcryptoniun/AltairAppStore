use super::super::*;
use super::read_bounded_text;

impl AltairApp {
    /// Re-evaluates Windows Smart Guards and running processes asynchronously.
    pub fn recheck_guards_and_processes(&mut self, cx: &mut Context<Self>) {
        let rt = self.state.runtime.clone();
        let settings = self.state.settings.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                (
                    altair_pm::evaluate_guards(&settings),
                    altair_pm::running_process_names(),
                )
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok((guards, procs)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let was_online = app.state.is_effective_online();
                    app.state.guard_status = guards;
                    app.state.set_running_processes(procs);
                    let now_online = app.state.is_effective_online();
                    if !was_online && now_online {
                        app.state.offline_override = false;
                        app.set_status_banner(
                            "Internet connection restored — refreshing updates...",
                            cx,
                        );
                        app.refresh_installed_inventory(false, cx);
                    } else {
                        let msg = if app.state.guard_status.is_clear() {
                            "Smart Guards re-checked: all clear.".to_string()
                        } else {
                            format!(
                                "Smart Guards paused: {}.",
                                app.state.guard_status.summary_reasons()
                            )
                        };
                        app.set_status_banner(msg.clone(), cx);
                        app.push_toast(None, msg, Some(ToastLevel::Info), cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Re-checks Windows connectivity, or toggles manual offline override when still reported offline.
    pub fn recheck_or_override_connectivity(&mut self, cx: &mut Context<Self>) {
        let state = altair_pm::check_internet_connectivity();
        self.state.guard_status.connectivity = state;
        self.state.guard_status.is_online = state.is_online();
        if state.is_online() {
            self.state.offline_override = false;
            self.set_status_banner("Internet connection detected — refreshing updates...", cx);
            self.refresh_installed_inventory(false, cx);
            if self.state.settings.self_update_mode != SelfUpdateMode::Manual {
                self.check_for_self_update(false, cx);
            }
        } else {
            self.state.offline_override = !self.state.offline_override;
            let msg = if self.state.offline_override {
                "Offline check overridden — allowing network requests."
            } else {
                "Still offline — background network checks remain paused."
            };
            self.push_toast(Some("Connectivity"), msg, Some(ToastLevel::Info), cx);
        }
        cx.notify();
    }

    /// Resets and updates WinGet sources (`winget source reset --force && winget source update`).
    pub fn repair_winget_sources(&mut self, cx: &mut Context<Self>) {
        if self.state.repairing_winget_sources {
            return;
        }
        self.state.repairing_winget_sources = true;
        cx.notify();

        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let res = WingetProvider::repair_sources(prefer_pwsh7)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.repairing_winget_sources = false;
                match res {
                    Ok(msg) => {
                        app.log_audit(
                            AuditCategory::System,
                            AuditLevel::Success,
                            "Repair WinGet Sources",
                            Some("winget"),
                            &msg,
                        );
                        app.push_toast(Some("WinGet Sources"), msg, Some(ToastLevel::Success), cx);
                        app.refresh_installed_inventory(true, cx);
                    }
                    Err(err) => {
                        app.log_audit(
                            AuditCategory::Errors,
                            AuditLevel::Error,
                            "Repair WinGet Sources Failed",
                            Some("winget"),
                            &err,
                        );
                        app.push_toast(
                            Some("WinGet Repair Failed"),
                            err,
                            Some(ToastLevel::Error),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Syncs `winget pin list` entries into Altair's `pinned_packages` settings list.
    pub fn sync_winget_pins(&mut self, cx: &mut Context<Self>) {
        if self.state.syncing_winget_pins {
            return;
        }
        self.state.syncing_winget_pins = true;
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let res = WingetProvider::new()
                .list_pins()
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.syncing_winget_pins = false;
                match res {
                    Ok(pins) => {
                        let mut added = 0usize;
                        for pin in &pins {
                            if !app
                                .state
                                .settings
                                .pinned_packages
                                .iter()
                                .any(|p| p.eq_ignore_ascii_case(&pin.id))
                            {
                                app.state.settings.pinned_packages.push(pin.id.clone());
                                added += 1;
                            }
                        }
                        if added > 0 {
                            app.state.save_settings();
                            app.state.sync_installed_flags();
                            app.sync_tray_status();
                        }
                        let msg =
                            format!("Synced {} WinGet pin(s) ({added} newly added).", pins.len());
                        app.log_audit(
                            AuditCategory::Packages,
                            AuditLevel::Success,
                            "Sync WinGet Pins",
                            Some("winget pin list"),
                            &msg,
                        );
                        app.push_toast(Some("WinGet Pins"), msg, Some(ToastLevel::Success), cx);
                    }
                    Err(err) => {
                        app.push_toast(
                            Some("WinGet Pin Sync Failed"),
                            err,
                            Some(ToastLevel::Warning),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::app) fn start_auto_update_scheduler(&self, cx: &mut Context<Self>) {
        let (tx, mut rx) = mpsc::unbounded_channel::<std::collections::HashSet<String>>();
        let rt = self.state.runtime.clone();

        // Background ticker refreshes running process snapshot every 60s and triggers scheduled checks.
        rt.spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(60));
            ticker.tick().await; // skip immediate tick since startup refresh runs right away
            loop {
                ticker.tick().await;
                let procs = tokio::task::spawn_blocking(altair_pm::running_process_names)
                    .await
                    .unwrap_or_default();
                if tx.send(procs).is_err() {
                    break;
                }
            }
        });

        cx.spawn(async move |this, cx| {
            while let Some(procs) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    let was_online = app.state.is_effective_online();
                    app.state.set_running_processes(procs);
                    app.state.refresh_guard_status();
                    let now_online = app.state.is_effective_online();
                    if !was_online && now_online {
                        app.state.offline_override = false;
                        app.set_status_banner(
                            "Internet connection restored — refreshing updates...",
                            cx,
                        );
                        app.refresh_installed_inventory(false, cx);
                        if app.state.settings.self_update_mode != SelfUpdateMode::Manual {
                            app.check_for_self_update(false, cx);
                        }
                    }

                    if app.state.is_effective_online()
                        && app.state.settings.update_mode != UpdateMode::Manual
                        && let Some(interval_secs) =
                            app.state.settings.update_schedule.interval_secs()
                    {
                        let elapsed = app
                            .state
                            .last_auto_check_at
                            .map(|last| (Utc::now() - last).num_seconds().max(0) as u64)
                            .unwrap_or(interval_secs);
                        if elapsed >= interval_secs {
                            app.refresh_installed_inventory_with_options(false, true, cx);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn maybe_apply_auto_update_policy(&mut self, cx: &mut Context<Self>) {
        self.state.refresh_guard_status();
        let effective_mode = if self.state.settings.update_mode == UpdateMode::Manual {
            UpdateMode::Manual
        } else if self.state.settings.is_auto_update_enabled() {
            UpdateMode::SilentAuto
        } else {
            UpdateMode::Notify
        };
        if effective_mode == UpdateMode::Manual {
            return;
        }

        let pending = self.state.actionable_updates();
        if pending.is_empty() {
            return;
        }

        if !self.state.is_effective_online() {
            return;
        }
        if !self.state.guard_status.is_clear() {
            let reason = self.state.guard_status.summary_reasons();
            self.set_status_banner(format!("Auto-updates paused by Smart Guard: {reason}"), cx);
            self.log_audit(
                AuditCategory::System,
                AuditLevel::Warning,
                "Auto-Update Paused",
                Some("Smart Guard"),
                &reason,
            );
            return;
        }

        match effective_mode {
            UpdateMode::Manual => {}
            UpdateMode::Notify => {
                let count = pending.len();
                self.notify_user_for(
                    "Updates Available",
                    &format!("{count} app update(s) ready in Updates."),
                    NotificationTarget::Updates,
                    cx,
                );
            }
            UpdateMode::SilentAuto => {
                let is_elevated = altair_pm::is_running_elevated();
                let auto_elevate = self.state.settings.auto_elevate_admin_packages;
                let mut to_queue = Vec::new();
                let mut elevated_batch: Vec<QueueTask> = Vec::new();
                let mut skipped_running = 0usize;
                let mut skipped_admin = 0usize;
                let mut saw_altair_update = false;
                for app in pending {
                    if app.is_altair_app() {
                        saw_altair_update = true;
                        continue;
                    }
                    if self.state.active_task_for_installed(app).is_some() {
                        continue;
                    }
                    let eff_src = app.effective_update_source();
                    let pkg_id = app.effective_package_id().to_string();
                    let target_pkg_id = if eff_src == PackageSourceKind::GitHub
                        && app.source != PackageSourceKind::GitHub
                    {
                        self.state
                            .custom_or_catalog_github_repo(app)
                            .unwrap_or_else(|| pkg_id.clone())
                    } else {
                        pkg_id.clone()
                    };
                    let stopped_previously = self
                        .state
                        .queue
                        .iter()
                        .find(|t| {
                            t.kind == QueueTaskKind::Update
                                && (t.package_id.eq_ignore_ascii_case(&pkg_id)
                                    || t.package_id.eq_ignore_ascii_case(&target_pkg_id))
                        })
                        .is_some_and(|latest| {
                            matches!(
                                latest.status,
                                QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
                            )
                        });
                    if stopped_previously {
                        continue;
                    }
                    if self.state.is_installed_app_running(app) {
                        skipped_running += 1;
                        continue;
                    }
                    let prev_ver =
                        (!app.installed_version.is_empty()).then(|| app.installed_version.clone());
                    let needs_admin = !is_elevated
                        && altair_pm::source_requires_elevation(
                            eff_src,
                            &target_pkg_id,
                            app.install_scope,
                        );
                    if needs_admin {
                        if auto_elevate {
                            elevated_batch.push(QueueTask {
                                id: 0,
                                app_slug: app.catalog_slug.clone(),
                                app_name: app.name.clone(),
                                package_id: target_pkg_id,
                                source: eff_src,
                                kind: QueueTaskKind::Update,
                                status: QueueTaskStatus::Queued,
                                cancelling: false,
                                progress: 0.0,
                                speed_mbps: None,
                                logs: Vec::new(),
                                error: None,
                                previous_version: prev_ver,
                                target_version: None,
                                created_at: Utc::now(),
                                finished_at: None,
                            });
                        } else {
                            skipped_admin += 1;
                        }
                        continue;
                    }
                    to_queue.push((
                        app.catalog_slug.clone(),
                        app.name.clone(),
                        target_pkg_id,
                        eff_src,
                        prev_ver,
                        app.install_scope,
                    ));
                }
                let queued = to_queue.len() + elevated_batch.len();
                let admin_queued = elevated_batch.len();
                for (slug, name, pkg_id, src, prev_ver, detected_scope) in to_queue {
                    self.enqueue_package_op_with_options(
                        slug,
                        name,
                        pkg_id,
                        src,
                        QueueTaskKind::Update,
                        false,
                        PackageOpOptions {
                            previous_version: prev_ver,
                            scope_override: detected_scope,
                            ..Default::default()
                        },
                        cx,
                    );
                }
                if !elevated_batch.is_empty() {
                    self.enqueue_tasks_elevated_cx(elevated_batch, cx);
                }
                if saw_altair_update
                    && matches!(
                        self.state.self_update,
                        SelfUpdateStatus::Idle | SelfUpdateStatus::Failed(_)
                    )
                {
                    self.check_for_self_update(false, cx);
                }
                if queued > 0 || skipped_running > 0 || skipped_admin > 0 {
                    let mut parts = Vec::new();
                    if queued > 0 {
                        if admin_queued > 0 {
                            parts.push(format!(
                                "queued {queued} app(s) ({admin_queued} via Admin UAC)"
                            ));
                        } else {
                            parts.push(format!("queued {queued} app(s)"));
                        }
                    }
                    if skipped_running > 0 {
                        parts.push(format!("skipped {skipped_running} running"));
                    }
                    if skipped_admin > 0 {
                        parts.push(format!("skipped {skipped_admin} requiring Admin UAC"));
                    }
                    let msg = format!("Auto-update {}.", parts.join("; "));
                    self.set_status_banner(msg.clone(), cx);
                    self.log_audit(
                        AuditCategory::Packages,
                        AuditLevel::Info,
                        "Auto-Update Policy Run",
                        None,
                        &msg,
                    );
                    self.notify_user_for("Auto-Update", &msg, NotificationTarget::Updates, cx);
                }
            }
        }
    }

    /// Checks GitHub Releases for a newer Altair release and optionally auto-downloads it.
    pub fn check_for_self_update(&mut self, manual: bool, cx: &mut Context<Self>) {
        if !self.state.is_effective_online() {
            if manual {
                self.push_toast(
                    Some("Offline"),
                    "No internet connection — cannot check for Altair updates.",
                    Some(ToastLevel::Warning),
                    cx,
                );
            }
            return;
        }
        if matches!(
            self.state.self_update,
            SelfUpdateStatus::Checking | SelfUpdateStatus::Downloading { .. }
        ) {
            return;
        }
        self.state.self_update = SelfUpdateStatus::Checking;
        if self.state.remote_changelog.is_none() {
            self.refresh_remote_changelog(cx);
        }
        cx.notify();

        let http = self.state.http.clone();
        let is_portable = self.state.paths.is_portable;
        let current_ver = env!("CARGO_PKG_VERSION").to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();

        self.state.runtime.spawn(async move {
            let res = altair_pm::check_for_altair_update(&http, &current_ver, is_portable)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(Some(release)) => {
                        let skipped = !manual
                            && app.state.settings.skipped_self_version.as_deref()
                                == Some(release.version.as_str());
                        if skipped {
                            app.state.self_update = SelfUpdateStatus::UpToDate;
                        } else if app.state.settings.self_update_mode
                            == SelfUpdateMode::AutoDownloadPrompt
                        {
                            app.start_self_update_download(release, cx);
                            return;
                        } else {
                            let tag = release.tag_name.clone();
                            app.state.self_update = SelfUpdateStatus::Available(release);
                            app.notify_user(
                                "Altair Update Available",
                                &format!("Altair {tag} is available. Open Changelog to update."),
                                cx,
                            );
                        }
                    }
                    Ok(None) => {
                        app.state.self_update = SelfUpdateStatus::UpToDate;
                        if manual {
                            app.set_status_banner(
                                format!("Altair v{} is up to date.", env!("CARGO_PKG_VERSION")),
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        app.state.self_update = if manual {
                            SelfUpdateStatus::Failed(err.clone())
                        } else {
                            SelfUpdateStatus::Idle
                        };
                        if manual {
                            app.set_status_banner(format!("Self-update check failed: {err}"), cx);
                            app.log_audit(
                                AuditCategory::Errors,
                                AuditLevel::Error,
                                "Self-Update Check Failed",
                                None,
                                &err,
                            );
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Downloads and SHA-256 verifies an Altair release installer/binary into `self_update_dir`.
    pub fn start_self_update_download(
        &mut self,
        release: SelfUpdateRelease,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            self.state.self_update,
            SelfUpdateStatus::Downloading { .. } | SelfUpdateStatus::ReadyToInstall { .. }
        ) {
            return;
        }

        let rel_for_dl = release.clone();
        self.state.self_update = SelfUpdateStatus::Downloading {
            release: release.clone(),
            percent: 0.0,
        };
        cx.notify();

        let http = self.state.http.clone();
        let dest_dir = self.state.paths.self_update_dir();
        let (tx, mut rx) =
            mpsc::unbounded_channel::<Result<Result<std::path::PathBuf, String>, f32>>();

        self.state.runtime.spawn(async move {
            let (prog_tx, mut prog_rx) = mpsc::unbounded_channel::<f32>();
            let tx_prog = tx.clone();
            let fwd = tokio::spawn(async move {
                while let Some(pct) = prog_rx.recv().await {
                    if tx_prog.send(Err(pct)).is_err() {
                        break;
                    }
                }
            });
            let res =
                altair_pm::download_and_verify_self_update(&http, &rel_for_dl, &dest_dir, prog_tx)
                    .await
                    .map_err(|e| e.to_string());
            let _ = fwd.await;
            let _ = tx.send(Ok(res));
        });

        cx.spawn(async move |this, cx| {
            while let Some(msg) = rx.recv().await {
                let _ = this.update(cx, |app, cx| match msg {
                    Err(pct) => {
                        if let SelfUpdateStatus::Downloading { percent, .. } =
                            &mut app.state.self_update
                        {
                            *percent = pct;
                            cx.notify();
                        }
                    }
                    Ok(Ok(path)) => {
                        let tag = release.tag_name.clone();
                        app.state.self_update = SelfUpdateStatus::ReadyToInstall {
                            release: release.clone(),
                            downloaded_path: path,
                        };
                        app.notify_user(
                            "Altair Update Ready",
                            &format!("Altair {tag} is verified and ready to install & restart."),
                            cx,
                        );
                        app.maybe_finish_deferred_self_update(cx);
                        cx.notify();
                    }
                    Ok(Err(err)) => {
                        app.state.pending_self_update_after_queue = false;
                        app.state.self_update = SelfUpdateStatus::Failed(err.clone());
                        app.set_status_banner(format!("Self-update download failed: {err}"), cx);
                        app.log_audit(
                            AuditCategory::Errors,
                            AuditLevel::Error,
                            "Self-Update Download Failed",
                            None,
                            &err,
                        );
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Launches the downloaded self-update helper (or Scoop detached updater) and quits Altair.
    pub fn cancel_deferred_self_update(&mut self, cx: &mut Context<Self>) {
        if self.state.pending_self_update_after_queue {
            self.state.pending_self_update_after_queue = false;
            self.set_status_banner("Cancelled automatic Altair restart after queue.", cx);
            self.push_toast(
                Some("Auto-Restart Cancelled"),
                "Altair will remain open after the Activity Queue finishes. Install the update manually when ready.",
                Some(ToastLevel::Info),
                cx,
            );
            cx.notify();
        }
    }

    pub(in crate::app) fn maybe_finish_deferred_self_update(&mut self, cx: &mut Context<Self>) {
        if !self.state.pending_self_update_after_queue || self.state.has_active_queue_tasks() {
            return;
        }
        let failed_count = self
            .state
            .queue
            .iter()
            .filter(|t| t.status == QueueTaskStatus::Failed)
            .count();
        if failed_count > 0 {
            self.state.pending_self_update_after_queue = false;
            let msg = format!(
                "Activity Queue finished with {failed_count} failed task(s). Auto-restart paused so you can review or retry failures before updating Altair."
            );
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(
                Some("Self-Update Auto-Restart Paused"),
                msg,
                Some(ToastLevel::Warning),
                cx,
            );
            cx.notify();
            return;
        }

        let channel = altair_pm::current_altair_install_channel(self.state.paths.is_portable);
        let ready = if channel == altair_pm::AltairInstallChannel::Scoop {
            matches!(
                self.state.self_update,
                SelfUpdateStatus::Available(_) | SelfUpdateStatus::ReadyToInstall { .. }
            )
        } else {
            matches!(
                self.state.self_update,
                SelfUpdateStatus::ReadyToInstall { .. }
            )
        };
        if ready {
            self.state.pending_self_update_after_queue = false;
            self.launch_self_update_now(cx);
        } else if !matches!(
            self.state.self_update,
            SelfUpdateStatus::Checking | SelfUpdateStatus::Downloading { .. }
        ) {
            self.state.pending_self_update_after_queue = false;
            cx.notify();
        }
    }

    fn launch_self_update_now(&mut self, cx: &mut Context<Self>) {
        if altair_pm::current_altair_install_channel(self.state.paths.is_portable)
            == altair_pm::AltairInstallChannel::Scoop
        {
            match altair_pm::launch_scoop_altair_update_and_relaunch(
                self.state.settings.prefer_pwsh7,
            ) {
                Ok(()) => {
                    self.quitting = true;
                    cx.quit();
                }
                Err(err) => {
                    let msg = format!("Could not launch Scoop updater: {err}");
                    self.state.self_update = SelfUpdateStatus::Failed(msg.clone());
                    self.push_toast(Some("Self-Update Error"), msg, Some(ToastLevel::Error), cx);
                    cx.notify();
                }
            }
            return;
        }

        let SelfUpdateStatus::ReadyToInstall {
            downloaded_path, ..
        } = &self.state.self_update
        else {
            return;
        };

        match altair_pm::install_downloaded_update_and_relaunch(
            downloaded_path,
            self.state.paths.is_portable,
        ) {
            Ok(()) => {
                self.quitting = true;
                cx.quit();
            }
            Err(err) => {
                let msg = format!("Could not launch updater: {err}");
                self.state.self_update = SelfUpdateStatus::Failed(msg.clone());
                self.push_toast(Some("Self-Update Error"), msg, Some(ToastLevel::Error), cx);
                cx.notify();
            }
        }
    }

    pub fn apply_self_update_and_restart(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.state.has_active_queue_tasks() {
            let active = self.state.active_queue_count();
            self.state.pending_self_update_after_queue = true;
            let msg = format!(
                "{active} task(s) are active in Activity Queue. Altair will install its update and restart automatically when the queue finishes."
            );
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(
                Some("Altair Restart Queued"),
                msg,
                Some(ToastLevel::Info),
                cx,
            );
            cx.notify();
            return;
        }

        self.state.pending_self_update_after_queue = false;
        self.launch_self_update_now(cx);
    }

    /// Safely handles a user-initiated queue/Updates action targeting Altair App Store itself.
    /// Never runs in-process `winget upgrade` / `scoop update` on the active Altair binary.
    pub fn trigger_altair_self_update_from_queue(
        &mut self,
        allow_immediate_restart: bool,
        cx: &mut Context<Self>,
    ) {
        let can_restart_now = allow_immediate_restart && !self.state.has_active_queue_tasks();
        let channel = altair_pm::current_altair_install_channel(self.state.paths.is_portable);
        if channel == altair_pm::AltairInstallChannel::Scoop {
            if !can_restart_now {
                self.state.pending_self_update_after_queue = true;
                self.push_toast(
                    Some("Altair Self-Update Deferred"),
                    "Other queued tasks are running first. Altair will run `scoop update altair` and restart automatically when the queue finishes.",
                    Some(ToastLevel::Info),
                    cx,
                );
                cx.notify();
                return;
            }
            self.state.pending_self_update_after_queue = false;
            self.launch_self_update_now(cx);
            return;
        }

        match self.state.self_update.clone() {
            SelfUpdateStatus::ReadyToInstall { .. } => {
                if !can_restart_now {
                    self.state.pending_self_update_after_queue = true;
                    self.push_toast(
                        Some("Altair Restart Queued"),
                        "Verified Altair update is ready — Altair will install it & restart automatically once the Activity Queue finishes.",
                        Some(ToastLevel::Info),
                        cx,
                    );
                    cx.notify();
                    return;
                }
                self.state.pending_self_update_after_queue = false;
                self.launch_self_update_now(cx);
            }
            SelfUpdateStatus::Available(rel) => {
                self.state.pending_self_update_after_queue = !can_restart_now;
                self.start_self_update_download(rel, cx);
                let msg = if can_restart_now {
                    "Downloading & SHA-256 verifying Altair's self-update package."
                } else {
                    "Downloading & verifying Altair's update now — restart will happen automatically after the Activity Queue finishes."
                };
                self.push_toast(Some("Self-Update Started"), msg, Some(ToastLevel::Info), cx);
            }
            SelfUpdateStatus::Downloading { .. } => {
                if !can_restart_now {
                    self.state.pending_self_update_after_queue = true;
                    cx.notify();
                }
                self.push_toast(
                    Some("Self-Update In Progress"),
                    if self.state.pending_self_update_after_queue {
                        "Altair's verified update is downloading and will restart automatically after the queue finishes."
                    } else {
                        "Altair's verified update package is already downloading."
                    },
                    Some(ToastLevel::Info),
                    cx,
                );
            }
            SelfUpdateStatus::Checking => {
                self.push_toast(
                    Some("Checking for Update"),
                    "Already checking GitHub Releases for Altair's latest verified installer.",
                    Some(ToastLevel::Info),
                    cx,
                );
            }
            SelfUpdateStatus::Idle | SelfUpdateStatus::UpToDate | SelfUpdateStatus::Failed(_) => {
                self.check_for_self_update(true, cx);
                self.push_toast(
                    Some("Altair Self-Update"),
                    "Checking GitHub Releases directly to apply Altair's update safely without interrupting the process.",
                    Some(ToastLevel::Info),
                    cx,
                );
            }
        }
    }

    pub fn refresh_remote_changelog(&self, cx: &mut Context<Self>) {
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let res = http
                .get("https://raw.githubusercontent.com/dcryptoniun/AltairAppStore/main/CHANGELOG.md")
                .timeout(Duration::from_secs(10))
                .send()
                .await
                .ok();
            let text = match res {
                Some(r) if r.status().is_success() => read_bounded_text(r, 512 * 1024).await,
                _ => None,
            };
            let _ = tx.send(text);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(Some(md)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.remote_changelog = Some(md);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Probes system availability of WinGet, Scoop, Chocolatey, and Git concurrently.
    pub fn refresh_pm_dependencies(&mut self, cx: &mut Context<Self>) {
        if self.state.checking_pm_deps {
            return;
        }
        altair_pm::set_tool_custom_paths(self.state.settings.tool_custom_paths.clone());
        self.state.checking_pm_deps = true;
        cx.notify();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let statuses = altair_pm::check_package_manager_dependencies().await;
            let _ = tx.send(statuses);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(statuses) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.checking_pm_deps = false;
                    let mut newly_enabled_dev = false;
                    let is_installed = |kind: PackageManagerKind| {
                        statuses.iter().any(|d| d.kind == kind && d.installed)
                    };
                    if !app.state.settings.dev_tools_initialized {
                        app.state.settings.enable_npm = is_installed(PackageManagerKind::Node);
                        app.state.settings.enable_pipx = is_installed(PackageManagerKind::Pipx);
                        app.state.settings.enable_uv_tool = is_installed(PackageManagerKind::Uv);
                        app.state.settings.enable_dotnet_tools =
                            is_installed(PackageManagerKind::DotNet);
                        app.state.settings.dev_tools_initialized = true;
                        newly_enabled_dev = app.state.settings.enable_npm
                            || app.state.settings.enable_pipx
                            || app.state.settings.enable_uv_tool
                            || app.state.settings.enable_dotnet_tools;
                    }
                    if !app.state.settings.dev_tools_v2_initialized {
                        app.state.settings.enable_cargo = is_installed(PackageManagerKind::Cargo);
                        app.state.settings.enable_bun = is_installed(PackageManagerKind::Bun);
                        app.state.settings.enable_psgallery =
                            is_installed(PackageManagerKind::PowerShell7)
                                || is_installed(PackageManagerKind::WindowsPowerShell);
                        app.state.settings.dev_tools_v2_initialized = true;
                        app.state.save_settings();
                        newly_enabled_dev |= app.state.settings.enable_cargo
                            || app.state.settings.enable_bun
                            || app.state.settings.enable_psgallery;
                    } else if newly_enabled_dev {
                        app.state.save_settings();
                    }
                    app.state.pm_dependencies = statuses;
                    if newly_enabled_dev && !app.state.scanning_inventory {
                        app.refresh_installed_inventory(false, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Installs or updates a system package manager dependency (`WinGet`, `Scoop`, `Chocolatey`, `Git`).
    pub fn install_or_update_pm_dependency(
        &mut self,
        kind: PackageManagerKind,
        is_update: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.installing_pm_dep.is_some() {
            return;
        }
        self.state.installing_pm_dep = Some(kind);
        let verb = if is_update { "Updating" } else { "Installing" };
        self.set_status_banner(format!("{verb} {}...", kind.display_name()), cx);

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = altair_pm::install_or_update_package_manager(kind, is_update, &http)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.installing_pm_dep = None;
                    match res {
                        Ok(msg) => {
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Success,
                                if is_update {
                                    "Updated Dependency"
                                } else {
                                    "Installed Dependency"
                                },
                                Some(kind.short_name()),
                                &msg,
                            );
                            app.set_status_banner(msg.clone(), cx);
                            app.push_toast(
                                Some("Package Manager"),
                                msg,
                                Some(ToastLevel::Success),
                                cx,
                            );
                            match kind {
                                PackageManagerKind::Node => {
                                    app.state.settings.enable_npm = true;
                                    app.state.settings.dev_tools_initialized = true;
                                    app.state.save_settings();
                                }
                                PackageManagerKind::Pipx => {
                                    app.state.settings.enable_pipx = true;
                                    app.state.settings.dev_tools_initialized = true;
                                    app.state.save_settings();
                                }
                                PackageManagerKind::Uv => {
                                    app.state.settings.enable_uv_tool = true;
                                    app.state.settings.dev_tools_initialized = true;
                                    app.state.save_settings();
                                }
                                PackageManagerKind::DotNet => {
                                    app.state.settings.enable_dotnet_tools = true;
                                    app.state.settings.dev_tools_initialized = true;
                                    app.state.save_settings();
                                }
                                PackageManagerKind::Cargo => {
                                    app.state.settings.enable_cargo = true;
                                    app.state.settings.dev_tools_v2_initialized = true;
                                    app.state.save_settings();
                                }
                                PackageManagerKind::Bun => {
                                    app.state.settings.enable_bun = true;
                                    app.state.settings.dev_tools_v2_initialized = true;
                                    app.state.save_settings();
                                }
                                _ => {}
                            }
                            app.refresh_pm_dependencies(cx);
                            app.refresh_installed_inventory(false, cx);
                        }
                        Err(err) => {
                            let msg = format!(
                                "Failed to {} {}: {err}",
                                if is_update { "update" } else { "install" },
                                kind.display_name()
                            );
                            app.log_audit(
                                AuditCategory::Errors,
                                AuditLevel::Error,
                                "Dependency Setup Failed",
                                Some(kind.short_name()),
                                &err,
                            );
                            app.set_status_banner(msg.clone(), cx);
                            app.push_toast(
                                Some("Package Manager Error"),
                                msg,
                                Some(ToastLevel::Error),
                                cx,
                            );
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Prompts for a custom executable/script path for a package manager or tool dependency.
    pub fn browse_custom_tool_path(
        &mut self,
        kind: PackageManagerKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind.tool_id().is_none() {
            return;
        }
        let prompt = format!("Select executable or script for {}", kind.display_name());
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let clean = path.to_string_lossy().into_owned();
            let _ = this.update_in(window, |app, _, cx| {
                let target = match kind {
                    PackageManagerKind::Winget => &mut app.state.settings.tool_custom_paths.winget,
                    PackageManagerKind::PowerShell7 => {
                        &mut app.state.settings.tool_custom_paths.pwsh7
                    }
                    PackageManagerKind::WindowsPowerShell => return,
                    PackageManagerKind::Scoop => &mut app.state.settings.tool_custom_paths.scoop,
                    PackageManagerKind::Chocolatey => {
                        &mut app.state.settings.tool_custom_paths.chocolatey
                    }
                    PackageManagerKind::Git => &mut app.state.settings.tool_custom_paths.git,
                    PackageManagerKind::Node => &mut app.state.settings.tool_custom_paths.node,
                    PackageManagerKind::Pipx => &mut app.state.settings.tool_custom_paths.pipx,
                    PackageManagerKind::Uv => &mut app.state.settings.tool_custom_paths.uv,
                    PackageManagerKind::DotNet => &mut app.state.settings.tool_custom_paths.dotnet,
                    PackageManagerKind::Cargo => &mut app.state.settings.tool_custom_paths.cargo,
                    PackageManagerKind::Bun => &mut app.state.settings.tool_custom_paths.bun,
                    PackageManagerKind::Pip => &mut app.state.settings.tool_custom_paths.pip,
                    PackageManagerKind::Vcpkg => &mut app.state.settings.tool_custom_paths.vcpkg,
                };
                *target = Some(clean.clone());
                altair_pm::set_tool_custom_paths(app.state.settings.tool_custom_paths.clone());
                app.state.save_settings();
                app.audit_setting_change(&format!("Custom Path: {}", kind.short_name()), &clean);
                app.push_toast(
                    None,
                    format!("Set custom {} path; re-probing...", kind.short_name()),
                    Some(ToastLevel::Success),
                    cx,
                );
                app.refresh_pm_dependencies(cx);
            });
            Some(())
        })
        .detach();
    }

    /// Clears any custom executable override for `kind` and falls back to automatic detection.
    pub fn clear_custom_tool_path(&mut self, kind: PackageManagerKind, cx: &mut Context<Self>) {
        let target = match kind {
            PackageManagerKind::Winget => &mut self.state.settings.tool_custom_paths.winget,
            PackageManagerKind::PowerShell7 => &mut self.state.settings.tool_custom_paths.pwsh7,
            PackageManagerKind::WindowsPowerShell => return,
            PackageManagerKind::Scoop => &mut self.state.settings.tool_custom_paths.scoop,
            PackageManagerKind::Chocolatey => &mut self.state.settings.tool_custom_paths.chocolatey,
            PackageManagerKind::Git => &mut self.state.settings.tool_custom_paths.git,
            PackageManagerKind::Node => &mut self.state.settings.tool_custom_paths.node,
            PackageManagerKind::Pipx => &mut self.state.settings.tool_custom_paths.pipx,
            PackageManagerKind::Uv => &mut self.state.settings.tool_custom_paths.uv,
            PackageManagerKind::DotNet => &mut self.state.settings.tool_custom_paths.dotnet,
            PackageManagerKind::Cargo => &mut self.state.settings.tool_custom_paths.cargo,
            PackageManagerKind::Bun => &mut self.state.settings.tool_custom_paths.bun,
            PackageManagerKind::Pip => &mut self.state.settings.tool_custom_paths.pip,
            PackageManagerKind::Vcpkg => &mut self.state.settings.tool_custom_paths.vcpkg,
        };
        *target = None;
        altair_pm::set_tool_custom_paths(self.state.settings.tool_custom_paths.clone());
        self.state.save_settings();
        self.audit_setting_change(
            &format!("Custom Path: {}", kind.short_name()),
            "Cleared (Auto)",
        );
        self.refresh_pm_dependencies(cx);
    }
}
