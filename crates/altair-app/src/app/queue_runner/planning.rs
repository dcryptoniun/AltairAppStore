use super::super::*;

impl AltairApp {
    pub fn rollback_task(&mut self, task_id: u64, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.state.queue.iter().find(|q| q.id == task_id).cloned() else {
            return;
        };
        let Some(prev_ver) = task.previous_version.clone() else {
            self.push_toast(
                None,
                "No previous version recorded for rollback.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        };
        self.enqueue_package_op_with_options(
            task.app_slug,
            task.app_name.clone(),
            task.package_id,
            task.source,
            QueueTaskKind::Install,
            false,
            PackageOpOptions {
                version: Some(prev_ver.clone()),
                ..Default::default()
            },
            cx,
        );
        self.push_toast(
            None,
            format!("Queued rollback for {} to v{prev_ver}.", task.app_name),
            Some(ToastLevel::Info),
            cx,
        );
    }

    pub fn enqueue_selected_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let targets: Vec<altair_core::InstalledApp> = self
            .state
            .installed
            .iter()
            .filter(|app| {
                let key = app.effective_package_id();
                self.state.selected_library_ids.contains(key) && app.has_pending_update()
            })
            .cloned()
            .collect();
        let _ = window;
        self.open_update_plan_from_apps(targets, cx);
    }

    pub fn open_update_plan_all(&mut self, cx: &mut Context<Self>) {
        let apps: Vec<altair_core::InstalledApp> = self
            .state
            .actionable_updates()
            .into_iter()
            .cloned()
            .collect();
        self.open_update_plan_from_apps(apps, cx);
    }

    pub fn open_update_plan_silent(&mut self, cx: &mut Context<Self>) {
        let apps: Vec<altair_core::InstalledApp> = self
            .state
            .actionable_updates()
            .into_iter()
            .filter(|a| !a.likely_requires_admin())
            .cloned()
            .collect();
        self.open_update_plan_from_apps(apps, cx);
    }

    pub fn open_update_plan_selected(&mut self, cx: &mut Context<Self>) {
        let apps: Vec<altair_core::InstalledApp> = self
            .state
            .actionable_updates()
            .into_iter()
            .filter(|app| {
                let key = app.effective_package_id();
                self.state.selected_update_ids.contains(key)
            })
            .cloned()
            .collect();
        self.open_update_plan_from_apps(apps, cx);
    }

    pub(in crate::app) fn open_update_plan_from_apps(
        &mut self,
        apps: Vec<altair_core::InstalledApp>,
        cx: &mut Context<Self>,
    ) {
        if apps.is_empty() {
            return;
        }
        self.state.refresh_running_processes();
        let filtered: Vec<altair_core::InstalledApp> = apps
            .into_iter()
            .filter(|a| self.state.active_task_for_installed(a).is_none())
            .collect();
        if filtered.is_empty() {
            let msg = "Selected update(s) are already queued or running in Activity Queue.";
            self.set_status_banner(msg, cx);
            self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Info), cx);
            return;
        }
        let is_elevated = altair_pm::is_running_elevated();
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        let altair_channel =
            altair_pm::current_altair_install_channel(self.state.paths.is_portable);
        let entries: Vec<crate::state::UpdatePlanEntry> = filtered
            .into_iter()
            .map(|a| {
                let pkg_id = a.effective_package_id().to_string();
                let pkg_lower = pkg_id.trim().to_ascii_lowercase();
                let upd_src = a.effective_update_source();
                let is_choco_msi = pkg_lower == "chocolatey.chocolatey";
                let is_self_altair = a.is_altair_app();
                let expects_uac = if is_self_altair {
                    !is_elevated
                        && altair_channel == altair_pm::AltairInstallChannel::InnoSetup
                        && a.likely_requires_admin()
                } else {
                    auto_elevate
                        && !is_elevated
                        && altair_pm::source_requires_elevation(upd_src, &pkg_id, a.install_scope)
                };
                let host_change = self.state.installer_host_changes.get(&pkg_lower).cloned();
                let is_running = !is_self_altair && self.state.is_installed_app_running(&a);
                let special_note = if is_self_altair {
                    Some(format!(
                        "Altair self-update ({}) — uses safe verified updater handoff instead of in-process WinGet/Scoop upgrade.",
                        altair_channel.display_label()
                    ))
                } else if is_choco_msi {
                    Some("WinGet marks Chocolatey.Chocolatey as UpgradeBehavior: deny — update via Settings → Dependencies (choco upgrade chocolatey) and Pin/Ignore here.".to_string())
                } else if upd_src != a.source {
                    Some(format!(
                        "Installed via {} — updating via linked {} release fallback.",
                        a.source.display_name(),
                        upd_src.display_name()
                    ))
                } else {
                    None
                };
                let (target_location, location_preserved) = self
                    .state
                    .settings
                    .resolve_effective_update_location(
                        &pkg_id,
                        a.catalog_slug.as_deref(),
                        a.install_location.as_deref(),
                    );
                let location_locked = self
                    .state
                    .settings
                    .package_options_for(&pkg_id)
                    .or_else(|| {
                        a.catalog_slug
                            .as_deref()
                            .and_then(|s| self.state.settings.package_options_for(s))
                    })
                    .is_some_and(|o| o.lock_location);
                crate::state::UpdatePlanEntry {
                    app_slug: a.catalog_slug.clone(),
                    app_name: a.name.clone(),
                    package_id: pkg_id,
                    source: a.source,
                    update_source: upd_src,
                    installed_version: if a.installed_version.is_empty() {
                        "?".to_string()
                    } else {
                        a.installed_version.clone()
                    },
                    available_version: a.available_version.clone().unwrap_or_default(),
                    scope: a.install_scope,
                    target_location,
                    location_preserved,
                    location_locked,
                    expects_uac,
                    is_running,
                    host_change,
                    special_note,
                    selected: !is_choco_msi,
                }
            })
            .collect();
        self.state.pending_update_plan = Some(entries);
        cx.notify();
    }

    pub fn confirm_update_plan(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_update_plan_with_mode(false, cx);
    }

    pub fn confirm_update_plan_closing_running(&mut self, cx: &mut Context<Self>) {
        self.confirm_update_plan_with_mode(true, cx);
    }

    fn confirm_update_plan_with_mode(&mut self, close_running: bool, cx: &mut Context<Self>) {
        let Some(entries) = self.state.pending_update_plan.take() else {
            return;
        };
        if !close_running {
            self.finish_confirm_update_plan(entries, cx);
            return;
        }

        self.state.refresh_running_processes();
        let mut procs = Vec::new();
        for e in entries.iter().filter(|e| e.selected) {
            if let Some(inst) = self
                .state
                .find_installed_by_source_and_id(e.source, &e.package_id)
                .or_else(|| self.state.find_installed_by_package_id(&e.package_id))
                && (e.is_running || self.state.is_installed_app_running(inst))
            {
                for p in self.matching_running_process_names(inst) {
                    if !procs.contains(&p) {
                        procs.push(p);
                    }
                }
            }
        }
        if procs.is_empty() {
            self.finish_confirm_update_plan(entries, cx);
            return;
        }

        let proc_count = procs.len();
        self.set_status_banner(
            format!("Closing {proc_count} running process(es) before queueing updates..."),
            cx,
        );
        self.push_toast(
            Some("Closing Running Apps"),
            format!("Attempting graceful close for: {}", procs.join(", ")),
            Some(ToastLevel::Info),
            cx,
        );
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let outcome = tokio::task::spawn_blocking(move || {
                altair_pm::close_processes_gracefully_then_force(&procs)
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(outcome);
        });

        cx.spawn(async move |this, cx| {
            let Ok(outcome) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.refresh_running_processes();
                if !outcome.still_running.is_empty() {
                    app.push_toast(
                        Some("Process Still Running"),
                        format!(
                            "Could not close: {} — continuing update queue.",
                            outcome.still_running.join(", ")
                        ),
                        Some(ToastLevel::Warning),
                        cx,
                    );
                }
                app.finish_confirm_update_plan(entries, cx);
            });
        })
        .detach();
    }

    fn finish_confirm_update_plan(
        &mut self,
        entries: Vec<crate::state::UpdatePlanEntry>,
        cx: &mut Context<Self>,
    ) {
        let mut include_altair = false;
        let mut items: Vec<PendingUpgradeItem> = Vec::new();
        for e in entries.into_iter().filter(|e| e.selected) {
            if altair_core::is_altair_target(Some(e.update_source), &e.package_id) {
                include_altair = true;
                continue;
            }
            items.push(PendingUpgradeItem {
                app_slug: e.app_slug,
                app_name: e.app_name,
                package_id: e.package_id,
                source: e.update_source,
                previous_version: (e.installed_version != "?").then_some(e.installed_version),
            });
        }
        let count = items.len();
        self.state.selected_update_ids.clear();
        self.state.selected_library_ids.clear();
        if count > 0 {
            self.enqueue_detected_upgrades_cx(items, cx);
        }
        if include_altair {
            self.trigger_altair_self_update_from_queue(count == 0, cx);
        }
        cx.notify();
    }

    pub fn enqueue_selected_uninstalls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = window;
        let targets: Vec<_> = self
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
                        || app.quiet_uninstall_command.is_some())
            })
            .map(|a| {
                let pkg = if a.source == PackageSourceKind::Unknown {
                    a.id.clone()
                } else {
                    a.effective_package_id().to_string()
                };
                (a.catalog_slug.clone(), a.name.clone(), pkg, a.source)
            })
            .collect();
        let queued = self.enqueue_uninstall_targets(targets, true, cx);
        if queued > 0 {
            self.state.selected_library_ids.clear();
        }
    }

    pub fn enqueue_selected_catalog_installs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut selected_slugs: Vec<String> =
            self.state.selected_catalog_slugs.iter().cloned().collect();
        selected_slugs.sort();
        let selected: Vec<CatalogApp> = selected_slugs
            .into_iter()
            .filter_map(|slug| self.resolve_catalog_app(&slug))
            .collect();
        if selected.is_empty() {
            return;
        }
        let mut pending_installs = Vec::new();
        let mut pending_upgrades = Vec::new();
        for app in selected {
            if self.state.active_task_for_app(&app).is_some() {
                continue;
            }
            let Some((source, pkg_id)) = self.state.resolve_install_source_for_app(&app, false)
            else {
                continue;
            };

            if let Some(inst) = self.state.find_installed_for_app(&app).cloned() {
                if inst.has_pending_update() && !inst.is_altair_app() {
                    pending_upgrades.push(PendingUpgradeItem {
                        app_slug: Some(app.slug.clone()),
                        app_name: app.name.clone(),
                        package_id: inst.effective_package_id().to_string(),
                        source: inst.effective_update_source(),
                        previous_version: (!inst.installed_version.is_empty())
                            .then_some(inst.installed_version),
                    });
                }
            } else {
                pending_installs.push(PendingInstallItem {
                    app_slug: Some(app.slug.clone()),
                    app_name: app.name.clone(),
                    package_id: pkg_id,
                    source,
                    no_admin_required: app.no_admin_required,
                    custom_args: None,
                    version: None,
                });
            }
        }
        let n_inst = pending_installs.len();
        let n_upd = pending_upgrades.len();
        self.state.selected_catalog_slugs.clear();
        if n_inst > 0 {
            self.enqueue_detected_installs(pending_installs, window, cx);
        }
        if n_upd > 0 {
            self.enqueue_detected_upgrades(pending_upgrades, window, cx);
        }
        if n_inst + n_upd == 0 {
            self.push_toast(
                None,
                "Selected apps are already installed, up to date, or queued.",
                Some(ToastLevel::Info),
                cx,
            );
        }
        cx.notify();
    }

    pub fn install_pack(&mut self, slugs: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let mut items = Vec::new();
        for slug in slugs {
            if let Some(app) = self.resolve_catalog_app(slug)
                && self.state.find_installed_for_app(&app).is_none()
                && self.state.active_task_for_app(&app).is_none()
            {
                let Some((source, pkg_id)) = self.state.resolve_install_source_for_app(&app, false)
                else {
                    continue;
                };
                items.push(PendingInstallItem {
                    app_slug: Some(app.slug.clone()),
                    app_name: app.name.clone(),
                    package_id: pkg_id,
                    source,
                    no_admin_required: app.no_admin_required,
                    custom_args: None,
                    version: None,
                });
            }
        }
        let count = items.len();
        if count == 0 {
            self.push_toast(
                None,
                "All apps in this Starter Pack are already installed or queued.",
                Some(ToastLevel::Info),
                cx,
            );
        } else {
            self.enqueue_detected_installs(items, window, cx);
        }
    }

    pub(in crate::app) fn enqueue_detected_installs(
        &mut self,
        items: Vec<PendingInstallItem>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_detected_installs_cx(items, cx);
    }

    /// Batches machine-scope / admin-required installs under one single-UAC prompt when possible
    /// while queuing per-user/Scoop installs normally.
    pub(in crate::app) fn enqueue_detected_installs_cx(
        &mut self,
        items: Vec<PendingInstallItem>,
        cx: &mut Context<Self>,
    ) {
        let is_elevated = altair_pm::is_running_elevated();
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        let multi = items.len() > 1;
        let mut elevated_batch: Vec<QueueTask> = Vec::new();
        let mut queued_regular = 0usize;

        for item in items {
            let eff = self
                .state
                .settings
                .effective_package_options(&item.package_id);
            let is_machine = eff.scope == Some(InstallScope::Machine);
            let needs_single_uac = auto_elevate
                && !is_elevated
                && !item.no_admin_required
                && (is_machine || matches!(item.source, PackageSourceKind::Chocolatey))
                && !item.source.is_dev_tool()
                && !matches!(
                    item.source,
                    PackageSourceKind::Scoop | PackageSourceKind::MsStore
                );
            if needs_single_uac {
                if self
                    .state
                    .active_task_for_package(
                        item.app_slug.as_deref(),
                        &item.package_id,
                        item.source,
                    )
                    .is_none()
                {
                    elevated_batch.push(QueueTask {
                        id: 0,
                        app_slug: item.app_slug,
                        app_name: item.app_name,
                        package_id: item.package_id,
                        source: item.source,
                        kind: QueueTaskKind::Install,
                        status: QueueTaskStatus::Queued,
                        cancelling: false,
                        progress: 0.0,
                        speed_mbps: None,
                        logs: Vec::new(),
                        error: None,
                        previous_version: item.version,
                        target_version: None,
                        created_at: Utc::now(),
                        finished_at: None,
                    });
                } else if !multi {
                    let msg = format!(
                        "Install is already queued or running for {}.",
                        item.app_name
                    );
                    self.set_status_banner(msg.clone(), cx);
                    self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Warning), cx);
                }
            } else if self.enqueue_package_op_with_options(
                item.app_slug,
                item.app_name,
                item.package_id,
                item.source,
                QueueTaskKind::Install,
                false,
                PackageOpOptions {
                    version: item.version,
                    custom_args: item.custom_args,
                    quiet_queued_toast: multi,
                    ..Default::default()
                },
                cx,
            ) {
                queued_regular += 1;
            }
        }
        let queued_elevated = if !elevated_batch.is_empty() {
            self.enqueue_tasks_elevated_with_feedback(elevated_batch, !multi, cx)
        } else {
            0
        };
        if multi {
            let total = queued_regular + queued_elevated;
            if total > 0 {
                let msg = format!("Added {total} install(s) to Activity Queue.");
                self.set_status_banner(msg.clone(), cx);
                self.push_toast(Some("Added to Queue"), msg, Some(ToastLevel::Info), cx);
            } else {
                let msg = "Selected apps are already queued or running.";
                self.set_status_banner(msg, cx);
                self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Info), cx);
            }
        }
        self.sync_tray_status();
    }

    pub fn resolve_catalog_app(&self, slug: &str) -> Option<CatalogApp> {
        self.state.resolve_catalog_app(slug)
    }

    pub fn enqueue_install_by_slug(
        &mut self,
        slug: &str,
        prefer_scoop: bool,
        interactive: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(app) = self.resolve_catalog_app(slug) {
            self.enqueue_install_app(&app, prefer_scoop, interactive, window, cx);
        }
    }

    pub fn enqueue_install_from_source(
        &mut self,
        app: &CatalogApp,
        source: PackageSourceKind,
        package_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.state.is_effective_online() {
            self.push_toast(
                Some("Offline"),
                format!("No internet connection — cannot install {}.", app.name),
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        if let Some(existing) =
            self.state
                .active_task_for_package(Some(&app.slug), &package_id, source)
        {
            let msg = format!(
                "{} is already queued or running for {}.",
                existing.kind.label(),
                app.name
            );
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Warning), cx);
            return;
        }
        self.state.refresh_running_processes();
        let inst = self
            .state
            .find_installed_for_app(app)
            .or_else(|| self.state.find_installed_by_package_id(&package_id))
            .cloned();
        if let Some(inst_ref) = inst.as_ref()
            && !altair_core::is_altair_target(Some(source), &package_id)
            && self.state.is_installed_app_running(inst_ref)
        {
            let procs = self.matching_running_process_names(inst_ref);
            self.state.running_conflict_prompt = Some(crate::state::RunningAppPrompt {
                app_slug: Some(app.slug.clone()),
                app_name: app.name.clone(),
                package_id,
                source,
                kind: QueueTaskKind::Install,
                process_names: procs,
                interactive: false,
                version: None,
                override_location: None,
                custom_args: None,
                preserve_appdata: false,
                bulk_uninstall_targets: Vec::new(),
            });
            cx.notify();
            return;
        }
        self.enqueue_detected_installs(
            vec![PendingInstallItem {
                app_slug: Some(app.slug.clone()),
                app_name: app.name.clone(),
                package_id,
                source,
                no_admin_required: app.no_admin_required || source == PackageSourceKind::Scoop,
                custom_args: None,
                version: None,
            }],
            window,
            cx,
        );
    }

    pub fn enqueue_install_app(
        &mut self,
        app: &CatalogApp,
        prefer_scoop: bool,
        interactive: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((source, pkg_id)) = self.state.resolve_install_source_for_app(app, prefer_scoop)
        else {
            self.push_toast(
                None,
                format!("No supported package source for {}", app.name),
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        };
        if let Some(existing) = self
            .state
            .active_task_for_package(Some(&app.slug), &pkg_id, source)
        {
            let msg = format!(
                "{} is already queued or running for {}.",
                existing.kind.label(),
                app.name
            );
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Warning), cx);
            return;
        }
        self.state.refresh_running_processes();
        let inst = self
            .state
            .find_installed_for_app(app)
            .or_else(|| self.state.find_installed_by_package_id(&pkg_id))
            .cloned();
        if let Some(inst_ref) = inst.as_ref()
            && !altair_core::is_altair_target(Some(source), &pkg_id)
            && self.state.is_installed_app_running(inst_ref)
        {
            let procs = self.matching_running_process_names(inst_ref);
            self.state.running_conflict_prompt = Some(crate::state::RunningAppPrompt {
                app_slug: Some(app.slug.clone()),
                app_name: app.name.clone(),
                package_id: pkg_id,
                source,
                kind: QueueTaskKind::Install,
                process_names: procs,
                interactive,
                version: None,
                override_location: None,
                custom_args: None,
                preserve_appdata: false,
                bulk_uninstall_targets: Vec::new(),
            });
            cx.notify();
            return;
        }

        if !interactive {
            self.enqueue_detected_installs(
                vec![PendingInstallItem {
                    app_slug: Some(app.slug.clone()),
                    app_name: app.name.clone(),
                    package_id: pkg_id,
                    source,
                    no_admin_required: app.no_admin_required,
                    custom_args: None,
                    version: None,
                }],
                window,
                cx,
            );
            return;
        }

        self.enqueue_package_op(
            Some(app.slug.clone()),
            app.name.clone(),
            pkg_id,
            source,
            QueueTaskKind::Install,
            interactive,
            window,
            cx,
        );
    }

    pub fn enqueue_upgrade_by_slug(
        &mut self,
        slug: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(app) = self.resolve_catalog_app(slug) {
            let inst = self.state.find_installed_for_app(&app).cloned();
            let resolved = inst
                .as_ref()
                .map(|i| {
                    let eff_src = i.effective_update_source();
                    if (i.source == PackageSourceKind::Unknown
                        || eff_src == PackageSourceKind::GitHub)
                        && let Some(repo) = self.state.custom_or_catalog_github_repo(i)
                    {
                        (PackageSourceKind::GitHub, repo)
                    } else {
                        (eff_src, i.effective_package_id().to_string())
                    }
                })
                .or_else(|| {
                    app.sources
                        .preferred(&self.state.settings.source_priority)
                        .map(|(src, id)| (src, id.to_string()))
                });
            let Some((src, pkg_id)) = resolved else {
                return;
            };
            if !self.state.is_effective_online() {
                self.push_toast(
                    Some("Offline"),
                    format!("No internet connection — cannot update {}.", app.name),
                    Some(ToastLevel::Warning),
                    cx,
                );
                return;
            }
            if altair_core::is_altair_target(Some(src), &pkg_id) {
                self.trigger_altair_self_update_from_queue(true, cx);
                return;
            }
            if let Some(existing) =
                self.state
                    .active_task_for_package(Some(&app.slug), &pkg_id, src)
            {
                let msg = format!(
                    "{} is already queued or running for {}.",
                    existing.kind.label(),
                    app.name
                );
                self.set_status_banner(msg.clone(), cx);
                self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Warning), cx);
                return;
            }
            self.state.refresh_running_processes();
            if let Some(inst_ref) = inst.as_ref()
                && self.state.is_installed_app_running(inst_ref)
            {
                let procs = self.matching_running_process_names(inst_ref);
                self.state.running_conflict_prompt = Some(crate::state::RunningAppPrompt {
                    app_slug: Some(app.slug),
                    app_name: app.name,
                    package_id: pkg_id,
                    source: src,
                    kind: QueueTaskKind::Update,
                    process_names: procs,
                    interactive: false,
                    version: None,
                    override_location: None,
                    custom_args: None,
                    preserve_appdata: false,
                    bulk_uninstall_targets: Vec::new(),
                });
                cx.notify();
                return;
            }
            let prev_ver = inst.map(|i| i.installed_version).filter(|v| !v.is_empty());
            self.enqueue_detected_upgrades(
                vec![PendingUpgradeItem {
                    app_slug: Some(app.slug.clone()),
                    app_name: app.name.clone(),
                    package_id: pkg_id,
                    source: src,
                    previous_version: prev_ver,
                }],
                window,
                cx,
            );
        }
    }

    pub fn enqueue_upgrade_raw(
        &mut self,
        name: &str,
        package_id: &str,
        source: PackageSourceKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.state.is_effective_online() {
            self.push_toast(
                Some("Offline"),
                format!("No internet connection — cannot update {name}."),
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        if altair_core::is_altair_target(Some(source), package_id) {
            self.trigger_altair_self_update_from_queue(true, cx);
            return;
        }
        let mut effective_source = source;
        let mut effective_pkg_id = package_id.to_string();
        let inst = self
            .state
            .find_installed_by_source_and_id(source, package_id)
            .or_else(|| self.state.find_installed_by_package_id(package_id))
            .cloned();
        if (effective_source == PackageSourceKind::Unknown
            || (effective_source == PackageSourceKind::GitHub && !effective_pkg_id.contains('/')))
            && let Some(inst_ref) = inst.as_ref()
            && let Some(repo) = self.state.custom_or_catalog_github_repo(inst_ref)
        {
            effective_source = PackageSourceKind::GitHub;
            effective_pkg_id = repo;
        }
        if effective_source == PackageSourceKind::GitHub
            && !self.state.settings.enable_github_releases
        {
            self.push_toast(
                Some("GitHub Disabled"),
                "GitHub Releases source is disabled in Settings → Packages & Hooks.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        if let Some(existing) = self.state.active_task_for_package(
            inst.as_ref().and_then(|i| i.catalog_slug.as_deref()),
            &effective_pkg_id,
            effective_source,
        ) {
            let msg = format!(
                "{} is already queued or running for {name}.",
                existing.kind.label()
            );
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Warning), cx);
            return;
        }
        self.state.refresh_running_processes();
        if let Some(inst_ref) = inst.as_ref()
            && self.state.is_installed_app_running(inst_ref)
        {
            let procs = self.matching_running_process_names(inst_ref);
            self.state.running_conflict_prompt = Some(crate::state::RunningAppPrompt {
                app_slug: inst_ref.catalog_slug.clone(),
                app_name: name.to_string(),
                package_id: effective_pkg_id,
                source: effective_source,
                kind: QueueTaskKind::Update,
                process_names: procs,
                interactive: false,
                version: None,
                override_location: None,
                custom_args: None,
                preserve_appdata: false,
                bulk_uninstall_targets: Vec::new(),
            });
            cx.notify();
            return;
        }
        let prev_ver = inst
            .as_ref()
            .map(|i| i.installed_version.clone())
            .filter(|v| !v.is_empty());
        let app_slug = inst.and_then(|i| i.catalog_slug);
        self.enqueue_detected_upgrades(
            vec![PendingUpgradeItem {
                app_slug,
                app_name: name.to_string(),
                package_id: effective_pkg_id,
                source: effective_source,
                previous_version: prev_ver,
            }],
            window,
            cx,
        );
    }

    pub(in crate::app) fn matching_running_process_names(
        &self,
        inst: &InstalledApp,
    ) -> Vec<String> {
        altair_pm::matched_running_processes(inst, &self.state.running_processes)
    }

    /// Resolves the running-app conflict modal by optionally closing running processes first
    /// (graceful close first, then force-kill fallback) before queueing the operation.
    pub fn resolve_running_app_prompt(
        &mut self,
        close_app: bool,
        proceed: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(prompt) = self.state.running_conflict_prompt.take() else {
            return;
        };
        cx.notify();
        if !proceed {
            return;
        }
        if !close_app || prompt.process_names.is_empty() {
            self.dispatch_prompted_op(prompt, cx);
            return;
        }

        let procs = prompt.process_names.clone();
        self.set_status_banner(
            format!("Closing {} before continuing...", prompt.app_name),
            cx,
        );
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let outcome = tokio::task::spawn_blocking(move || {
                altair_pm::close_processes_gracefully_then_force(&procs)
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(outcome);
        });

        cx.spawn(async move |this, cx| {
            let Ok(outcome) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.refresh_running_processes();
                if !outcome.still_running.is_empty() {
                    app.push_toast(
                        Some("Process Still Running"),
                        format!(
                            "Could not close: {} — continuing queued action.",
                            outcome.still_running.join(", ")
                        ),
                        Some(ToastLevel::Warning),
                        cx,
                    );
                }
                app.dispatch_prompted_op(prompt, cx);
            });
        })
        .detach();
    }

    pub(in crate::app) fn dispatch_prompted_op(
        &mut self,
        prompt: crate::state::RunningAppPrompt,
        cx: &mut Context<Self>,
    ) {
        if prompt.kind == QueueTaskKind::Update {
            let prev_ver = self
                .state
                .find_installed_by_source_and_id(prompt.source, &prompt.package_id)
                .or_else(|| self.state.find_installed_by_package_id(&prompt.package_id))
                .map(|i| i.installed_version.clone())
                .filter(|v| !v.is_empty());
            self.enqueue_detected_upgrades_cx(
                vec![PendingUpgradeItem {
                    app_slug: prompt.app_slug,
                    app_name: prompt.app_name,
                    package_id: prompt.package_id,
                    source: prompt.source,
                    previous_version: prev_ver,
                }],
                cx,
            );
        } else if prompt.kind == QueueTaskKind::Uninstall {
            if !prompt.bulk_uninstall_targets.is_empty() {
                self.enqueue_uninstall_targets_with_cleanup(
                    prompt.bulk_uninstall_targets,
                    false,
                    prompt.preserve_appdata,
                    cx,
                );
            } else {
                self.enqueue_uninstall_targets_with_cleanup(
                    vec![(
                        prompt.app_slug,
                        prompt.app_name,
                        prompt.package_id,
                        prompt.source,
                    )],
                    false,
                    prompt.preserve_appdata,
                    cx,
                );
            }
        } else if prompt.kind == QueueTaskKind::Install
            && !prompt.interactive
            && prompt.override_location.is_none()
        {
            let no_admin_required = prompt
                .app_slug
                .as_deref()
                .and_then(|s| self.resolve_catalog_app(s))
                .is_some_and(|a| a.no_admin_required)
                || prompt.source == PackageSourceKind::Scoop;
            self.enqueue_detected_installs_cx(
                vec![PendingInstallItem {
                    app_slug: prompt.app_slug,
                    app_name: prompt.app_name,
                    package_id: prompt.package_id,
                    source: prompt.source,
                    no_admin_required,
                    custom_args: prompt.custom_args,
                    version: prompt.version,
                }],
                cx,
            );
        } else {
            self.enqueue_package_op_with_options(
                prompt.app_slug,
                prompt.app_name,
                prompt.package_id,
                prompt.source,
                prompt.kind,
                prompt.interactive,
                PackageOpOptions {
                    version: prompt.version,
                    override_location: prompt.override_location,
                    custom_args: prompt.custom_args,
                    ..Default::default()
                },
                cx,
            );
        }
    }
}
