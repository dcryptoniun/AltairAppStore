use super::*;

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
                let key = app.winget_id.as_deref().unwrap_or(&app.id);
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

    pub fn open_update_plan_selected(&mut self, cx: &mut Context<Self>) {
        let apps: Vec<altair_core::InstalledApp> = self
            .state
            .actionable_updates()
            .into_iter()
            .filter(|app| {
                let key = app.winget_id.as_deref().unwrap_or(&app.id);
                self.state.selected_update_ids.contains(key)
            })
            .cloned()
            .collect();
        self.open_update_plan_from_apps(apps, cx);
    }

    fn open_update_plan_from_apps(
        &mut self,
        apps: Vec<altair_core::InstalledApp>,
        cx: &mut Context<Self>,
    ) {
        if apps.is_empty() {
            return;
        }
        let is_elevated = altair_pm::is_running_elevated();
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        let entries: Vec<crate::state::UpdatePlanEntry> = apps
            .into_iter()
            .map(|a| {
                let pkg_id = a.winget_id.clone().unwrap_or_else(|| a.id.clone());
                let pkg_lower = pkg_id.trim().to_ascii_lowercase();
                let is_choco_msi = pkg_lower == "chocolatey.chocolatey";
                let expects_uac = auto_elevate
                    && !is_elevated
                    && a.likely_requires_admin()
                    && !matches!(a.source, PackageSourceKind::Scoop);
                let host_change = self.state.installer_host_changes.get(&pkg_lower).cloned();
                let is_running = self.state.is_installed_app_running(&a);
                let special_note = if is_choco_msi {
                    Some("WinGet marks Chocolatey.Chocolatey as UpgradeBehavior: deny — update via Settings → Dependencies (choco upgrade chocolatey) and Pin/Ignore here.".to_string())
                } else {
                    None
                };
                crate::state::UpdatePlanEntry {
                    app_slug: a.catalog_slug.clone(),
                    app_name: a.name.clone(),
                    package_id: pkg_id,
                    source: a.source,
                    installed_version: if a.installed_version.is_empty() {
                        "?".to_string()
                    } else {
                        a.installed_version.clone()
                    },
                    available_version: a.available_version.clone().unwrap_or_default(),
                    scope: a.install_scope,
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

    pub fn confirm_update_plan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entries) = self.state.pending_update_plan.take() else {
            return;
        };
        let items: Vec<PendingUpgradeItem> = entries
            .into_iter()
            .filter(|e| e.selected)
            .map(|e| PendingUpgradeItem {
                app_slug: e.app_slug,
                app_name: e.app_name,
                package_id: e.package_id,
                source: e.source,
                previous_version: (e.installed_version != "?").then_some(e.installed_version),
            })
            .collect();
        let count = items.len();
        if count > 0 {
            self.state.selected_update_ids.clear();
            self.state.selected_library_ids.clear();
            self.enqueue_detected_upgrades(items, window, cx);
            self.push_toast(
                None,
                format!("Queued {count} reviewed update(s)."),
                Some(ToastLevel::Info),
                cx,
            );
        }
        cx.notify();
    }

    pub fn enqueue_selected_uninstalls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let targets: Vec<_> = self
            .state
            .installed
            .iter()
            .filter(|app| {
                let key = app.winget_id.as_deref().unwrap_or(&app.id);
                self.state.selected_library_ids.contains(key)
                    && app.source != PackageSourceKind::Unknown
            })
            .map(|a| {
                (
                    a.catalog_slug.clone(),
                    a.name.clone(),
                    a.winget_id.clone().unwrap_or_else(|| a.id.clone()),
                    a.source,
                )
            })
            .collect();
        let count = targets.len();
        for (slug, name, pkg_id, src) in targets {
            self.enqueue_package_op(
                slug,
                name,
                pkg_id,
                src,
                QueueTaskKind::Uninstall,
                false,
                window,
                cx,
            );
        }
        if count > 0 {
            self.state.selected_library_ids.clear();
            self.push_toast(
                None,
                format!("Queued uninstall for {count} selected app(s)."),
                Some(ToastLevel::Info),
                cx,
            );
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
            let (source, pkg_id) = if self.state.settings.prefer_portable_scoop
                && let Some(scoop_id) = &app.sources.scoop
            {
                (PackageSourceKind::Scoop, scoop_id.clone())
            } else if let Some((src, id)) =
                app.sources.preferred(&self.state.settings.source_priority)
            {
                (src, id.to_string())
            } else {
                continue;
            };

            if let Some(inst) = self.state.find_installed_for_app(&app).cloned() {
                if inst.has_pending_update() {
                    pending_upgrades.push(PendingUpgradeItem {
                        app_slug: Some(app.slug.clone()),
                        app_name: app.name.clone(),
                        package_id: inst.winget_id.unwrap_or(inst.id),
                        source: inst.source,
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
                "All selected apps are already installed and up to date.",
                Some(ToastLevel::Info),
                cx,
            );
        } else {
            self.push_toast(
                None,
                format!("Queued {n_inst} install(s) and {n_upd} update(s)."),
                Some(ToastLevel::Success),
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
            {
                let (source, pkg_id) = if self.state.settings.prefer_portable_scoop
                    && let Some(scoop_id) = &app.sources.scoop
                {
                    (PackageSourceKind::Scoop, scoop_id.clone())
                } else if let Some((src, id)) =
                    app.sources.preferred(&self.state.settings.source_priority)
                {
                    (src, id.to_string())
                } else {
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
                "All apps in this Starter Pack are already installed.",
                Some(ToastLevel::Info),
                cx,
            );
        } else {
            self.enqueue_detected_installs(items, window, cx);
            self.push_toast(
                None,
                format!("Queued {count} app(s) from Starter Pack"),
                Some(ToastLevel::Info),
                cx,
            );
        }
    }

    /// Batches machine-scope / admin-required installs under one single-UAC prompt when possible
    /// while queuing per-user/Scoop installs normally.
    pub(super) fn enqueue_detected_installs(
        &mut self,
        items: Vec<PendingInstallItem>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_elevated = altair_pm::is_running_elevated();
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        let mut elevated_batch: Vec<QueueTask> = Vec::new();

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
                && !matches!(item.source, PackageSourceKind::Scoop);
            if needs_single_uac {
                elevated_batch.push(QueueTask {
                    id: 0,
                    app_slug: item.app_slug,
                    app_name: item.app_name,
                    package_id: item.package_id,
                    source: item.source,
                    kind: QueueTaskKind::Install,
                    status: QueueTaskStatus::Queued,
                    progress: 0.0,
                    speed_mbps: None,
                    logs: Vec::new(),
                    error: None,
                    previous_version: item.version,
                    created_at: Utc::now(),
                    finished_at: None,
                });
            } else {
                self.enqueue_package_op_with_options(
                    item.app_slug,
                    item.app_name,
                    item.package_id,
                    item.source,
                    QueueTaskKind::Install,
                    false,
                    PackageOpOptions {
                        version: item.version,
                        custom_args: item.custom_args,
                        ..Default::default()
                    },
                    cx,
                );
            }
        }
        if !elevated_batch.is_empty() {
            self.enqueue_tasks_elevated_cx(elevated_batch, cx);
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
        self.enqueue_detected_installs(
            vec![PendingInstallItem {
                app_slug: Some(app.slug.clone()),
                app_name: app.name.clone(),
                package_id,
                source,
                no_admin_required: app.no_admin_required,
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
        let (source, pkg_id) = if (prefer_scoop || self.state.settings.prefer_portable_scoop)
            && let Some(scoop_id) = &app.sources.scoop
        {
            (PackageSourceKind::Scoop, scoop_id.clone())
        } else if let Some((src, id)) = app.sources.preferred(&self.state.settings.source_priority)
        {
            (src, id.to_string())
        } else {
            self.push_toast(
                None,
                format!("No supported package source for {}", app.name),
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        };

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
        if let Some(app) = self.resolve_catalog_app(slug)
            && let Some((src, id)) = app.sources.preferred(&self.state.settings.source_priority)
        {
            if !self.state.is_effective_online() {
                self.push_toast(
                    Some("Offline"),
                    format!("No internet connection — cannot update {}.", app.name),
                    Some(ToastLevel::Warning),
                    cx,
                );
                return;
            }
            if let Some(inst) = self.state.find_installed_for_app(&app).cloned()
                && self.state.is_installed_app_running(&inst)
            {
                let procs = self.matching_running_process_names(&inst);
                self.state.running_conflict_prompt = Some(crate::state::RunningAppPrompt {
                    app_slug: Some(app.slug),
                    app_name: app.name,
                    package_id: id.to_string(),
                    source: src,
                    kind: QueueTaskKind::Update,
                    process_names: procs,
                });
                cx.notify();
                return;
            }
            let prev_ver = self
                .state
                .find_installed_for_app(&app)
                .map(|i| i.installed_version.clone())
                .filter(|v| !v.is_empty());
            self.enqueue_detected_upgrades(
                vec![PendingUpgradeItem {
                    app_slug: Some(app.slug.clone()),
                    app_name: app.name.clone(),
                    package_id: id.to_string(),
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
        if let Some(inst) = self.state.find_installed_by_package_id(package_id).cloned()
            && self.state.is_installed_app_running(&inst)
        {
            let procs = self.matching_running_process_names(&inst);
            self.state.running_conflict_prompt = Some(crate::state::RunningAppPrompt {
                app_slug: inst.catalog_slug,
                app_name: name.to_string(),
                package_id: package_id.to_string(),
                source,
                kind: QueueTaskKind::Update,
                process_names: procs,
            });
            cx.notify();
            return;
        }
        let prev_ver = self
            .state
            .find_installed_by_package_id(package_id)
            .map(|i| i.installed_version.clone())
            .filter(|v| !v.is_empty());
        self.enqueue_detected_upgrades(
            vec![PendingUpgradeItem {
                app_slug: None,
                app_name: name.to_string(),
                package_id: package_id.to_string(),
                source,
                previous_version: prev_ver,
            }],
            window,
            cx,
        );
    }

    fn matching_running_process_names(&self, inst: &InstalledApp) -> Vec<String> {
        let mut names = Vec::new();
        for proc_name in &self.state.running_processes {
            let mut single = std::collections::HashSet::new();
            single.insert(proc_name.clone());
            if altair_pm::is_app_running(inst, &single) {
                names.push(proc_name.clone());
            }
        }
        names.sort();
        names.dedup();
        names
    }

    /// Resolves the running-app conflict modal by optionally terminating the running process first.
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
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let _ = tokio::task::spawn_blocking(move || {
                for proc_stem in procs {
                    let clean = proc_stem.trim();
                    if clean.is_empty()
                        || !clean
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                    {
                        continue;
                    }
                    let exe_name = if clean.to_ascii_lowercase().ends_with(".exe") {
                        clean.to_string()
                    } else {
                        format!("{clean}.exe")
                    };
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        let _ = std::process::Command::new("taskkill")
                            .args(["/IM", &exe_name, "/F", "/T"])
                            .creation_flags(0x0800_0000)
                            .status();
                    }
                }
            })
            .await;
            let _ = tx.send(());
        });

        cx.spawn(async move |this, cx| {
            let _ = rx.await;
            let _ = this.update(cx, |app, cx| {
                app.dispatch_prompted_op(prompt, cx);
            });
        })
        .detach();
    }

    fn dispatch_prompted_op(
        &mut self,
        prompt: crate::state::RunningAppPrompt,
        cx: &mut Context<Self>,
    ) {
        if prompt.kind == QueueTaskKind::Update {
            let prev_ver = self
                .state
                .find_installed_by_package_id(&prompt.package_id)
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
        } else {
            self.enqueue_package_op_with_options(
                prompt.app_slug,
                prompt.app_name,
                prompt.package_id,
                prompt.source,
                prompt.kind,
                false,
                PackageOpOptions::default(),
                cx,
            );
        }
    }

    /// Syncs the App Detail `--location` and `--override` inputs with saved overrides for `package_id`.
    pub fn sync_detail_option_inputs(
        &mut self,
        package_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = self
            .state
            .settings
            .package_options_for(package_id)
            .cloned()
            .unwrap_or_default();
        let loc = saved.custom_location.unwrap_or_default();
        let args = saved.custom_args.unwrap_or_default();
        self.detail_location_input
            .update(cx, |inp, cx| inp.set_value(loc, window, cx));
        self.detail_override_input
            .update(cx, |inp, cx| inp.set_value(args, window, cx));
        cx.notify();
    }

    /// Saves persistent per-package install & update overrides from App Detail.
    pub fn save_detail_package_options(
        &mut self,
        package_id: &str,
        mutate: impl FnOnce(&mut altair_core::PackageInstallOptions),
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let mut opts = self
            .state
            .settings
            .package_options_for(package_id)
            .cloned()
            .unwrap_or_default();
        if window.is_some() {
            let loc = self
                .detail_location_input
                .read(cx)
                .value()
                .trim()
                .to_string();
            let args = self
                .detail_override_input
                .read(cx)
                .value()
                .trim()
                .to_string();
            opts.custom_location = (!loc.is_empty()).then_some(loc);
            opts.custom_args = (!args.is_empty()).then_some(args);
        }
        mutate(&mut opts);
        self.state.settings.set_package_options(package_id, opts);
        self.state.save_settings();
        self.audit_setting_change("Per-App Install Options", package_id);
        cx.notify();
    }

    /// Clears persisted per-package overrides for `package_id`.
    pub fn reset_detail_package_options(
        &mut self,
        package_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state
            .settings
            .set_package_options(package_id, altair_core::PackageInstallOptions::default());
        self.state.save_settings();
        self.sync_detail_option_inputs(package_id, window, cx);
        self.push_toast(
            None,
            format!("Reset custom options for {package_id} to global defaults."),
            Some(ToastLevel::Info),
            cx,
        );
    }

    pub fn enqueue_install_from_detail(
        &mut self,
        slug: &str,
        prefer_scoop: bool,
        interactive: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(app) = self.resolve_catalog_app(slug) else {
            return;
        };
        let (source, pkg_id) = if (prefer_scoop || self.state.settings.prefer_portable_scoop)
            && let Some(scoop_id) = &app.sources.scoop
        {
            (PackageSourceKind::Scoop, scoop_id.clone())
        } else if let Some((src, id)) = app.sources.preferred(&self.state.settings.source_priority)
        {
            (src, id.to_string())
        } else {
            self.push_toast(
                None,
                format!("No supported package source for {}", app.name),
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        };
        let _ = window;

        let custom_loc = {
            let v = self
                .detail_location_input
                .read(cx)
                .value()
                .trim()
                .to_string();
            (!v.is_empty()).then_some(v)
        };
        let custom_args = {
            let v = self
                .detail_override_input
                .read(cx)
                .value()
                .trim()
                .to_string();
            (!v.is_empty()).then_some(v)
        };
        let version = self.state.selected_install_version.clone();

        if !interactive && custom_loc.is_none() {
            self.enqueue_detected_installs(
                vec![PendingInstallItem {
                    app_slug: Some(app.slug),
                    app_name: app.name,
                    package_id: pkg_id,
                    source,
                    no_admin_required: app.no_admin_required,
                    custom_args,
                    version,
                }],
                window,
                cx,
            );
            return;
        }

        self.enqueue_package_op_with_options(
            Some(app.slug),
            app.name,
            pkg_id,
            source,
            QueueTaskKind::Install,
            interactive,
            PackageOpOptions {
                version,
                override_location: custom_loc,
                custom_args,
                ..Default::default()
            },
            cx,
        );
    }

    pub fn enqueue_update_all_cx(&mut self, cx: &mut Context<Self>) {
        let pending: Vec<_> = self
            .state
            .actionable_updates()
            .into_iter()
            .map(|a| PendingUpgradeItem {
                app_slug: a.catalog_slug.clone(),
                app_name: a.name.clone(),
                package_id: a.winget_id.clone().unwrap_or_else(|| a.id.clone()),
                source: a.source,
                previous_version: (!a.installed_version.is_empty())
                    .then(|| a.installed_version.clone()),
            })
            .collect();
        self.enqueue_detected_upgrades_cx(pending, cx);
    }

    /// Enqueues updates using auto-detected install scope (`All Users` vs `Per-User`).
    /// When `auto_elevate_admin_packages` is enabled, admin-required packages batch automatically
    /// into a single UAC prompt instead of hitting predictable permission / `1603` failures.
    fn enqueue_detected_upgrades(
        &mut self,
        items: Vec<PendingUpgradeItem>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_detected_upgrades_cx(items, cx);
    }

    fn enqueue_detected_upgrades_cx(
        &mut self,
        items: Vec<PendingUpgradeItem>,
        cx: &mut Context<Self>,
    ) {
        let is_elevated = altair_pm::is_running_elevated();
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        let mut elevated_batch: Vec<QueueTask> = Vec::new();
        for item in items {
            let inst = self.state.find_installed_by_package_id(&item.package_id);
            let detected_scope = inst.and_then(|a| a.install_scope);
            let needs_admin = auto_elevate
                && !is_elevated
                && inst.is_some_and(|a| a.likely_requires_admin())
                && !matches!(item.source, PackageSourceKind::Scoop);
            if needs_admin {
                elevated_batch.push(QueueTask {
                    id: 0,
                    app_slug: item.app_slug,
                    app_name: item.app_name,
                    package_id: item.package_id,
                    source: item.source,
                    kind: QueueTaskKind::Update,
                    status: QueueTaskStatus::Queued,
                    progress: 0.0,
                    speed_mbps: None,
                    logs: Vec::new(),
                    error: None,
                    previous_version: item.previous_version,
                    created_at: Utc::now(),
                    finished_at: None,
                });
            } else {
                self.enqueue_package_op_with_options(
                    item.app_slug,
                    item.app_name,
                    item.package_id,
                    item.source,
                    QueueTaskKind::Update,
                    false,
                    PackageOpOptions {
                        previous_version: item.previous_version,
                        scope_override: detected_scope,
                        ..Default::default()
                    },
                    cx,
                );
            }
        }
        if !elevated_batch.is_empty() {
            self.enqueue_tasks_elevated_cx(elevated_batch, cx);
        }
        self.sync_tray_status();
    }

    pub fn enqueue_uninstall(
        &mut self,
        name: &str,
        package_id: &str,
        source: PackageSourceKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_package_op(
            None,
            name.to_string(),
            package_id.to_string(),
            source,
            QueueTaskKind::Uninstall,
            false,
            window,
            cx,
        );
    }

    pub fn cancel_task(&mut self, task_id: u64, cx: &mut Context<Self>) {
        if let Some(flag) = self.cancel_flags.get(&task_id) {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(t) = self.state.queue.iter_mut().find(|q| q.id == task_id)
            && t.status.is_active()
        {
            t.status = QueueTaskStatus::Cancelled;
            t.finished_at = Some(Utc::now());
            t.logs
                .push("[altair] Operation cancelled by user.".to_string());
        }
        cx.notify();
    }

    /// Removes a single finished/failed/cancelled entry from the Activity Queue.
    pub fn remove_queue_task(&mut self, task_id: u64, cx: &mut Context<Self>) {
        self.state
            .queue
            .retain(|t| !(t.id == task_id && !t.status.is_active()));
        cx.notify();
    }

    /// Clears captured terminal log lines for a single queue task.
    pub fn clear_task_logs(&mut self, task_id: u64, cx: &mut Context<Self>) {
        if let Some(t) = self.state.queue.iter_mut().find(|q| q.id == task_id) {
            t.logs.clear();
            cx.notify();
        }
    }

    /// Clears captured terminal log lines across all queue entries without removing tasks.
    pub fn clear_all_queue_logs(&mut self, cx: &mut Context<Self>) {
        for task in &mut self.state.queue {
            task.logs.clear();
        }
        cx.notify();
    }

    /// Opens the App Detail screen for a queued task via its catalog slug, installed match, or curated WinGet ID.
    pub fn open_queue_task_detail(
        &mut self,
        app_slug: Option<&str>,
        package_id: &str,
        cx: &mut Context<Self>,
    ) {
        if let Some(slug) = app_slug
            && self.state.resolve_catalog_app(slug).is_some()
        {
            self.open_app_detail(slug, cx);
            return;
        }
        if let Some(inst) = self.state.find_installed_by_package_id(package_id).cloned() {
            self.open_installed_app_detail(&inst, cx);
            return;
        }
        if let Some(slug) = self
            .state
            .curated_apps
            .iter()
            .find(|a| {
                a.sources
                    .winget
                    .as_deref()
                    .is_some_and(|w| w.eq_ignore_ascii_case(package_id))
            })
            .map(|a| a.slug.clone())
        {
            self.open_app_detail(&slug, cx);
            return;
        }
        self.push_toast(
            None,
            format!("No cached detail entry available for {package_id}."),
            Some(ToastLevel::Info),
            cx,
        );
    }

    pub fn retry_task(&mut self, task_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.state.queue.iter().find(|q| q.id == task_id).cloned() else {
            return;
        };
        let is_tech_mismatch =
            altair_pm::is_clean_upgrade_error(task.error.as_deref(), &task.package_id);
        let inst = self.state.find_installed_by_package_id(&task.package_id);
        let detected_scope = inst.and_then(|a| a.install_scope);
        let is_elevated = altair_pm::is_running_elevated();
        let needs_admin = !is_elevated
            && self.state.settings.auto_elevate_admin_packages
            && task.source != PackageSourceKind::Scoop
            && (inst.is_some_and(|a| a.likely_requires_admin())
                || (is_tech_mismatch
                    && detected_scope == Some(altair_core::InstallScope::Machine)));
        if needs_admin {
            self.enqueue_tasks_elevated(vec![task], window, cx);
            return;
        }
        self.enqueue_package_op_inner(
            task.app_slug,
            task.app_name,
            task.package_id,
            task.source,
            task.kind,
            false,
            PackageOpOptions {
                previous_version: task.previous_version,
                scope_override: detected_scope,
                clean_upgrade: is_tech_mismatch,
                ..Default::default()
            },
            cx,
        );
    }

    /// Replaces a failed `Chocolatey.Chocolatey` WinGet upgrade with a native `choco upgrade chocolatey` job.
    pub fn upgrade_chocolatey_via_choco(
        &mut self,
        failed_task_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remove_queue_task(failed_task_id, cx);
        let choco_task = QueueTask {
            id: 0,
            app_slug: None,
            app_name: "Chocolatey".to_string(),
            package_id: "chocolatey".to_string(),
            source: PackageSourceKind::Chocolatey,
            kind: QueueTaskKind::Update,
            status: QueueTaskStatus::Queued,
            progress: 0.0,
            speed_mbps: None,
            previous_version: None,
            logs: Vec::new(),
            error: None,
            created_at: Utc::now(),
            finished_at: None,
        };
        if !altair_pm::is_running_elevated() {
            self.enqueue_tasks_elevated(vec![choco_task], window, cx);
        } else {
            self.enqueue_package_op_with_options(
                None,
                "Chocolatey".to_string(),
                "chocolatey".to_string(),
                PackageSourceKind::Chocolatey,
                QueueTaskKind::Update,
                false,
                PackageOpOptions::default(),
                cx,
            );
        }
    }

    /// Retries a single failed/cancelled task in a one-shot UAC-elevated runner.
    pub fn retry_task_as_admin(
        &mut self,
        task_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.state.queue.iter().find(|q| q.id == task_id).cloned() else {
            return;
        };
        if task.source == PackageSourceKind::Scoop {
            self.push_toast(
                None,
                "Scoop packages run per-user without Administrator elevation; retrying normally.",
                Some(ToastLevel::Info),
                cx,
            );
            self.retry_task(task_id, window, cx);
            return;
        }
        self.enqueue_tasks_elevated(vec![task], window, cx);
    }

    /// Retries all unique failed tasks normally without forcing elevation.
    pub fn retry_all_failed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let failed: Vec<QueueTask> = self.state.failed_tasks().into_iter().cloned().collect();
        if failed.is_empty() {
            self.push_toast(
                None,
                "No failed tasks in the Queue to retry.",
                Some(ToastLevel::Info),
                cx,
            );
            return;
        }
        for task in failed {
            self.retry_task(task.id, window, cx);
        }
    }

    /// Retries all unique failed tasks sequentially under a single UAC elevation prompt.
    pub fn retry_all_failed_as_admin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let failed: Vec<QueueTask> = self.state.failed_tasks().into_iter().cloned().collect();
        if failed.is_empty() {
            self.push_toast(
                None,
                "No failed tasks in the Queue to retry.",
                Some(ToastLevel::Info),
                cx,
            );
            return;
        }
        self.enqueue_tasks_elevated(failed, window, cx);
    }

    fn enqueue_tasks_elevated(
        &mut self,
        source_tasks: Vec<QueueTask>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_tasks_elevated_cx(source_tasks, cx);
    }

    pub(super) fn enqueue_tasks_elevated_cx(
        &mut self,
        source_tasks: Vec<QueueTask>,
        cx: &mut Context<Self>,
    ) {
        let mut queued_tasks: Vec<(u64, String, QueueTaskKind, ElevatedCommandSpec)> = Vec::new();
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
                        ..Default::default()
                    },
                    cx,
                );
                continue;
            }
            if self.state.queue.iter().any(|q| {
                q.status.is_active()
                    && q.kind == task.kind
                    && q.package_id.eq_ignore_ascii_case(&task.package_id)
            }) {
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
            let custom_dir = effective_opts
                .custom_location
                .or_else(|| self.state.settings.custom_install_dir.clone());
            let inst = self.state.find_installed_by_package_id(&task.package_id);
            let detected_scope = inst.and_then(|a| a.install_scope);
            let detected_msi = inst.is_some_and(|a| a.is_msi());
            let spec = build_elevated_command_spec(
                &task,
                scope,
                detected_scope,
                detected_msi,
                arch,
                custom_dir,
                effective_opts.custom_args.clone(),
                effective_opts.no_desktop_shortcut && task.kind != QueueTaskKind::Uninstall,
                effective_opts.no_start_menu_shortcuts && task.kind != QueueTaskKind::Uninstall,
            );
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
            self.push_toast(
                None,
                "Selected tasks are already running in Queue.",
                Some(ToastLevel::Info),
                cx,
            );
            return;
        }
        cx.notify();

        let specs: Vec<ElevatedCommandSpec> =
            queued_tasks.iter().map(|(_, _, _, s)| s.clone()).collect();
        let meta: Vec<(u64, String, QueueTaskKind)> = queued_tasks
            .into_iter()
            .map(|(id, nm, kd, _)| (id, nm, kd))
            .collect();

        let rt = self.state.runtime.clone();
        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let (tx, mut rx) = mpsc::unbounded_channel::<ElevatedBatchEvent>();
        rt.spawn(async move {
            altair_pm::run_elevated_batch(specs, prefer_pwsh7, tx).await;
        });

        cx.spawn(async move |this, cx| {
            let mut succeeded = 0usize;
            let mut failed = 0usize;
            let mut last_error: Option<String> = None;

            while let Some(first_ev) = rx.recv().await {
                let mut batch = vec![first_ev];
                while let Ok(more) = rx.try_recv() {
                    batch.push(more);
                }

                let mut pending_updates: Vec<ElevatedBatchEvent> = Vec::with_capacity(batch.len());
                for ev in batch {
                    match &ev {
                        ElevatedBatchEvent::Finished { index, result } => {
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
                        ElevatedBatchEvent::Started(_) | ElevatedBatchEvent::Output(_, _) => {}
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
                                    t.logs.push(
                                        "[admin] Running with Administrator privileges..."
                                            .to_string(),
                                    );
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
                                if let Some((pkg_id, kind)) = completed_pkg {
                                    app.state.mark_package_completed_for_updates(&pkg_id, kind);
                                }
                            }
                        }
                    }
                    cx.notify();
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
                app.refresh_installed_inventory(false, cx);
                app.notify_user_for(
                    "Altair Admin Retry",
                    &summary,
                    NotificationTarget::Queue,
                    cx,
                );
                cx.notify();
            });
        })
        .detach();
    }

    #[allow(clippy::too_many_arguments)]
    fn enqueue_package_op(
        &mut self,
        app_slug: Option<String>,
        app_name: String,
        package_id: String,
        source: PackageSourceKind,
        kind: QueueTaskKind,
        interactive: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_package_op_with_options(
            app_slug,
            app_name,
            package_id,
            source,
            kind,
            interactive,
            PackageOpOptions::default(),
            cx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn enqueue_package_op_with_options(
        &mut self,
        app_slug: Option<String>,
        app_name: String,
        package_id: String,
        source: PackageSourceKind,
        kind: QueueTaskKind,
        interactive: bool,
        opts: PackageOpOptions,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_package_op_inner(
            app_slug,
            app_name,
            package_id,
            source,
            kind,
            interactive,
            opts,
            cx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn enqueue_package_op_inner(
        &mut self,
        app_slug: Option<String>,
        app_name: String,
        package_id: String,
        source: PackageSourceKind,
        kind: QueueTaskKind,
        interactive: bool,
        opts: PackageOpOptions,
        cx: &mut Context<Self>,
    ) {
        let PackageOpOptions {
            version,
            override_location,
            custom_args,
            previous_version,
            scope_override,
            force_allusers,
            clean_upgrade,
        } = opts;
        if self.state.queue.iter().any(|q| {
            q.status.is_active() && q.kind == kind && q.package_id.eq_ignore_ascii_case(&package_id)
        }) {
            self.set_status_banner(
                format!(
                    "{} is already queued or running for {app_name}.",
                    kind.label()
                ),
                cx,
            );
            cx.notify();
            return;
        }

        let resolved_slug = app_slug.or_else(|| {
            self.state
                .curated_apps
                .iter()
                .find(|a| {
                    [
                        a.sources.winget.as_deref(),
                        a.sources.scoop.as_deref(),
                        a.sources.choco.as_deref(),
                    ]
                    .into_iter()
                    .flatten()
                    .any(|id| id.eq_ignore_ascii_case(&package_id))
                })
                .map(|a| a.slug.clone())
        });

        let leftover_publisher = self
            .state
            .installed
            .iter()
            .find(|i| {
                i.winget_id
                    .as_deref()
                    .is_some_and(|w| w.eq_ignore_ascii_case(&package_id))
                    || i.id.eq_ignore_ascii_case(&package_id)
            })
            .map(|i| i.publisher.clone())
            .or_else(|| {
                resolved_slug
                    .as_deref()
                    .and_then(|s| self.resolve_catalog_app(s))
                    .map(|c| c.publisher)
            })
            .unwrap_or_default();

        let task_id = self.state.push_task(
            resolved_slug,
            app_name.clone(),
            package_id.clone(),
            source,
            kind,
            previous_version,
        );
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.cancel_flags.insert(task_id, cancel_flag.clone());
        cx.notify();

        let (tx, mut rx) = mpsc::unbounded_channel::<ProgressEvent>();
        let (done_tx, done_rx) =
            tokio::sync::oneshot::channel::<(anyhow::Result<()>, Vec<altair_pm::LeftoverEntry>)>();
        let rt = self.state.runtime.clone();
        let sem = self.state.download_semaphore.clone();
        let paused_flag = self.queue_paused_flag.clone();
        let effective_opts = self.state.settings.effective_package_options(&package_id);
        let scope = effective_opts
            .scope
            .unwrap_or(self.state.settings.install_scope);
        let arch = effective_opts
            .arch
            .unwrap_or(self.state.settings.target_arch);
        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let clean_scan = self.state.settings.clean_uninstall_scan;
        let skip_desktop_shortcut = effective_opts.no_desktop_shortcut;
        let skip_start_menu_shortcuts = effective_opts.no_start_menu_shortcuts;
        let effective_interactive = interactive || effective_opts.interactive;
        let effective_scope_override = scope_override.or_else(|| {
            self.state
                .settings
                .package_options_for(&package_id)
                .and_then(|p| p.scope)
        });
        let effective_custom_args = custom_args.or(effective_opts.custom_args);
        let custom_location = override_location.or(effective_opts.custom_location);
        let hooks_enabled = self.state.settings.enable_install_hooks
            && matches!(
                kind,
                QueueTaskKind::Install | QueueTaskKind::Update | QueueTaskKind::Adopt
            );
        let pre_hook = if hooks_enabled {
            self.state.settings.pre_install_hook.clone()
        } else {
            None
        };
        let post_hook = if hooks_enabled {
            self.state.settings.post_install_hook.clone()
        } else {
            None
        };
        let app_name_bg = app_name.clone();
        let pkg_id_ui = package_id.clone();
        let cancel_bg = cancel_flag.clone();
        let remaining_installed_for_cleanup: Vec<altair_pm::InstalledComponentRef> =
            if kind == QueueTaskKind::Uninstall && clean_scan {
                let target_id_lower = package_id.to_ascii_lowercase();
                let target_name_lower = app_name.to_ascii_lowercase();
                self.state
                    .installed
                    .iter()
                    .filter(|inst| {
                        inst.id.to_ascii_lowercase() != target_id_lower
                            && inst
                                .winget_id
                                .as_deref()
                                .is_none_or(|wid| wid.to_ascii_lowercase() != target_id_lower)
                            && inst.name.to_ascii_lowercase() != target_name_lower
                    })
                    .map(|inst| altair_pm::InstalledComponentRef {
                        name: inst.name.clone(),
                        publisher: inst.publisher.clone(),
                        install_location: inst.install_location.clone(),
                    })
                    .collect()
            } else {
                Vec::new()
            };

        rt.spawn(async move {
            while paused_flag.load(Ordering::Relaxed) && !cancel_bg.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(250)).await;
            }

            let res = if cancel_bg.load(Ordering::Relaxed) {
                drop(tx);
                Err(anyhow::anyhow!("Cancelled by user"))
            } else {
                let _permit = sem.acquire_owned().await;
                if cancel_bg.load(Ordering::Relaxed) {
                    drop(tx);
                    Err(anyhow::anyhow!("Cancelled by user"))
                } else {
                    let (prog_tx, mut prog_rx) = mpsc::channel::<ProgressEvent>(64);
                    let fwd_tx = tx.clone();
                    let fwd = tokio::spawn(async move {
                        while let Some(ev) = prog_rx.recv().await {
                            let _ = fwd_tx.send(ev);
                        }
                    });
                    drop(tx);

                    let req = InstallRequest {
                        package_id: package_id.clone(),
                        source,
                        scope,
                        arch,
                        interactive: effective_interactive,
                        custom_location,
                        custom_args: effective_custom_args,
                        version,
                    };

                    let shortcut_snap = matches!(
                        kind,
                        QueueTaskKind::Install | QueueTaskKind::Update | QueueTaskKind::Adopt
                    )
                    .then_some(())
                    .filter(|_| skip_desktop_shortcut || skip_start_menu_shortcuts)
                    .map(|_| altair_pm::capture_shortcut_snapshot());

                    let op_fut = async {
                        if let Some(script) = pre_hook.as_deref() {
                            altair_pm::run_install_hook(
                                script,
                                &app_name_bg,
                                &package_id,
                                "pre",
                                prefer_pwsh7,
                                &prog_tx,
                            )
                            .await?;
                        }
                        match source {
                            PackageSourceKind::Scoop => {
                                let p = ScoopProvider::new();
                                match kind {
                                    QueueTaskKind::Install | QueueTaskKind::Adopt => {
                                        p.install(&req, prog_tx.clone()).await?;
                                    }
                                    QueueTaskKind::Update => {
                                        p.upgrade(&package_id, prog_tx.clone()).await?
                                    }
                                    QueueTaskKind::Uninstall => {
                                        p.uninstall(&package_id, prog_tx.clone()).await?;
                                    }
                                }
                            }
                            PackageSourceKind::Chocolatey => {
                                let p = ChocoProvider::new();
                                match kind {
                                    QueueTaskKind::Install | QueueTaskKind::Adopt => {
                                        p.install(&req, prog_tx.clone()).await?;
                                    }
                                    QueueTaskKind::Update => {
                                        p.upgrade(&package_id, prog_tx.clone()).await?
                                    }
                                    QueueTaskKind::Uninstall => {
                                        p.uninstall(&package_id, prog_tx.clone()).await?;
                                    }
                                }
                            }
                            _ => {
                                let p = WingetProvider::new();
                                match kind {
                                    QueueTaskKind::Install | QueueTaskKind::Adopt => {
                                        p.install(&req, prog_tx.clone()).await?;
                                    }
                                    QueueTaskKind::Update => {
                                        if clean_upgrade {
                                            p.clean_upgrade(
                                                &package_id,
                                                effective_scope_override.unwrap_or(scope),
                                                prog_tx.clone(),
                                            )
                                            .await?
                                        } else {
                                            p.upgrade_with_options(
                                                &package_id,
                                                effective_scope_override,
                                                force_allusers,
                                                false,
                                                prog_tx.clone(),
                                            )
                                            .await?
                                        }
                                    }
                                    QueueTaskKind::Uninstall => {
                                        p.uninstall(&package_id, prog_tx.clone()).await?;
                                    }
                                }
                            }
                        }
                        if let Some(snap) = &shortcut_snap {
                            tokio::time::sleep(Duration::from_millis(150)).await;
                            let removed = altair_pm::prune_new_shortcuts(
                                snap,
                                skip_desktop_shortcut,
                                skip_start_menu_shortcuts,
                            );
                            for r in removed {
                                let _ = prog_tx
                                    .send(ProgressEvent::LogLine(format!(
                                        "[shortcut-guard] Suppressed shortcut: {}",
                                        r.display()
                                    )))
                                    .await;
                            }
                        }
                        if let Some(script) = post_hook.as_deref() {
                            altair_pm::run_install_hook(
                                script,
                                &app_name_bg,
                                &package_id,
                                "post",
                                prefer_pwsh7,
                                &prog_tx,
                            )
                            .await?;
                        }
                        Ok(())
                    };

                    let op_res = tokio::select! {
                        r = op_fut => r,
                        _ = async {
                            while !cancel_bg.load(Ordering::Relaxed) {
                                tokio::time::sleep(Duration::from_millis(120)).await;
                            }
                        } => Err(anyhow::anyhow!("Cancelled by user")),
                    };

                    // Drop original sender BEFORE awaiting forwarder so `prog_rx` closes cleanly.
                    drop(prog_tx);
                    let _ = fwd.await;
                    op_res
                }
            };

            let leftovers = if res.is_ok() && kind == QueueTaskKind::Uninstall && clean_scan {
                let app_scan = app_name_bg;
                let pub_scan = leftover_publisher;
                tokio::task::spawn_blocking(move || {
                    let running: Vec<String> =
                        altair_pm::running_process_names().into_iter().collect();
                    altair_pm::scan_leftovers_with_context(
                        &app_scan,
                        &pub_scan,
                        &remaining_installed_for_cleanup,
                        &running,
                    )
                })
                .await
                .unwrap_or_default()
            } else {
                Vec::new()
            };

            let _ = done_tx.send((res, leftovers));
        });

        cx.spawn(async move |this, cx| {
            let mut done_rx = Some(done_rx);
            let mut last_elapsed_tick = std::time::Instant::now();
            loop {
                let events: Vec<ProgressEvent> =
                    std::iter::from_fn(|| rx.try_recv().ok()).collect();
                if !events.is_empty() {
                    let _ = this.update(cx, |app, cx| {
                        if let Some(t) = app.state.queue.iter_mut().find(|q| q.id == task_id) {
                            for ev in events {
                                apply_progress_event_to_task(t, ev);
                            }
                            cx.notify();
                        }
                    });
                } else if last_elapsed_tick.elapsed() >= Duration::from_secs(1) {
                    last_elapsed_tick = std::time::Instant::now();
                    let _ = this.update(cx, |app, cx| {
                        if app.state.screen == Screen::Queue
                            && app
                                .state
                                .queue
                                .iter()
                                .any(|q| q.id == task_id && q.status.is_active())
                        {
                            cx.notify();
                        }
                    });
                }

                if let Some(mut drx) = done_rx.take() {
                    match drx.try_recv() {
                        Ok((result, leftovers)) => {
                            let remaining_events: Vec<ProgressEvent> =
                                std::iter::from_fn(|| rx.try_recv().ok()).collect();
                            let mut toast_msg: Option<String> = None;
                            let _ = this.update(cx, |app, cx| {
                                app.cancel_flags.remove(&task_id);
                                let mut was_cancelled = false;
                                if let Some(t) =
                                    app.state.queue.iter_mut().find(|q| q.id == task_id)
                                {
                                    for ev in remaining_events {
                                        apply_progress_event_to_task(t, ev);
                                    }
                                    t.finished_at = Some(Utc::now());
                                    if t.status == QueueTaskStatus::Cancelled {
                                        was_cancelled = true;
                                    } else {
                                        match &result {
                                            Ok(()) => {
                                                t.status = QueueTaskStatus::Completed;
                                                t.progress = 100.0;
                                                t.speed_mbps = None;
                                            }
                                            Err(e) => {
                                                t.status = QueueTaskStatus::Failed;
                                                t.error = Some(e.to_string());
                                                t.speed_mbps = None;
                                            }
                                        }
                                    }
                                }
                                if !was_cancelled {
                                    match &result {
                                        Ok(()) => {
                                            let verb = match kind {
                                                QueueTaskKind::Install | QueueTaskKind::Adopt => {
                                                    "Installed"
                                                }
                                                QueueTaskKind::Update => "Updated",
                                                QueueTaskKind::Uninstall => "Uninstalled",
                                            };
                                            let mut msg = format!("{verb} {app_name}.");
                                            if kind == QueueTaskKind::Uninstall
                                                && !leftovers.is_empty()
                                            {
                                                msg.push_str(&format!(
                                                    " {} leftover folder(s) detected.",
                                                    leftovers.len()
                                                ));
                                                app.state.cleanup_preview =
                                                    Some((app_name.clone(), leftovers));
                                            }
                                            if matches!(
                                                kind,
                                                QueueTaskKind::Install
                                                    | QueueTaskKind::Update
                                                    | QueueTaskKind::Adopt
                                            ) {
                                                let host_key =
                                                    pkg_id_ui.trim().to_ascii_lowercase();
                                                app.state.installer_host_changes.remove(&host_key);
                                                app.state.checked_host_versions.remove(&host_key);
                                                if let Some(new_host) = app
                                                    .state
                                                    .detected_installer_hosts
                                                    .get(&host_key)
                                                    .cloned()
                                                {
                                                    app.state
                                                        .settings
                                                        .installer_hosts
                                                        .insert(host_key, new_host);
                                                    app.state.save_settings();
                                                }
                                            }
                                            app.log_audit(
                                                AuditCategory::Packages,
                                                AuditLevel::Success,
                                                &format!("{verb} Package"),
                                                Some(&pkg_id_ui),
                                                &msg,
                                            );
                                            app.state.mark_package_completed_for_updates(
                                                &pkg_id_ui, kind,
                                            );
                                            app.set_status_banner(msg.clone(), cx);
                                            toast_msg = Some(msg);
                                            app.refresh_installed_inventory(false, cx);
                                        }
                                        Err(e) => {
                                            let short = concise_error(e);
                                            let msg = format!(
                                                "{} failed for {app_name}: {short}",
                                                kind.label()
                                            );
                                            app.log_audit(
                                                AuditCategory::Errors,
                                                AuditLevel::Error,
                                                &format!("{} Failed", kind.label()),
                                                Some(&pkg_id_ui),
                                                &e.to_string(),
                                            );
                                            app.set_status_banner(msg.clone(), cx);
                                            toast_msg = Some(msg);
                                        }
                                    }
                                }
                                cx.notify();
                                app.sync_tray_status();
                            });
                            if let Some(msg) = toast_msg {
                                let target = if kind == QueueTaskKind::Update {
                                    NotificationTarget::Updates
                                } else {
                                    NotificationTarget::Queue
                                };
                                let _ = this.update(cx, |app, cx| {
                                    app.notify_user_for("Altair App Store", &msg, target, cx);
                                });
                            }
                            break;
                        }
                        Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {
                            done_rx = Some(drx);
                        }
                        Err(_) => break,
                    }
                }
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
            }
        })
        .detach();
    }
}

/// Maps a queued package operation into CLI arguments for single-UAC elevated retry execution.
#[allow(clippy::too_many_arguments)]
fn build_elevated_command_spec(
    task: &QueueTask,
    settings_scope: altair_core::InstallScope,
    detected_scope: Option<altair_core::InstallScope>,
    detected_msi: bool,
    arch: altair_core::TargetArch,
    custom_location: Option<String>,
    custom_args: Option<String>,
    skip_desktop_shortcut: bool,
    skip_start_menu_shortcuts: bool,
) -> ElevatedCommandSpec {
    let effective_scope = detected_scope.unwrap_or(settings_scope);
    let choco_exe = altair_pm::resolve_choco_program();
    let winget_exe = altair_pm::resolve_winget_program();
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
    };
    match task.source {
        PackageSourceKind::Chocolatey => {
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
            ElevatedCommandSpec {
                display_cmd: format!("choco {}", args.join(" ")),
                program: choco_exe,
                args,
                machine_fallback_args: None,
                follow_up_args: None,
                note: None,
                skip_desktop_shortcut,
                skip_start_menu_shortcuts,
            }
        }
        _ => {
            let err_lower = task.error.as_deref().unwrap_or("").to_ascii_lowercase();
            let is_tech_mismatch =
                altair_pm::is_clean_upgrade_error(task.error.as_deref(), &task.package_id);
            if task.kind == QueueTaskKind::Update && is_tech_mismatch {
                let uninstall_args = WingetProvider::build_uninstall_args(&task.package_id);
                let install_args = WingetProvider::build_install_args(&req);
                return ElevatedCommandSpec {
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
                };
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
                QueueTaskKind::Update => WingetProvider::build_upgrade_args_with_options(
                    &task.package_id,
                    scope_arg,
                    force_allusers,
                    false,
                ),
                QueueTaskKind::Uninstall => WingetProvider::build_uninstall_args(&task.package_id),
            };
            let machine_fallback_args = if task.kind == QueueTaskKind::Update && !force_allusers {
                Some(WingetProvider::build_upgrade_args_with_options(
                    &task.package_id,
                    Some(altair_core::InstallScope::Machine),
                    true,
                    false,
                ))
            } else {
                None
            };
            ElevatedCommandSpec {
                display_cmd: format!("winget {}", args.join(" ")),
                program: winget_exe,
                args,
                machine_fallback_args,
                follow_up_args: None,
                note: None,
                skip_desktop_shortcut,
                skip_start_menu_shortcuts,
            }
        }
    }
}

/// Applies a streamed provider progress event onto a queued task without mislabeling uninstalls.
fn apply_progress_event_to_task(task: &mut QueueTask, ev: ProgressEvent) {
    if task.status == QueueTaskStatus::Cancelled {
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
            task.logs.push(line);
        }
    }
}
