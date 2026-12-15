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
        let altair_channel =
            altair_pm::current_altair_install_channel(self.state.paths.is_portable);
        let entries: Vec<crate::state::UpdatePlanEntry> = apps
            .into_iter()
            .map(|a| {
                let pkg_id = a.effective_package_id().to_string();
                let pkg_lower = pkg_id.trim().to_ascii_lowercase();
                let is_choco_msi = pkg_lower == "chocolatey.chocolatey";
                let is_self_altair = a.is_altair_app();
                let expects_uac = if is_self_altair {
                    !is_elevated
                        && altair_channel == altair_pm::AltairInstallChannel::InnoSetup
                        && a.likely_requires_admin()
                } else {
                    auto_elevate
                        && !is_elevated
                        && a.likely_requires_admin()
                        && !matches!(a.source, PackageSourceKind::Scoop)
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
        let mut include_altair = false;
        let mut items: Vec<PendingUpgradeItem> = Vec::new();
        for e in entries.into_iter().filter(|e| e.selected) {
            if altair_core::is_altair_target(Some(e.source), &e.package_id) {
                include_altair = true;
                continue;
            }
            items.push(PendingUpgradeItem {
                app_slug: e.app_slug,
                app_name: e.app_name,
                package_id: e.package_id,
                source: e.source,
                previous_version: (e.installed_version != "?").then_some(e.installed_version),
            });
        }
        let count = items.len();
        self.state.selected_update_ids.clear();
        self.state.selected_library_ids.clear();
        if count > 0 {
            self.enqueue_detected_upgrades(items, window, cx);
            self.push_toast(
                None,
                format!("Queued {count} reviewed update(s)."),
                Some(ToastLevel::Info),
                cx,
            );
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
                let key = app.effective_package_id();
                self.state.selected_library_ids.contains(key)
                    && (app.source != PackageSourceKind::Unknown || app.uninstall_command.is_some())
            })
            .map(|a| {
                (
                    a.catalog_slug.clone(),
                    a.name.clone(),
                    a.effective_package_id().to_string(),
                    a.source,
                )
            })
            .collect();
        let queued = self.enqueue_uninstall_targets(targets, false, cx);
        if queued > 0 {
            self.state.selected_library_ids.clear();
            self.push_toast(
                None,
                format!("Queued uninstall for {queued} selected app(s)."),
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
        if !self.state.is_effective_online() {
            self.push_toast(
                Some("Offline"),
                format!("No internet connection — cannot install {}.", app.name),
                Some(ToastLevel::Warning),
                cx,
            );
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
                    if i.source == PackageSourceKind::Unknown
                        && let Some(repo) = self.state.custom_or_catalog_github_repo(i)
                    {
                        (PackageSourceKind::GitHub, repo)
                    } else {
                        (i.source, i.effective_package_id().to_string())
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
        if effective_source == PackageSourceKind::Unknown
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
            self.enqueue_uninstall_targets(
                vec![(
                    prompt.app_slug,
                    prompt.app_name,
                    prompt.package_id,
                    prompt.source,
                )],
                false,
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
        let Some((source, pkg_id)) = self
            .state
            .resolve_install_source_for_app(&app, prefer_scoop)
        else {
            self.push_toast(
                None,
                format!("No supported package source for {}", app.name),
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        };
        let _ = window;

        let saved_opts = self
            .state
            .saved_options_for_app(&app, &pkg_id)
            .unwrap_or_default();
        let custom_loc = {
            let v = self
                .detail_location_input
                .read(cx)
                .value()
                .trim()
                .to_string();
            (!v.is_empty()).then_some(v).or(saved_opts.custom_location)
        };
        let custom_args = {
            let v = self
                .detail_override_input
                .read(cx)
                .value()
                .trim()
                .to_string();
            (!v.is_empty()).then_some(v).or(saved_opts.custom_args)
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
        let mut include_altair = false;
        let mut pending = Vec::new();
        for a in self.state.actionable_updates() {
            if a.is_altair_app() {
                include_altair = true;
                continue;
            }
            pending.push(PendingUpgradeItem {
                app_slug: a.catalog_slug.clone(),
                app_name: a.name.clone(),
                package_id: a.effective_package_id().to_string(),
                source: a.source,
                previous_version: (!a.installed_version.is_empty())
                    .then(|| a.installed_version.clone()),
            });
        }
        let regular_count = pending.len();
        if regular_count > 0 {
            self.enqueue_detected_upgrades_cx(pending, cx);
        }
        if include_altair {
            self.trigger_altair_self_update_from_queue(regular_count == 0, cx);
        }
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
        let mut saw_altair = false;
        let mut regular_items = Vec::with_capacity(items.len());
        for item in items {
            if altair_core::is_altair_target(Some(item.source), &item.package_id) {
                saw_altair = true;
                continue;
            }
            regular_items.push(item);
        }
        for item in &regular_items {
            let inst = self
                .state
                .find_installed_by_source_and_id(item.source, &item.package_id)
                .or_else(|| self.state.find_installed_by_package_id(&item.package_id));
            let detected_scope = inst.and_then(|a| a.install_scope);
            let needs_admin = auto_elevate
                && !is_elevated
                && (inst.is_some_and(|a| a.likely_requires_admin())
                    || matches!(item.source, PackageSourceKind::Chocolatey))
                && !matches!(item.source, PackageSourceKind::Scoop);
            if needs_admin {
                elevated_batch.push(QueueTask {
                    id: 0,
                    app_slug: item.app_slug.clone(),
                    app_name: item.app_name.clone(),
                    package_id: item.package_id.clone(),
                    source: item.source,
                    kind: QueueTaskKind::Update,
                    status: QueueTaskStatus::Queued,
                    progress: 0.0,
                    speed_mbps: None,
                    logs: Vec::new(),
                    error: None,
                    previous_version: item.previous_version.clone(),
                    created_at: Utc::now(),
                    finished_at: None,
                });
            } else {
                self.enqueue_package_op_with_options(
                    item.app_slug.clone(),
                    item.app_name.clone(),
                    item.package_id.clone(),
                    item.source,
                    QueueTaskKind::Update,
                    false,
                    PackageOpOptions {
                        previous_version: item.previous_version.clone(),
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
        if saw_altair {
            self.trigger_altair_self_update_from_queue(regular_items.is_empty(), cx);
        }
        self.sync_tray_status();
    }

    fn enqueue_uninstall_targets(
        &mut self,
        targets: Vec<(Option<String>, String, String, PackageSourceKind)>,
        prompt_if_running: bool,
        cx: &mut Context<Self>,
    ) -> usize {
        let is_elevated = altair_pm::is_running_elevated();
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        let single_target = targets.len() == 1;
        let mut elevated_batch: Vec<QueueTask> = Vec::new();
        let mut queued = 0usize;

        for (app_slug, name, package_id, source) in targets {
            if altair_core::is_altair_target(Some(source), &package_id) {
                self.push_toast(
                    Some("Self-Uninstall Blocked"),
                    "Altair cannot uninstall itself while running. Close Altair and use Windows Settings → Installed Apps or `scoop uninstall altair`.",
                    Some(ToastLevel::Warning),
                    cx,
                );
                continue;
            }
            let inst = self
                .state
                .find_installed_by_source_and_id(source, &package_id)
                .or_else(|| self.state.find_installed_by_package_id(&package_id))
                .cloned();
            let resolved_slug =
                app_slug.or_else(|| inst.as_ref().and_then(|i| i.catalog_slug.clone()));

            if prompt_if_running
                && single_target
                && let Some(inst_ref) = inst.as_ref()
                && self.state.is_installed_app_running(inst_ref)
            {
                let procs = self.matching_running_process_names(inst_ref);
                self.state.running_conflict_prompt = Some(crate::state::RunningAppPrompt {
                    app_slug: resolved_slug,
                    app_name: name,
                    package_id,
                    source,
                    kind: QueueTaskKind::Uninstall,
                    process_names: procs,
                });
                cx.notify();
                return queued;
            }

            let needs_admin = auto_elevate
                && !is_elevated
                && (inst.as_ref().is_some_and(|a| a.likely_requires_admin())
                    || matches!(source, PackageSourceKind::Chocolatey))
                && !matches!(source, PackageSourceKind::Scoop);
            queued += 1;
            if needs_admin {
                elevated_batch.push(QueueTask {
                    id: 0,
                    app_slug: resolved_slug,
                    app_name: name,
                    package_id,
                    source,
                    kind: QueueTaskKind::Uninstall,
                    status: QueueTaskStatus::Queued,
                    progress: 0.0,
                    speed_mbps: None,
                    logs: Vec::new(),
                    error: None,
                    previous_version: None,
                    created_at: Utc::now(),
                    finished_at: None,
                });
            } else {
                self.enqueue_package_op_with_options(
                    resolved_slug,
                    name,
                    package_id,
                    source,
                    QueueTaskKind::Uninstall,
                    false,
                    PackageOpOptions::default(),
                    cx,
                );
            }
        }
        if !elevated_batch.is_empty() {
            self.enqueue_tasks_elevated_cx(elevated_batch, cx);
        }
        self.sync_tray_status();
        queued
    }

    pub fn enqueue_uninstall(
        &mut self,
        name: &str,
        package_id: &str,
        source: PackageSourceKind,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_uninstall_targets(
            vec![(None, name.to_string(), package_id.to_string(), source)],
            true,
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
            if matches!(
                task.source,
                PackageSourceKind::GitHub | PackageSourceKind::Unknown
            ) {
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
                        elevate: true,
                        ..Default::default()
                    },
                    cx,
                );
            } else {
                self.enqueue_tasks_elevated(vec![task], window, cx);
            }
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
        if matches!(
            task.source,
            PackageSourceKind::GitHub | PackageSourceKind::Unknown
        ) {
            self.enqueue_package_op_inner(
                task.app_slug,
                task.app_name,
                task.package_id,
                task.source,
                task.kind,
                false,
                PackageOpOptions {
                    previous_version: task.previous_version,
                    elevate: true,
                    ..Default::default()
                },
                cx,
            );
            return;
        }
        self.enqueue_tasks_elevated(vec![task], window, cx);
    }

    /// Retries a failed catalog install/update task using an alternate enabled source.
    pub fn retry_task_with_fallback_source(
        &mut self,
        task_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.state.queue.iter().find(|q| q.id == task_id).cloned() else {
            return;
        };
        let Some(app) = task
            .app_slug
            .as_deref()
            .and_then(|s| self.resolve_catalog_app(s))
        else {
            return;
        };
        let Some((alt_source, alt_id)) = self
            .state
            .fallback_install_source_for_app(&app, task.source)
        else {
            return;
        };
        self.remove_queue_task(task_id, cx);
        if matches!(task.kind, QueueTaskKind::Install | QueueTaskKind::Adopt) {
            self.enqueue_detected_installs(
                vec![PendingInstallItem {
                    app_slug: Some(app.slug),
                    app_name: app.name,
                    package_id: alt_id,
                    source: alt_source,
                    no_admin_required: app.no_admin_required,
                    custom_args: None,
                    version: None,
                }],
                window,
                cx,
            );
        } else {
            self.enqueue_package_op_inner(
                Some(app.slug),
                app.name,
                alt_id,
                alt_source,
                task.kind,
                false,
                PackageOpOptions {
                    previous_version: task.previous_version,
                    ..Default::default()
                },
                cx,
            );
        }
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
            let inst = self
                .state
                .find_installed_by_source_and_id(task.source, &task.package_id)
                .or_else(|| self.state.find_installed_by_package_id(&task.package_id));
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
            elevate,
        } = opts;
        if self.state.queue.iter().any(|q| {
            q.status.is_active()
                && q.kind == kind
                && q.source == source
                && q.package_id.eq_ignore_ascii_case(&package_id)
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
                        a.sources.github_repo.as_deref(),
                    ]
                    .into_iter()
                    .flatten()
                    .any(|id| {
                        id.eq_ignore_ascii_case(&package_id)
                            || id
                                .rsplit('/')
                                .next()
                                .is_some_and(|bare| bare.eq_ignore_ascii_case(&package_id))
                    })
                })
                .map(|a| a.slug.clone())
        });

        let catalog_app = resolved_slug
            .as_deref()
            .and_then(|s| self.resolve_catalog_app(s));
        let inst_rec = self
            .state
            .find_installed_by_source_and_id(source, &package_id)
            .or_else(|| {
                catalog_app
                    .as_ref()
                    .and_then(|c| self.state.find_installed_for_app(c))
            })
            .or_else(|| self.state.find_installed_by_package_id(&package_id))
            .cloned();

        let leftover_publisher = inst_rec
            .as_ref()
            .map(|i| i.publisher.clone())
            .or_else(|| catalog_app.as_ref().map(|c| c.publisher.clone()))
            .unwrap_or_default();
        let inst_uninstall_cmd = inst_rec.as_ref().and_then(|i| i.uninstall_command.clone());
        let inst_install_loc = inst_rec.as_ref().and_then(|i| i.install_location.clone());
        let inst_winget_id = inst_rec
            .as_ref()
            .and_then(|i| i.winget_id.clone())
            .or_else(|| catalog_app.as_ref().and_then(|c| c.sources.winget.clone()));
        let source_fallback = catalog_app
            .as_ref()
            .and_then(|c| self.state.fallback_install_source_for_app(c, source));
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        let effective_opts = self
            .state
            .effective_options_for_app(catalog_app.as_ref(), &package_id);

        let task_id = self.state.push_task(
            resolved_slug.clone(),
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
        let skip_hash_check = effective_opts.skip_hash_check;
        let prefer_portable = effective_opts.prefer_portable;
        let effective_interactive = interactive || effective_opts.interactive;
        let effective_scope_override = scope_override.or(effective_opts.scope);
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
        let github_enabled = self.state.settings.enable_github_releases;
        let github_http = self.state.http.clone();
        let github_stage_dir = self.state.paths.cache_dir.join("github-releases");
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
                        !(inst.source == source
                            && (inst
                                .effective_package_id()
                                .eq_ignore_ascii_case(&target_id_lower)
                                || inst.id.eq_ignore_ascii_case(&target_id_lower)))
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
                        skip_hash_check,
                        prefer_portable,
                    };

                    let shortcut_snap = matches!(
                        kind,
                        QueueTaskKind::Install | QueueTaskKind::Update | QueueTaskKind::Adopt
                    )
                    .then_some(())
                    .filter(|_| skip_desktop_shortcut || skip_start_menu_shortcuts)
                    .map(|_| altair_pm::capture_shortcut_snapshot());

                    let slug_for_op = resolved_slug.clone();
                    let publisher_for_op = leftover_publisher.clone();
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
                        if source == PackageSourceKind::GitHub {
                            run_github_package_op(GitHubOpContext {
                                kind,
                                package_id: &package_id,
                                app_slug: slug_for_op.as_deref(),
                                app_name: &app_name_bg,
                                publisher: &publisher_for_op,
                                req: &req,
                                github_enabled,
                                http: &github_http,
                                stage_dir: &github_stage_dir,
                                skip_desktop_shortcut,
                                skip_start_menu_shortcuts,
                                elevate,
                                auto_elevate,
                                prefer_pwsh7,
                                inst_uninstall_cmd: inst_uninstall_cmd.as_deref(),
                                inst_install_loc: inst_install_loc.as_deref(),
                                inst_winget_id: inst_winget_id.as_deref(),
                                fallback_source: source_fallback.as_ref(),
                                clean_upgrade,
                                effective_scope_override,
                                force_allusers,
                                prog_tx: &prog_tx,
                            })
                            .await?;
                        } else {
                            run_standard_provider_op(&StandardOpContext {
                                source,
                                kind,
                                package_id: &package_id,
                                app_slug: slug_for_op.as_deref(),
                                app_name: &app_name_bg,
                                publisher: &publisher_for_op,
                                req: &req,
                                github_enabled,
                                http: &github_http,
                                stage_dir: &github_stage_dir,
                                skip_desktop_shortcut,
                                skip_start_menu_shortcuts,
                                clean_upgrade,
                                effective_scope_override,
                                force_allusers,
                                elevate,
                                auto_elevate,
                                prefer_pwsh7,
                                inst_uninstall_cmd: inst_uninstall_cmd.as_deref(),
                                inst_install_loc: inst_install_loc.as_deref(),
                                inst_winget_id: inst_winget_id.as_deref(),
                                fallback_source: source_fallback.as_ref(),
                                prog_tx: &prog_tx,
                            })
                            .await?;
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
                        Err(_) => {
                            let _ = this.update(cx, |app, cx| {
                                app.cancel_flags.remove(&task_id);
                                if let Some(t) =
                                    app.state.queue.iter_mut().find(|q| q.id == task_id)
                                    && t.status.is_active()
                                {
                                    t.finished_at = Some(Utc::now());
                                    t.status = QueueTaskStatus::Failed;
                                    t.error = Some(
                                        "Background operation terminated unexpectedly.".to_string(),
                                    );
                                    t.speed_mbps = None;
                                    cx.notify();
                                }
                            });
                            break;
                        }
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
        skip_hash_check: false,
        prefer_portable: false,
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
            } else if matches!(task.kind, QueueTaskKind::Install | QueueTaskKind::Adopt) {
                Some(WingetProvider::build_install_args_unscoped(&req))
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

struct GitHubOpContext<'a> {
    kind: QueueTaskKind,
    package_id: &'a str,
    app_slug: Option<&'a str>,
    app_name: &'a str,
    publisher: &'a str,
    req: &'a InstallRequest,
    github_enabled: bool,
    http: &'a reqwest::Client,
    stage_dir: &'a std::path::Path,
    skip_desktop_shortcut: bool,
    skip_start_menu_shortcuts: bool,
    elevate: bool,
    auto_elevate: bool,
    prefer_pwsh7: bool,
    inst_uninstall_cmd: Option<&'a str>,
    inst_install_loc: Option<&'a str>,
    inst_winget_id: Option<&'a str>,
    fallback_source: Option<&'a (PackageSourceKind, String)>,
    clean_upgrade: bool,
    effective_scope_override: Option<altair_core::InstallScope>,
    force_allusers: bool,
    prog_tx: &'a mpsc::Sender<ProgressEvent>,
}

struct StandardOpContext<'a> {
    source: PackageSourceKind,
    kind: QueueTaskKind,
    package_id: &'a str,
    app_slug: Option<&'a str>,
    app_name: &'a str,
    publisher: &'a str,
    req: &'a InstallRequest,
    github_enabled: bool,
    http: &'a reqwest::Client,
    stage_dir: &'a std::path::Path,
    skip_desktop_shortcut: bool,
    skip_start_menu_shortcuts: bool,
    clean_upgrade: bool,
    effective_scope_override: Option<altair_core::InstallScope>,
    force_allusers: bool,
    elevate: bool,
    auto_elevate: bool,
    prefer_pwsh7: bool,
    inst_uninstall_cmd: Option<&'a str>,
    inst_install_loc: Option<&'a str>,
    inst_winget_id: Option<&'a str>,
    fallback_source: Option<&'a (PackageSourceKind, String)>,
    prog_tx: &'a mpsc::Sender<ProgressEvent>,
}

async fn run_winget_elevated_install(
    package_id: &str,
    req: &InstallRequest,
    prefer_pwsh7: bool,
    skip_desktop_shortcut: bool,
    skip_start_menu_shortcuts: bool,
    prog_tx: &mpsc::Sender<ProgressEvent>,
) -> anyhow::Result<()> {
    let mut machine_req = req.clone();
    machine_req.scope = altair_core::InstallScope::Machine;
    let args = WingetProvider::build_install_args(&machine_req);
    let unscoped_args = WingetProvider::build_install_args_unscoped(req);
    let spec = ElevatedCommandSpec {
        display_cmd: format!("winget {}", args.join(" ")),
        program: altair_pm::resolve_winget_program(),
        args,
        machine_fallback_args: Some(unscoped_args),
        follow_up_args: None,
        note: Some(format!(
            "[winget] Installing {package_id} with Machine / default scope..."
        )),
        skip_desktop_shortcut,
        skip_start_menu_shortcuts,
    };
    let (tx, mut rx) = mpsc::unbounded_channel::<ElevatedBatchEvent>();
    let runner = tokio::spawn(altair_pm::run_elevated_batch(vec![spec], prefer_pwsh7, tx));
    let mut final_res: Option<anyhow::Result<()>> = None;
    while let Some(ev) = rx.recv().await {
        match ev {
            ElevatedBatchEvent::Started(_) => {
                let _ = prog_tx
                    .send(ProgressEvent::Status(
                        "Installing with Machine scope (Admin)...".into(),
                    ))
                    .await;
            }
            ElevatedBatchEvent::Output(_, pev) => {
                let _ = prog_tx.send(pev).await;
            }
            ElevatedBatchEvent::Finished { result, .. } => {
                final_res = Some(result);
            }
        }
    }
    let _ = runner.await;
    final_res.unwrap_or_else(|| {
        Err(anyhow::anyhow!(
            "Elevated WinGet install exited unexpectedly."
        ))
    })
}

async fn run_winget_install_with_scope_recovery(
    p: &WingetProvider,
    ctx: &StandardOpContext<'_>,
) -> anyhow::Result<()> {
    let first_res = p.install(ctx.req, ctx.prog_tx.clone()).await;
    let Err(first_err) = first_res else {
        return Ok(());
    };
    let err_str = first_err.to_string();
    let can_retry_scope = ctx.req.scope == altair_core::InstallScope::User
        && ctx.effective_scope_override.is_none()
        && altair_pm::is_winget_scope_mismatch_error(&err_str);
    if !can_retry_scope {
        return Err(first_err);
    }

    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[winget] No user-scoped installer published for {}; retrying with Machine / default scope...",
            ctx.package_id
        )))
        .await;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Status("Retrying in Machine scope...".into()))
        .await;

    if altair_pm::is_running_elevated() {
        let mut machine_req = ctx.req.clone();
        machine_req.scope = altair_core::InstallScope::Machine;
        match p.install(&machine_req, ctx.prog_tx.clone()).await {
            Ok(()) => return Ok(()),
            Err(m_err) if altair_pm::is_winget_scope_mismatch_error(&m_err.to_string()) => {
                return p.install_unscoped(ctx.req, ctx.prog_tx.clone()).await;
            }
            Err(m_err) => return Err(m_err),
        }
    }

    if ctx.auto_elevate {
        return run_winget_elevated_install(
            ctx.package_id,
            ctx.req,
            ctx.prefer_pwsh7,
            ctx.skip_desktop_shortcut,
            ctx.skip_start_menu_shortcuts,
            ctx.prog_tx,
        )
        .await;
    }

    p.install_unscoped(ctx.req, ctx.prog_tx.clone()).await
}

fn run_standard_provider_op<'a>(
    ctx: &'a StandardOpContext<'a>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send + 'a>> {
    Box::pin(async move {
        match ctx.source {
            PackageSourceKind::Scoop => {
                let p = ScoopProvider::new();
                match ctx.kind {
                    QueueTaskKind::Install | QueueTaskKind::Adopt => {
                        p.install(ctx.req, ctx.prog_tx.clone()).await?;
                    }
                    QueueTaskKind::Update => p.upgrade(ctx.package_id, ctx.prog_tx.clone()).await?,
                    QueueTaskKind::Uninstall => {
                        p.uninstall(ctx.package_id, ctx.prog_tx.clone()).await?;
                    }
                }
            }
            PackageSourceKind::Chocolatey => {
                let p = ChocoProvider::new();
                match ctx.kind {
                    QueueTaskKind::Install | QueueTaskKind::Adopt => {
                        p.install(ctx.req, ctx.prog_tx.clone()).await?;
                    }
                    QueueTaskKind::Update => p.upgrade(ctx.package_id, ctx.prog_tx.clone()).await?,
                    QueueTaskKind::Uninstall => {
                        p.uninstall(ctx.package_id, ctx.prog_tx.clone()).await?;
                    }
                }
            }
            PackageSourceKind::Unknown => {
                if ctx.kind == QueueTaskKind::Uninstall {
                    if let Some(cmd) = ctx.inst_uninstall_cmd {
                        altair_pm::execute_arp_uninstall(
                            cmd,
                            ctx.req.interactive,
                            ctx.elevate,
                            ctx.prog_tx,
                        )
                        .await?;
                    } else if let Some(wid) = ctx.inst_winget_id {
                        WingetProvider::new()
                            .uninstall(wid, ctx.prog_tx.clone())
                            .await?;
                    } else {
                        anyhow::bail!(
                            "No uninstall command or package ID recorded for {}.",
                            ctx.app_name
                        );
                    }
                } else {
                    anyhow::bail!("Unknown package source for {}.", ctx.app_name);
                }
            }
            _ => {
                let p = WingetProvider::new();
                match ctx.kind {
                    QueueTaskKind::Install | QueueTaskKind::Adopt => {
                        if let Err(err) = run_winget_install_with_scope_recovery(&p, ctx).await {
                            let err_str = err.to_string();
                            let err_low = err_str.to_ascii_lowercase();
                            let user_cancelled_uac =
                                err_low.contains("cancel") || err_low.contains("1223");
                            let recoverable = !user_cancelled_uac
                                && (altair_pm::is_winget_package_missing_error(&err_str)
                                    || altair_pm::is_winget_scope_mismatch_error(&err_str));
                            if recoverable && let Some((alt_src, alt_id)) = ctx.fallback_source {
                                let _ = ctx
                                    .prog_tx
                                    .send(ProgressEvent::LogLine(format!(
                                        "[winget] {err_str} — falling back to {alt_src:?} ({alt_id})..."
                                    )))
                                    .await;
                                let _ = ctx
                                    .prog_tx
                                    .send(ProgressEvent::Status(format!(
                                        "Falling back to {alt_src:?}..."
                                    )))
                                    .await;
                                let mut alt_req = ctx.req.clone();
                                alt_req.package_id = alt_id.clone();
                                alt_req.source = *alt_src;
                                alt_req.version = None;
                                if *alt_src == PackageSourceKind::GitHub {
                                    return Box::pin(run_github_package_op(GitHubOpContext {
                                        kind: ctx.kind,
                                        package_id: alt_id,
                                        app_slug: ctx.app_slug,
                                        app_name: ctx.app_name,
                                        publisher: ctx.publisher,
                                        req: &alt_req,
                                        github_enabled: ctx.github_enabled,
                                        http: ctx.http,
                                        stage_dir: ctx.stage_dir,
                                        skip_desktop_shortcut: ctx.skip_desktop_shortcut,
                                        skip_start_menu_shortcuts: ctx.skip_start_menu_shortcuts,
                                        elevate: ctx.elevate,
                                        auto_elevate: ctx.auto_elevate,
                                        prefer_pwsh7: ctx.prefer_pwsh7,
                                        inst_uninstall_cmd: ctx.inst_uninstall_cmd,
                                        inst_install_loc: ctx.inst_install_loc,
                                        inst_winget_id: ctx.inst_winget_id,
                                        fallback_source: None,
                                        clean_upgrade: ctx.clean_upgrade,
                                        effective_scope_override: ctx.effective_scope_override,
                                        force_allusers: ctx.force_allusers,
                                        prog_tx: ctx.prog_tx,
                                    }))
                                    .await;
                                }
                                return run_standard_provider_op(&StandardOpContext {
                                    source: *alt_src,
                                    kind: ctx.kind,
                                    package_id: alt_id,
                                    app_slug: ctx.app_slug,
                                    app_name: ctx.app_name,
                                    publisher: ctx.publisher,
                                    req: &alt_req,
                                    github_enabled: ctx.github_enabled,
                                    http: ctx.http,
                                    stage_dir: ctx.stage_dir,
                                    skip_desktop_shortcut: ctx.skip_desktop_shortcut,
                                    skip_start_menu_shortcuts: ctx.skip_start_menu_shortcuts,
                                    clean_upgrade: ctx.clean_upgrade,
                                    effective_scope_override: ctx.effective_scope_override,
                                    force_allusers: ctx.force_allusers,
                                    elevate: ctx.elevate,
                                    auto_elevate: ctx.auto_elevate,
                                    prefer_pwsh7: ctx.prefer_pwsh7,
                                    inst_uninstall_cmd: ctx.inst_uninstall_cmd,
                                    inst_install_loc: ctx.inst_install_loc,
                                    inst_winget_id: ctx.inst_winget_id,
                                    fallback_source: None,
                                    prog_tx: ctx.prog_tx,
                                })
                                .await;
                            }
                            return Err(err);
                        }
                    }
                    QueueTaskKind::Update => {
                        if ctx.clean_upgrade {
                            p.clean_upgrade(
                                ctx.package_id,
                                ctx.effective_scope_override.unwrap_or(ctx.req.scope),
                                ctx.prog_tx.clone(),
                            )
                            .await?
                        } else {
                            p.upgrade_with_options(
                                ctx.package_id,
                                ctx.effective_scope_override,
                                ctx.force_allusers,
                                false,
                                ctx.prog_tx.clone(),
                            )
                            .await?
                        }
                    }
                    QueueTaskKind::Uninstall => {
                        if let Err(err) = p.uninstall(ctx.package_id, ctx.prog_tx.clone()).await {
                            if let Some(cmd) = ctx.inst_uninstall_cmd {
                                let _ = ctx
                                    .prog_tx
                                    .send(ProgressEvent::LogLine(format!(
                                        "[winget] WinGet uninstall failed ({err}); falling back to Windows uninstall command..."
                                    )))
                                    .await;
                                altair_pm::execute_arp_uninstall(
                                    cmd,
                                    ctx.req.interactive,
                                    ctx.elevate,
                                    ctx.prog_tx,
                                )
                                .await?;
                            } else {
                                return Err(err);
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    })
}

async fn try_github_fallback_source(
    ctx: &GitHubOpContext<'_>,
    reason: &str,
) -> Option<anyhow::Result<()>> {
    let (alt_src, alt_id) = ctx.fallback_source?;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[github] {reason} — automatically falling back to {alt_src:?} ({alt_id})..."
        )))
        .await;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Status(format!(
            "Falling back to {alt_src:?}..."
        )))
        .await;
    let mut alt_req = ctx.req.clone();
    alt_req.package_id = alt_id.clone();
    alt_req.source = *alt_src;
    alt_req.version = None;
    Some(
        run_standard_provider_op(&StandardOpContext {
            source: *alt_src,
            kind: ctx.kind,
            package_id: alt_id,
            app_slug: ctx.app_slug,
            app_name: ctx.app_name,
            publisher: ctx.publisher,
            req: &alt_req,
            github_enabled: ctx.github_enabled,
            http: ctx.http,
            stage_dir: ctx.stage_dir,
            skip_desktop_shortcut: ctx.skip_desktop_shortcut,
            skip_start_menu_shortcuts: ctx.skip_start_menu_shortcuts,
            clean_upgrade: ctx.clean_upgrade,
            effective_scope_override: ctx.effective_scope_override,
            force_allusers: ctx.force_allusers,
            elevate: ctx.elevate,
            auto_elevate: ctx.auto_elevate,
            prefer_pwsh7: ctx.prefer_pwsh7,
            inst_uninstall_cmd: ctx.inst_uninstall_cmd,
            inst_install_loc: ctx.inst_install_loc,
            inst_winget_id: ctx.inst_winget_id,
            fallback_source: None,
            prog_tx: ctx.prog_tx,
        })
        .await,
    )
}

async fn run_github_package_op(ctx: GitHubOpContext<'_>) -> anyhow::Result<()> {
    if ctx.kind == QueueTaskKind::Uninstall {
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::Status(
                "Uninstalling GitHub package...".into(),
            ))
            .await;
        if altair_pm::uninstall_github_portable_app(ctx.package_id, ctx.inst_install_loc)? {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] Removed portable installation and Start Menu shortcut for {}.",
                    ctx.app_name
                )))
                .await;
            return Ok(());
        }
        if let Some(cmd) = ctx.inst_uninstall_cmd {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] Running registered Windows uninstaller for {}...",
                    ctx.app_name
                )))
                .await;
            return altair_pm::execute_arp_uninstall(
                cmd,
                ctx.req.interactive,
                ctx.elevate,
                ctx.prog_tx,
            )
            .await;
        }
        if let Some(wid) = ctx
            .inst_winget_id
            .filter(|w| !w.eq_ignore_ascii_case(ctx.package_id))
        {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] No local ARP uninstall string found; delegating uninstall to WinGet ({wid})..."
                )))
                .await;
            return WingetProvider::new()
                .uninstall(wid, ctx.prog_tx.clone())
                .await;
        }
        anyhow::bail!(
            "Could not find a portable receipt, Windows ARP uninstall command, or WinGet ID for {}. Remove it manually via Windows Installed Apps if it was installed outside Altair.",
            ctx.app_name
        );
    }

    if !ctx.github_enabled {
        anyhow::bail!("GitHub Releases source is disabled in Settings → Packages & Hooks.");
    }

    let requested_tag = ctx
        .req
        .version
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(match requested_tag {
            Some(tag) => format!(
                "[github] Querying release tag {tag} for {} via HTTPS API...",
                ctx.package_id
            ),
            None => format!(
                "[github] Querying latest release for {} via HTTPS API (with pre-release fallback)...",
                ctx.package_id
            ),
        }))
        .await;

    let release = match requested_tag {
        Some(tag) => altair_pm::fetch_release_by_tag(ctx.http, ctx.package_id, tag).await,
        None => altair_pm::fetch_latest_release(ctx.http, ctx.package_id).await,
    };
    let release = match release {
        Ok(rel) => rel,
        Err(err) => {
            if requested_tag.is_none()
                && let Some(fallback_res) = try_github_fallback_source(
                    &ctx,
                    &format!("GitHub release lookup failed ({err})"),
                )
                .await
            {
                return fallback_res;
            }
            return Err(err);
        }
    };

    let candidates =
        altair_pm::list_compatible_windows_assets(&release, ctx.req.arch, ctx.req.prefer_portable);
    if candidates.is_empty() {
        let msg = format!(
            "GitHub release {} for {} has no compatible Windows (.msi / .msix / .exe / .zip) asset.",
            release.tag_name, ctx.package_id
        );
        if let Some(fallback_res) = try_github_fallback_source(&ctx, &msg).await {
            return fallback_res;
        }
        anyhow::bail!(msg);
    }

    let dest_dir = ctx
        .stage_dir
        .join(ctx.package_id.replace(['/', '\\', ':'], "_"));
    let mut downloaded_asset = None;
    let mut last_download_err = None;
    for (idx, asset) in candidates.iter().enumerate() {
        let kind = altair_pm::classify_github_asset(&asset.name);
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[github] Selected asset{}: {} [{}] ({:.1} MB)",
                if idx > 0 { " (fallback)" } else { "" },
                asset.name,
                kind.display_label(),
                asset.size as f64 / (1024.0 * 1024.0)
            )))
            .await;
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::Status(format!(
                "Downloading {}...",
                asset.name
            )))
            .await;

        let expected_sha = if ctx.req.skip_hash_check {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(
                    "[github] SHA-256 checksum verification skipped by package option.".to_string(),
                ))
                .await;
            None
        } else {
            let sha = altair_pm::resolve_release_asset_sha256(ctx.http, &release, asset).await;
            if let Some((ref hex_digest, ref sum_src)) = sha {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(format!(
                        "[github] Found SHA-256 ({sum_src}): {}…",
                        &hex_digest[..12.min(hex_digest.len())]
                    )))
                    .await;
            } else {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(
                        "[github] Info: no companion SHA-256 checksum asset published in this release."
                            .to_string(),
                    ))
                    .await;
            }
            sha
        };

        match altair_pm::download_github_release_asset_with_progress(
            ctx.http,
            asset,
            &dest_dir,
            expected_sha.as_ref().map(|(h, _)| h.as_str()),
            Some(ctx.prog_tx),
        )
        .await
        {
            Ok(path) => {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(format!(
                        "[github] Verified download saved to {}",
                        path.display()
                    )))
                    .await;
                downloaded_asset = Some(((*asset).clone(), kind, path));
                break;
            }
            Err(err) => {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(format!(
                        "[github] Download/verification failed for {}: {err}",
                        asset.name
                    )))
                    .await;
                last_download_err = Some(err);
            }
        }
    }

    let Some((_, asset_kind, downloaded_path)) = downloaded_asset else {
        let reason = last_download_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "All compatible release asset downloads failed.".to_string());
        if let Some(fallback_res) = try_github_fallback_source(&ctx, &reason).await {
            return fallback_res;
        }
        anyhow::bail!(reason);
    };

    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Status("Installing GitHub release...".into()))
        .await;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Progress {
            percent: 82.0,
            speed_mbps: None,
        })
        .await;

    let install_res =
        run_github_downloaded_installer(&ctx, &release.tag_name, asset_kind, &downloaded_path)
            .await;
    if let Err(err) = install_res {
        if let Some(fallback_res) =
            try_github_fallback_source(&ctx, &format!("GitHub installer failed ({err})")).await
        {
            return fallback_res;
        }
        return Err(err);
    }
    Ok(())
}

