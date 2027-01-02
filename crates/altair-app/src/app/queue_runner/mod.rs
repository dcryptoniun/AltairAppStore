use super::*;

mod dispatch;
mod elevation;
mod planning;
mod workers;

impl AltairApp {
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
            .find_installed_for_app(&app)
            .or_else(|| self.state.find_installed_by_package_id(&pkg_id))
            .cloned();
        if let Some(inst_ref) = inst.as_ref()
            && !altair_core::is_altair_target(Some(source), &pkg_id)
            && self.state.is_installed_app_running(inst_ref)
        {
            let procs = self.matching_running_process_names(inst_ref);
            self.state.running_conflict_prompt = Some(crate::state::RunningAppPrompt {
                app_slug: Some(app.slug),
                app_name: app.name,
                package_id: pkg_id,
                source,
                kind: QueueTaskKind::Install,
                process_names: procs,
                interactive,
                version,
                override_location: custom_loc,
                custom_args,
                preserve_appdata: false,
                bulk_uninstall_targets: Vec::new(),
            });
            cx.notify();
            return;
        }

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
            if self.state.active_task_for_installed(a).is_some() {
                continue;
            }
            if a.is_altair_app() {
                include_altair = true;
                continue;
            }
            pending.push(PendingUpgradeItem {
                app_slug: a.catalog_slug.clone(),
                app_name: a.name.clone(),
                package_id: a.effective_package_id().to_string(),
                source: a.effective_update_source(),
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
    pub(in crate::app) fn enqueue_detected_upgrades(
        &mut self,
        items: Vec<PendingUpgradeItem>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_detected_upgrades_cx(items, cx);
    }

    pub(in crate::app) fn enqueue_detected_upgrades_cx(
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
        let multi = regular_items.len() > 1;
        let mut queued_regular = 0usize;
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
                && !item.source.is_dev_tool()
                && !matches!(
                    item.source,
                    PackageSourceKind::Scoop | PackageSourceKind::MsStore
                );
            if needs_admin {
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
                        app_slug: item.app_slug.clone(),
                        app_name: item.app_name.clone(),
                        package_id: item.package_id.clone(),
                        source: item.source,
                        kind: QueueTaskKind::Update,
                        status: QueueTaskStatus::Queued,
                        cancelling: false,
                        progress: 0.0,
                        speed_mbps: None,
                        logs: Vec::new(),
                        error: None,
                        previous_version: item.previous_version.clone(),
                        target_version: None,
                        created_at: Utc::now(),
                        finished_at: None,
                    });
                } else if !multi {
                    let msg = format!("Update is already queued or running for {}.", item.app_name);
                    self.set_status_banner(msg.clone(), cx);
                    self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Warning), cx);
                }
            } else if self.enqueue_package_op_with_options(
                item.app_slug.clone(),
                item.app_name.clone(),
                item.package_id.clone(),
                item.source,
                QueueTaskKind::Update,
                false,
                PackageOpOptions {
                    previous_version: item.previous_version.clone(),
                    scope_override: detected_scope,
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
                let msg = format!("Added {total} update(s) to Activity Queue.");
                self.set_status_banner(msg.clone(), cx);
                self.push_toast(Some("Added to Queue"), msg, Some(ToastLevel::Info), cx);
            } else if !regular_items.is_empty() {
                let msg = "Selected updates are already queued or running.";
                self.set_status_banner(msg, cx);
                self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Info), cx);
            }
        }
        if saw_altair {
            self.trigger_altair_self_update_from_queue(regular_items.is_empty(), cx);
        }
        self.sync_tray_status();
    }

    pub(in crate::app) fn enqueue_uninstall_targets(
        &mut self,
        targets: Vec<(Option<String>, String, String, PackageSourceKind)>,
        prompt_if_running: bool,
        cx: &mut Context<Self>,
    ) -> usize {
        self.enqueue_uninstall_targets_with_cleanup(targets, prompt_if_running, false, cx)
    }

    pub(in crate::app) fn enqueue_uninstall_targets_with_cleanup(
        &mut self,
        targets: Vec<(Option<String>, String, String, PackageSourceKind)>,
        prompt_if_running: bool,
        preserve_appdata: bool,
        cx: &mut Context<Self>,
    ) -> usize {
        self.state.refresh_running_processes();
        let is_elevated = altair_pm::is_running_elevated();
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        let single_target = targets.len() == 1;
        let multi = targets.len() > 1;
        if prompt_if_running && targets.len() > 1 {
            let mut running_names = Vec::new();
            let mut running_procs = Vec::new();
            let mut valid_targets = Vec::new();
            for (app_slug, name, package_id, source) in &targets {
                if altair_core::is_altair_target(Some(*source), package_id) {
                    continue;
                }
                let inst = self
                    .state
                    .find_installed_by_source_and_id(*source, package_id)
                    .or_else(|| self.state.find_installed_by_package_id(package_id));
                let resolved_slug = app_slug
                    .as_deref()
                    .or_else(|| inst.and_then(|i| i.catalog_slug.as_deref()));
                if self
                    .state
                    .active_task_for_package(resolved_slug, package_id, *source)
                    .is_some()
                {
                    continue;
                }
                valid_targets.push((app_slug.clone(), name.clone(), package_id.clone(), *source));
                if let Some(inst_ref) = inst
                    && self.state.is_installed_app_running(inst_ref)
                {
                    if !running_names.contains(name) {
                        running_names.push(name.clone());
                    }
                    for p in self.matching_running_process_names(inst_ref) {
                        if !running_procs.contains(&p) {
                            running_procs.push(p);
                        }
                    }
                }
            }
            if !running_names.is_empty() {
                let first = &valid_targets[0];
                let preview = if running_names.len() <= 2 {
                    running_names.join(", ")
                } else {
                    format!(
                        "{}, {} +{} more",
                        running_names[0],
                        running_names[1],
                        running_names.len() - 2
                    )
                };
                self.state.running_conflict_prompt = Some(crate::state::RunningAppPrompt {
                    app_slug: first.0.clone(),
                    app_name: format!("{} Running App(s): {preview}", running_names.len()),
                    package_id: first.2.clone(),
                    source: first.3,
                    kind: QueueTaskKind::Uninstall,
                    process_names: running_procs,
                    interactive: false,
                    version: None,
                    override_location: None,
                    custom_args: None,
                    preserve_appdata,
                    bulk_uninstall_targets: valid_targets,
                });
                cx.notify();
                return 0;
            }
        }
        let mut elevated_batch: Vec<QueueTask> = Vec::new();
        let mut queued = 0usize;
        let mut skipped_dup = 0usize;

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

            if let Some(existing) =
                self.state
                    .active_task_for_package(resolved_slug.as_deref(), &package_id, source)
            {
                skipped_dup += 1;
                if single_target {
                    let msg = format!(
                        "{} is already queued or running for {name}.",
                        existing.kind.label()
                    );
                    self.set_status_banner(msg.clone(), cx);
                    self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Warning), cx);
                }
                continue;
            }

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
                    interactive: false,
                    version: None,
                    override_location: None,
                    custom_args: None,
                    preserve_appdata,
                    bulk_uninstall_targets: Vec::new(),
                });
                cx.notify();
                return queued;
            }

            let needs_admin = auto_elevate
                && !is_elevated
                && (inst.as_ref().is_some_and(|a| a.likely_requires_admin())
                    || matches!(source, PackageSourceKind::Chocolatey))
                && !source.is_dev_tool()
                && !matches!(
                    source,
                    PackageSourceKind::Scoop | PackageSourceKind::MsStore
                );
            if needs_admin {
                queued += 1;
                elevated_batch.push(QueueTask {
                    id: 0,
                    app_slug: resolved_slug,
                    app_name: name,
                    package_id,
                    source,
                    kind: QueueTaskKind::Uninstall,
                    status: QueueTaskStatus::Queued,
                    cancelling: false,
                    progress: 0.0,
                    speed_mbps: None,
                    logs: Vec::new(),
                    error: None,
                    previous_version: None,
                    target_version: None,
                    created_at: Utc::now(),
                    finished_at: None,
                });
            } else if self.enqueue_package_op_with_options(
                resolved_slug,
                name,
                package_id,
                source,
                QueueTaskKind::Uninstall,
                false,
                PackageOpOptions {
                    skip_leftover_scan: preserve_appdata,
                    quiet_queued_toast: multi,
                    ..Default::default()
                },
                cx,
            ) {
                queued += 1;
            }
        }
        if !elevated_batch.is_empty() {
            self.enqueue_tasks_elevated_with_feedback(elevated_batch, !multi, cx);
        }
        if multi {
            if queued > 0 {
                let msg = format!("Added {queued} uninstall(s) to Activity Queue.");
                self.set_status_banner(msg.clone(), cx);
                self.push_toast(Some("Added to Queue"), msg, Some(ToastLevel::Info), cx);
            } else if skipped_dup > 0 {
                let msg = "Selected app(s) are already queued or running.";
                self.set_status_banner(msg, cx);
                self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Info), cx);
            }
        }
        self.sync_tray_status();
        queued
    }

    /// Computes a safe uninstall target for a duplicate copy.
    /// When `other` shares the same `(source, effective_package_id)` as a surviving sibling,
    /// routes removal through its distinct MSI ProductCode GUID (`msiexec /X{GUID}`) instead of
    /// calling `winget uninstall --id`, guaranteeing the surviving copy is never removed.
    fn resolve_duplicate_uninstall_target(
        other: &InstalledApp,
        siblings: &[&InstalledApp],
    ) -> Result<(String, PackageSourceKind, Option<String>, bool), String> {
        if other.source == PackageSourceKind::Unknown {
            return Ok((other.id.clone(), PackageSourceKind::Unknown, None, false));
        }
        let shares_id = siblings.iter().any(|sib| {
            sib.source == other.source
                && sib
                    .effective_package_id()
                    .eq_ignore_ascii_case(other.effective_package_id())
        });
        if shares_id {
            let Some(guid) = altair_pm::installed_msi_product_guid(other) else {
                return Err(format!(
                    "Cannot safely remove duplicate {} ({}) without a distinct MSI product code — both copies share package ID {}.",
                    other.name,
                    other.installed_version,
                    other.effective_package_id()
                ));
            };
            let sibling_shares_guid = siblings
                .iter()
                .any(|sib| altair_pm::installed_msi_product_guid(sib).as_deref() == Some(&guid));
            if sibling_shares_guid {
                return Err(format!(
                    "Cannot safely remove duplicate {} ({}) because both copies share MSI product code {guid}.",
                    other.name, other.installed_version
                ));
            }
            return Ok((
                format!("msi::{guid}"),
                PackageSourceKind::Unknown,
                Some(format!("MsiExec.exe /X{guid}")),
                true,
            ));
        }
        Ok((
            other.effective_package_id().to_string(),
            other.source,
            None,
            false,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn enqueue_safe_duplicate_removal(
        &mut self,
        other: &InstalledApp,
        pkg_id: String,
        source: PackageSourceKind,
        uninstall_cmd_override: Option<String>,
        force_preserve_appdata: bool,
        multi: bool,
        cx: &mut Context<Self>,
    ) -> usize {
        let preserve = self.state.duplicate_preserve_appdata || force_preserve_appdata;
        if uninstall_cmd_override.is_none() {
            return self.enqueue_uninstall_targets_with_cleanup(
                vec![(
                    other.catalog_slug.clone(),
                    other.name.clone(),
                    pkg_id,
                    source,
                )],
                true,
                preserve,
                cx,
            );
        }
        let is_elevated = altair_pm::is_running_elevated();
        let auto_elevate = self.state.settings.auto_elevate_admin_packages;
        if auto_elevate && !is_elevated && other.likely_requires_admin() {
            let task = QueueTask {
                id: 0,
                app_slug: other.catalog_slug.clone(),
                app_name: other.name.clone(),
                package_id: pkg_id,
                source,
                kind: QueueTaskKind::Uninstall,
                status: QueueTaskStatus::Queued,
                cancelling: false,
                progress: 0.0,
                speed_mbps: None,
                logs: Vec::new(),
                error: None,
                previous_version: None,
                target_version: None,
                created_at: Utc::now(),
                finished_at: None,
            };
            return self.enqueue_tasks_elevated_with_feedback(vec![task], !multi, cx);
        }
        usize::from(self.enqueue_package_op_with_options(
            other.catalog_slug.clone(),
            other.name.clone(),
            pkg_id,
            source,
            QueueTaskKind::Uninstall,
            false,
            PackageOpOptions {
                skip_leftover_scan: preserve,
                quiet_queued_toast: multi,
                uninstall_command_override: uninstall_cmd_override,
                ..Default::default()
            },
            cx,
        ))
    }

    /// Keeps one selected duplicate installation and queues uninstalls for every other copy in that
    /// group, respecting `state.duplicate_preserve_appdata` so shared AppData stays safe when chosen.
    pub fn resolve_duplicate_keep_copy(
        &mut self,
        group_key: &str,
        keep_installed_idx: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(group) = self
            .state
            .duplicate_groups
            .iter()
            .find(|g| g.group_key == group_key)
            .cloned()
        else {
            return;
        };
        let Some(keep_app) = self.state.installed.get(keep_installed_idx).cloned() else {
            return;
        };

        let mut safe_targets = Vec::new();
        for &idx in &group.member_indices {
            if idx == keep_installed_idx {
                continue;
            }
            if let Some(other) = self.state.installed.get(idx).cloned() {
                match Self::resolve_duplicate_uninstall_target(&other, &[&keep_app]) {
                    Ok((pkg_id, source, cmd_override, force_preserve)) => {
                        safe_targets.push((other, pkg_id, source, cmd_override, force_preserve));
                    }
                    Err(err) => {
                        self.set_status_banner(err.clone(), cx);
                        self.push_toast(
                            Some("Duplicate Removal Blocked"),
                            err,
                            Some(ToastLevel::Warning),
                            cx,
                        );
                    }
                }
            }
        }
        if safe_targets.is_empty() {
            return;
        }

        // Preserve any pinned / custom GitHub repo preference attached to removed IDs onto the kept copy.
        let keep_aliases = altair_core::installed_aliases(&keep_app);
        let keep_key = keep_app.effective_package_id().to_string();
        let mut settings_changed = false;
        let keep_has_repo = self
            .state
            .settings
            .custom_github_repo_for_aliases(&keep_aliases)
            .is_some();
        if !keep_has_repo {
            for &idx in &group.member_indices {
                if idx == keep_installed_idx {
                    continue;
                }
                if let Some(other) = self.state.installed.get(idx) {
                    let other_aliases = altair_core::installed_aliases(other);
                    if let Some(repo) = self
                        .state
                        .settings
                        .custom_github_repo_for_aliases(&other_aliases)
                        .map(str::to_string)
                    {
                        if self
                            .state
                            .settings
                            .set_custom_github_repo(&keep_key, Some(&repo))
                            .is_ok()
                        {
                            settings_changed = true;
                        }
                        break;
                    }
                }
            }
        }
        if settings_changed {
            self.state.save_settings();
            self.state.sync_installed_flags();
        }

        let multi = safe_targets.len() > 1;
        let remove_cnt = safe_targets.len();
        let mut queued = 0usize;
        let mut any_forced_preserve = false;
        for (other, pkg_id, source, cmd_override, force_preserve) in safe_targets {
            any_forced_preserve |= force_preserve;
            queued += self.enqueue_safe_duplicate_removal(
                &other,
                pkg_id,
                source,
                cmd_override,
                force_preserve,
                multi,
                cx,
            );
        }
        let preserve = self.state.duplicate_preserve_appdata || any_forced_preserve;
        if queued > 0 {
            let mode_note = if preserve {
                "AppData & settings preserved"
            } else {
                "Clean leftover scan enabled"
            };
            self.log_audit(
                AuditCategory::Packages,
                AuditLevel::Info,
                "Resolved Duplicate App",
                Some(&keep_app.name),
                &format!(
                    "Keeping {} ({}, {}) and queued removal of {remove_cnt} duplicate copy/copies ({mode_note}).",
                    keep_app.name,
                    keep_app.source.display_name(),
                    keep_app.installed_version
                ),
            );
            let banner_msg = format!(
                "Keeping {} ({}) — queued {queued} duplicate removal(s) ({mode_note}).",
                keep_app.name,
                keep_app.source.display_name()
            );
            self.set_status_banner(banner_msg.clone(), cx);
            self.push_toast(
                Some("Added to Queue"),
                banner_msg,
                Some(ToastLevel::Info),
                cx,
            );
        }
        cx.notify();
    }

    /// Uninstalls a single chosen copy from a duplicate group while honoring `duplicate_preserve_appdata`.
    pub fn uninstall_duplicate_copy(
        &mut self,
        installed_idx: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(app) = self.state.installed.get(installed_idx).cloned() else {
            return;
        };
        let siblings: Vec<InstalledApp> = self
            .state
            .duplicate_groups
            .iter()
            .find(|g| g.member_indices.contains(&installed_idx))
            .map(|g| {
                g.member_indices
                    .iter()
                    .copied()
                    .filter(|&i| i != installed_idx)
                    .filter_map(|i| self.state.installed.get(i).cloned())
                    .collect()
            })
            .unwrap_or_default();
        let sibling_refs: Vec<&InstalledApp> = siblings.iter().collect();
        match Self::resolve_duplicate_uninstall_target(&app, &sibling_refs) {
            Ok((pkg_id, source, cmd_override, force_preserve)) => {
                self.enqueue_safe_duplicate_removal(
                    &app,
                    pkg_id,
                    source,
                    cmd_override,
                    force_preserve,
                    false,
                    cx,
                );
            }
            Err(err) => {
                self.set_status_banner(err.clone(), cx);
                self.push_toast(
                    Some("Duplicate Removal Blocked"),
                    err,
                    Some(ToastLevel::Warning),
                    cx,
                );
                cx.notify();
            }
        }
    }

    /// Dismisses a duplicate group in the current session when two separate tools share a name.
    pub fn dismiss_duplicate_group(&mut self, group_key: &str, cx: &mut Context<Self>) {
        let label = self
            .state
            .duplicate_groups
            .iter()
            .find(|g| g.group_key == group_key)
            .map(|g| g.display_name.clone())
            .unwrap_or_else(|| "selected group".to_string());
        self.state
            .dismissed_duplicate_groups
            .insert(group_key.to_string());
        self.state.refresh_duplicate_groups();
        let msg = format!("Marked {label} as Not Duplicates for this session.");
        self.set_status_banner(msg.clone(), cx);
        self.push_toast(None, msg, Some(ToastLevel::Info), cx);
        cx.notify();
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
            if t.status == QueueTaskStatus::Queued {
                t.status = QueueTaskStatus::Cancelled;
                t.cancelling = false;
                t.finished_at = Some(Utc::now());
                t.logs
                    .push("[altair] Operation cancelled before start.".to_string());
            } else if !t.cancelling {
                t.cancelling = true;
                t.logs.push(
                    "[altair] Cancellation requested — stopping running process...".to_string(),
                );
            }
        }
        self.maybe_finish_deferred_self_update(cx);
        cx.notify();
    }

    /// Cancels all queued tasks immediately and requests cancellation for all running tasks.
    pub fn cancel_all_active_tasks(&mut self, cx: &mut Context<Self>) {
        let mut cancelled_queued = 0_usize;
        let mut requested_running = 0_usize;
        let active_ids: Vec<u64> = self
            .state
            .queue
            .iter()
            .filter(|t| t.status.is_active())
            .map(|t| t.id)
            .collect();
        if active_ids.is_empty() {
            return;
        }
        for id in active_ids {
            if let Some(flag) = self.cancel_flags.get(&id) {
                flag.store(true, Ordering::Relaxed);
            }
            if let Some(t) = self.state.queue.iter_mut().find(|q| q.id == id)
                && t.status.is_active()
            {
                if t.status == QueueTaskStatus::Queued {
                    t.status = QueueTaskStatus::Cancelled;
                    t.cancelling = false;
                    t.finished_at = Some(Utc::now());
                    t.logs.push(
                        "[altair] Operation cancelled before start (Cancel All).".to_string(),
                    );
                    cancelled_queued += 1;
                } else if !t.cancelling {
                    t.cancelling = true;
                    t.logs.push(
                        "[altair] Cancellation requested (Cancel All) — stopping running process..."
                            .to_string(),
                    );
                    requested_running += 1;
                }
            }
        }
        let summary = match (cancelled_queued, requested_running) {
            (q, 0) if q > 0 => format!("Cancelled {q} queued task(s)."),
            (0, r) if r > 0 => format!("Cancellation requested for {r} running task(s)."),
            (q, r) if q > 0 || r > 0 => {
                format!("Cancelled {q} queued and requested stop for {r} running task(s).")
            }
            _ => "Cancellation already requested for all active tasks.".to_string(),
        };
        self.log_audit(
            AuditCategory::Packages,
            AuditLevel::Info,
            "Queue Cancel All",
            None,
            &summary,
        );
        self.push_toast(Some("Activity Queue"), summary, Some(ToastLevel::Info), cx);
        self.maybe_finish_deferred_self_update(cx);
        cx.notify();
    }

    /// Removes a single finished/failed/cancelled entry from the Activity Queue.
    pub fn remove_queue_task(&mut self, task_id: u64, cx: &mut Context<Self>) {
        self.state
            .queue
            .retain(|t| !(t.id == task_id && !t.status.is_active()));
        cx.notify();
    }

    /// Moves a queued task to the front of the queue list (above other queued tasks).
    pub fn move_queue_task_to_top(&mut self, task_id: u64, cx: &mut Context<Self>) {
        let Some(pos) = self
            .state
            .queue
            .iter()
            .position(|t| t.id == task_id && t.status == QueueTaskStatus::Queued)
        else {
            return;
        };
        if pos > 0 {
            let task = self.state.queue.remove(pos);
            self.state.queue.insert(0, task);
            cx.notify();
        }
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
            && !task.source.is_dev_tool()
            && !matches!(
                task.source,
                PackageSourceKind::Scoop | PackageSourceKind::MsStore
            )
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
            cancelling: false,
            progress: 0.0,
            speed_mbps: None,
            previous_version: None,
            target_version: None,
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
        if task.source.is_dev_tool()
            || matches!(
                task.source,
                PackageSourceKind::Scoop | PackageSourceKind::MsStore
            )
        {
            self.push_toast(
                None,
                format!(
                    "{} packages run per-user without Administrator elevation; retrying normally.",
                    task.source.display_name()
                ),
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

    /// Retries all unique elevatable failed tasks (WinGet/Chocolatey) sequentially under a single UAC prompt.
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
        let (eligible, skipped): (Vec<QueueTask>, Vec<QueueTask>) =
            failed.into_iter().partition(|t| {
                matches!(
                    t.source,
                    PackageSourceKind::Winget | PackageSourceKind::Chocolatey
                )
            });
        if eligible.is_empty() {
            self.push_toast(
                Some("Admin Retry Not Applicable"),
                "None of the failed tasks support elevated WinGet/Chocolatey retry (Scoop, Store, GitHub, and DevTools run without UAC).",
                Some(ToastLevel::Info),
                cx,
            );
            return;
        }
        if !skipped.is_empty() {
            self.push_toast(
                Some("Admin Retry Filtered"),
                format!(
                    "Queued {} WinGet/Chocolatey task(s) as Admin; skipped {} non-elevatable task(s).",
                    eligible.len(),
                    skipped.len()
                ),
                Some(ToastLevel::Info),
                cx,
            );
        }
        self.enqueue_tasks_elevated(eligible, window, cx);
    }
}
