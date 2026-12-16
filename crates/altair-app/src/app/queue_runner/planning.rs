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
        let is_elevated = altair_pm::is_running_elevated();
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        let altair_channel =
            altair_pm::current_altair_install_channel(self.state.paths.is_portable);
        let entries: Vec<crate::state::UpdatePlanEntry> = apps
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
    pub(in crate::app) fn enqueue_detected_installs(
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
                && !item.source.is_dev_tool()
                && !matches!(
                    item.source,
                    PackageSourceKind::Scoop | PackageSourceKind::MsStore
                );
            if needs_single_uac {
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

    pub(in crate::app) fn matching_running_process_names(
        &self,
        inst: &InstalledApp,
    ) -> Vec<String> {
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
}