async fn install_github_portable_dir(
    ctx: &GitHubOpContext<'_>,
    release_tag: &str,
    install_dir: &std::path::Path,
) -> anyhow::Result<()> {
    let exe_path =
        altair_pm::find_primary_portable_exe(install_dir, ctx.app_name).ok_or_else(|| {
            anyhow::anyhow!(
                "Portable package extracted to {}, but no runnable .exe was found inside.",
                install_dir.display()
            )
        })?;
    let shortcut_path = if !ctx.skip_start_menu_shortcuts {
        let name_owned = ctx.app_name.to_string();
        let exe_owned = exe_path.clone();
        tokio::task::spawn_blocking(move || {
            altair_pm::create_start_menu_shortcut(&name_owned, &exe_owned)
        })
        .await
        .unwrap_or(None)
    } else {
        None
    };
    let receipt = altair_pm::PortableAppReceipt {
        slug: ctx
            .app_slug
            .map(str::to_string)
            .unwrap_or_else(|| altair_pm::sanitize_portable_folder_name(ctx.package_id)),
        name: ctx.app_name.to_string(),
        publisher: if ctx.publisher.is_empty() {
            ctx.package_id
                .split('/')
                .next()
                .unwrap_or("GitHub")
                .to_string()
        } else {
            ctx.publisher.to_string()
        },
        version: release_tag.trim_start_matches(['v', 'V']).to_string(),
        github_repo: ctx.package_id.to_string(),
        exe_path: exe_path.to_string_lossy().to_string(),
        shortcut_path: shortcut_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        install_dir: install_dir.to_string_lossy().to_string(),
        installed_at: Utc::now().to_rfc3339(),
    };
    let _ = altair_pm::write_portable_receipt(&receipt)?;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[github] Registered portable app ({}) → {}{}",
            receipt.version,
            exe_path.display(),
            shortcut_path
                .as_ref()
                .map(|p| format!(" (Start Menu shortcut: {})", p.display()))
                .unwrap_or_default()
        )))
        .await;
    Ok(())
}

async fn run_exe_with_optional_elevation(
    program: &std::path::Path,
    args: &[String],
    interactive: bool,
    force_elevate: bool,
    prog_tx: &mpsc::Sender<ProgressEvent>,
) -> anyhow::Result<i32> {
    if force_elevate {
        return altair_pm::run_elevated_executable(program, args, interactive).await;
    }

    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }
    let status = cmd.status().await?;
    let code = status.code().unwrap_or(-1);
    // Win32 740 = ERROR_ELEVATION_REQUIRED, 5 = access denied, 1625 = MSI policy block.
    if matches!(code, 740 | 5 | 1625) && !altair_pm::is_running_elevated() {
        let _ = prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[github] Installer requested Administrator privileges (exit {code}); prompting UAC elevation..."
            )))
            .await;
        return altair_pm::run_elevated_executable(program, args, interactive).await;
    }
    Ok(code)
}

async fn run_github_downloaded_installer(
    ctx: &GitHubOpContext<'_>,
    release_tag: &str,
    asset_kind: altair_pm::GitHubAssetKind,
    path: &std::path::Path,
) -> anyhow::Result<()> {
    let custom_location = ctx
        .req
        .custom_location
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let custom_args = ctx
        .req
        .custom_args
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let canonical_portable_dir = || {
        if let Some(loc) = custom_location {
            std::path::PathBuf::from(loc)
        } else {
            let folder =
                altair_pm::sanitize_portable_folder_name(ctx.app_slug.unwrap_or(ctx.app_name));
            altair_pm::default_portable_root().join(folder)
        }
    };

    match asset_kind {
        altair_pm::GitHubAssetKind::PortableZip => {
            let extract_dir = canonical_portable_dir();
            let path_owned = path.to_path_buf();
            let extract_owned = extract_dir.clone();
            let count = tokio::task::spawn_blocking(move || {
                altair_pm::extract_github_portable_zip(&path_owned, &extract_owned)
            })
            .await??;
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] Extracted {count} portable file(s) to {}",
                    extract_dir.display()
                )))
                .await;
            return install_github_portable_dir(ctx, release_tag, &extract_dir).await;
        }
        altair_pm::GitHubAssetKind::Msix => {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(
                    "[github] Installing MSIX/AppX package via PowerShell Add-AppxPackage..."
                        .to_string(),
                ))
                .await;
            let mut cmd = tokio::process::Command::new("powershell.exe");
            cmd.env("ALTAIR_APPX_PATH", path);
            cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Add-AppxPackage -LiteralPath $env:ALTAIR_APPX_PATH",
            ]);
            #[cfg(windows)]
            {
                cmd.creation_flags(0x0800_0000);
            }
            let status = cmd.status().await?;
            let code = status.code().unwrap_or(-1);
            if status.success() {
                return Ok(());
            }
            anyhow::bail!("Add-AppxPackage exited with code {code}");
        }
        altair_pm::GitHubAssetKind::Msi => {
            let mut args = vec![
                "/i".to_string(),
                path.to_string_lossy().to_string(),
                if ctx.req.interactive {
                    "/passive".to_string()
                } else {
                    "/qn".to_string()
                },
                "/norestart".to_string(),
            ];
            if ctx.req.scope == altair_core::InstallScope::Machine {
                args.push("ALLUSERS=1".to_string());
            }
            if let Some(loc) = custom_location {
                args.push(format!("INSTALLDIR={loc}"));
            }
            if let Some(extra) = custom_args {
                args.extend(altair_pm::split_cli_args_safe(extra));
            }
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] Running msiexec.exe with {}...",
                    args.get(2).map(String::as_str).unwrap_or("/qn")
                )))
                .await;
            let code = run_exe_with_optional_elevation(
                std::path::Path::new("msiexec.exe"),
                &args,
                ctx.req.interactive,
                ctx.elevate,
                ctx.prog_tx,
            )
            .await?;
            if matches!(code, 0 | 3010) {
                return Ok(());
            }
            anyhow::bail!("GitHub MSI installer exited with code {code}");
        }
        altair_pm::GitHubAssetKind::InstallerExe | altair_pm::GitHubAssetKind::PortableExe => {}
    }

    let path_owned = path.to_path_buf();
    let flavor =
        tokio::task::spawn_blocking(move || altair_pm::detect_exe_installer_flavor(&path_owned))
            .await
            .unwrap_or(altair_pm::ExeInstallerFlavor::Unknown);
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[github] Detected executable profile: {}",
            flavor.display_label()
        )))
        .await;

    if flavor == altair_pm::ExeInstallerFlavor::PortableStandalone
        || (asset_kind == altair_pm::GitHubAssetKind::PortableExe
            && flavor == altair_pm::ExeInstallerFlavor::Unknown
            && ctx.req.prefer_portable)
    {
        let install_dir = canonical_portable_dir();
        std::fs::create_dir_all(&install_dir)?;
        let exe_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("app.exe");
        let target_exe = install_dir.join(exe_name);
        std::fs::copy(path, &target_exe)?;
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[github] Installed standalone portable binary to {}",
                target_exe.display()
            )))
            .await;
        return install_github_portable_dir(ctx, release_tag, &install_dir).await;
    }

    let candidates = altair_pm::build_exe_installer_arg_candidates(
        flavor,
        ctx.req.interactive,
        ctx.req.scope,
        custom_location,
        custom_args,
    );
    let mut last_code = -1;
    for (idx, args) in candidates.iter().enumerate() {
        let preview = if args.is_empty() {
            "(interactive GUI)".to_string()
        } else {
            args.join(" ")
        };
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[github] Launching {}{} [{}]",
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("installer.exe"),
                if idx > 0 {
                    " (retry with fallback flags)"
                } else {
                    ""
                },
                preview
            )))
            .await;

        let code = run_exe_with_optional_elevation(
            path,
            args,
            ctx.req.interactive || args.is_empty(),
            ctx.elevate,
            ctx.prog_tx,
        )
        .await?;
        last_code = code;
        if matches!(code, 0 | 3010) {
            if code == 3010 {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(
                        "[github] Installer completed cleanly (exit 3010: restart recommended)."
                            .to_string(),
                    ))
                    .await;
            }
            return Ok(());
        }
    }

    anyhow::bail!("GitHub release installer exited with code {last_code}")
}
