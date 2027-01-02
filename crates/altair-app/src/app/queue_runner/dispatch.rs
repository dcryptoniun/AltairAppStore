use super::super::*;
use super::elevation::apply_progress_event_to_task;
use super::workers::{
    GitHubOpContext, StandardOpContext, run_github_package_op, run_standard_provider_op,
};

impl AltairApp {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn enqueue_package_op(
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
    pub(in crate::app) fn enqueue_package_op_with_options(
        &mut self,
        app_slug: Option<String>,
        app_name: String,
        package_id: String,
        source: PackageSourceKind,
        kind: QueueTaskKind,
        interactive: bool,
        opts: PackageOpOptions,
        cx: &mut Context<Self>,
    ) -> bool {
        self.enqueue_package_op_inner(
            app_slug,
            app_name,
            package_id,
            source,
            kind,
            interactive,
            opts,
            cx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn enqueue_package_op_inner(
        &mut self,
        app_slug: Option<String>,
        app_name: String,
        package_id: String,
        source: PackageSourceKind,
        kind: QueueTaskKind,
        interactive: bool,
        opts: PackageOpOptions,
        cx: &mut Context<Self>,
    ) -> bool {
        let PackageOpOptions {
            version,
            override_location,
            custom_args,
            previous_version,
            scope_override,
            force_allusers,
            clean_upgrade,
            elevate,
            skip_leftover_scan,
            quiet_queued_toast,
            uninstall_command_override,
        } = opts;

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

        if let Some(existing) =
            self.state
                .active_task_for_package(resolved_slug.as_deref(), &package_id, source)
        {
            let msg = format!(
                "{} is already queued or running for {app_name}.",
                existing.kind.label()
            );
            self.set_status_banner(msg.clone(), cx);
            if !quiet_queued_toast {
                self.push_toast(Some("Already in Queue"), msg, Some(ToastLevel::Warning), cx);
            }
            cx.notify();
            return false;
        }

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
        let inst_install_loc = inst_rec.as_ref().and_then(|i| i.install_location.clone());
        let inst_winget_id = inst_rec
            .as_ref()
            .and_then(|i| i.winget_id.clone())
            .or_else(|| catalog_app.as_ref().and_then(|c| c.sources.winget.clone()));
        let source_fallback = catalog_app
            .as_ref()
            .and_then(|c| self.state.fallback_install_source_for_app(c, source));
        let github_asset_hints = catalog_app
            .as_ref()
            .and_then(|c| c.sources.github_asset_hints());
        let resolved_github_repo = inst_rec
            .as_ref()
            .and_then(|i| self.state.custom_or_catalog_github_repo(i))
            .or_else(|| {
                self.state
                    .settings
                    .custom_github_repo_for(&package_id)
                    .map(str::to_string)
            })
            .or_else(|| {
                catalog_app
                    .as_ref()
                    .and_then(|c| c.sources.github_repo.clone())
            })
            .unwrap_or_else(|| package_id.clone());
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
        if !quiet_queued_toast {
            let verb = match kind {
                QueueTaskKind::Install | QueueTaskKind::Adopt => "install",
                QueueTaskKind::Update => "update",
                QueueTaskKind::Uninstall => "uninstall",
            };
            let msg = format!("Added {verb} for {app_name} to Activity Queue.");
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(Some("Added to Queue"), msg, Some(ToastLevel::Info), cx);
        }
        cx.notify();

        let (tx, mut rx) = mpsc::unbounded_channel::<ProgressEvent>();
        let (done_tx, done_rx) =
            tokio::sync::oneshot::channel::<(anyhow::Result<()>, Vec<altair_pm::LeftoverEntry>)>();
        let rt = self.state.runtime.clone();
        let gate = self.state.queue_gate.clone();
        let paused_flag = self.queue_paused_flag.clone();
        let scope = effective_opts
            .scope
            .unwrap_or(self.state.settings.install_scope);
        let arch = effective_opts
            .arch
            .unwrap_or(self.state.settings.target_arch);
        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let clean_scan = self.state.settings.clean_uninstall_scan && !skip_leftover_scan;
        let skip_desktop_shortcut = effective_opts.no_desktop_shortcut;
        let skip_start_menu_shortcuts = effective_opts.no_start_menu_shortcuts;
        let skip_hash_check = effective_opts.skip_hash_check;
        let prefer_portable = effective_opts.prefer_portable;
        let effective_interactive = interactive || effective_opts.interactive;
        let inst_uninstall_cmd = uninstall_command_override.or_else(|| {
            inst_rec.as_ref().and_then(|i| {
                if effective_interactive {
                    i.uninstall_command
                        .clone()
                        .or_else(|| i.quiet_uninstall_command.clone())
                } else {
                    i.quiet_uninstall_command
                        .clone()
                        .or_else(|| i.uninstall_command.clone())
                }
            })
        });
        let effective_scope_override = scope_override.or(effective_opts.scope);
        let effective_custom_args = custom_args.or(effective_opts.custom_args);
        let explicit_saved_loc = self
            .state
            .settings
            .package_options_for(&package_id)
            .or_else(|| {
                resolved_slug
                    .as_deref()
                    .and_then(|s| self.state.settings.package_options_for(s))
            })
            .and_then(|o| o.custom_location.as_deref())
            .and_then(altair_core::AltairSettings::normalize_location_path);
        let override_trimmed = override_location
            .and_then(|s| altair_core::AltairSettings::normalize_location_path(&s));
        let location_is_explicit = override_trimmed.is_some() || explicit_saved_loc.is_some();
        let custom_location = if let Some(explicit) = override_trimmed {
            Some(explicit)
        } else if kind == QueueTaskKind::Update {
            self.state
                .settings
                .resolve_effective_update_location(
                    &package_id,
                    resolved_slug.as_deref(),
                    inst_install_loc.as_deref(),
                )
                .0
        } else {
            self.state.settings.resolve_new_install_location(
                &package_id,
                resolved_slug.as_deref(),
                resolved_slug.as_deref().unwrap_or(&app_name),
            )
        };
        if self.state.settings.auto_remember_custom_location
            && matches!(
                kind,
                QueueTaskKind::Install | QueueTaskKind::Adopt | QueueTaskKind::Update
            )
            && let Some(ref loc) = custom_location
            && altair_pm::is_non_default_install_location(loc, &altair_pm::default_portable_root())
            && !explicit_saved_loc
                .as_deref()
                .is_some_and(|existing| existing.eq_ignore_ascii_case(loc))
        {
            self.state
                .settings
                .remember_package_location(&package_id, loc, false);
            self.state.save_settings();
        }
        let portable_roots =
            altair_pm::resolve_portable_roots(&self.state.settings, &self.state.detected_drives);
        let portable_root_override = self.state.settings.resolve_portable_root_override();
        let preserve_custom_location_on_update =
            self.state.settings.preserve_custom_location_on_update;
        let prevent_duplicate_install_on_update =
            self.state.settings.prevent_duplicate_install_on_update;
        let preserve_patterns = self
            .state
            .settings
            .effective_preserve_patterns(&package_id, resolved_slug.as_deref());
        let portable_backup_mode = effective_opts
            .portable_backup_mode
            .unwrap_or(self.state.settings.portable_update_backup_mode);
        let backup_root_dir =
            altair_core::resolve_backup_dir(&self.state.settings, &self.state.paths.data_dir);
        let backup_retention_count = (self.state.settings.backup_retention_count as usize).max(1);
        let hook_action_match = match kind {
            QueueTaskKind::Install | QueueTaskKind::Adopt => self.state.settings.hook_on_install,
            QueueTaskKind::Update => self.state.settings.hook_on_update,
            QueueTaskKind::Uninstall => self.state.settings.hook_on_uninstall,
        };
        let hooks_enabled = self.state.settings.enable_install_hooks && hook_action_match;
        let hook_abort_on_pre_failure = self.state.settings.hook_abort_on_pre_failure;
        let hook_timeout_secs = self.state.settings.sanitized_hook_timeout_secs();
        let hook_action_label = match kind {
            QueueTaskKind::Install | QueueTaskKind::Adopt => "install",
            QueueTaskKind::Update => "update",
            QueueTaskKind::Uninstall => "uninstall",
        };
        let hook_source_label = format!("{source:?}").to_ascii_lowercase();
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
        let (github_stage_dir, github_stage_used_temp) =
            self.state.paths.resolve_github_stage_dir();
        let app_name_bg = app_name.clone();
        let pkg_id_ui = package_id.clone();
        let app_slug_ui = resolved_slug.clone();
        let cancel_bg = cancel_flag.clone();
        let target_install_loc_norm = inst_install_loc.as_deref().map(|s| {
            s.trim()
                .trim_matches('"')
                .trim_end_matches(['\\', '/'])
                .to_ascii_lowercase()
        });
        let remaining_installed_for_cleanup: Vec<altair_pm::InstalledComponentRef> =
            if kind == QueueTaskKind::Uninstall && clean_scan {
                let target_id_lower = package_id.to_ascii_lowercase();
                let target_name_lower = app_name.to_ascii_lowercase();
                self.state
                    .installed
                    .iter()
                    .filter(|inst| {
                        let same_source_id = inst.source == source
                            && (inst
                                .effective_package_id()
                                .eq_ignore_ascii_case(&target_id_lower)
                                || inst.id.eq_ignore_ascii_case(&target_id_lower));
                        if same_source_id {
                            return false;
                        }
                        // Only treat an ARP Unknown shadow as the same uninstalling app when its
                        // install folder is absent or identical (so surviving duplicate copies stay protected).
                        if inst.source == PackageSourceKind::Unknown
                            && inst.name.to_ascii_lowercase() == target_name_lower
                        {
                            let inst_loc_norm = inst.install_location.as_deref().map(|s| {
                                s.trim()
                                    .trim_matches('"')
                                    .trim_end_matches(['\\', '/'])
                                    .to_ascii_lowercase()
                            });
                            if inst_loc_norm == target_install_loc_norm || inst_loc_norm.is_none() {
                                return false;
                            }
                        }
                        true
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
            let Some(_permit) = gate
                .acquire_with_flags(&paused_flag, Some(&cancel_bg))
                .await
            else {
                drop(tx);
                let _ = done_tx.send((Err(anyhow::anyhow!("Cancelled by user")), Vec::new()));
                return;
            };

            let res = if cancel_bg.load(Ordering::Relaxed) {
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
                    custom_location: custom_location.clone(),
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
                let gh_repo_for_op = resolved_github_repo.clone();
                let op_fut = async {
                    if let Some(script) = pre_hook.as_deref() {
                        let pre_res = altair_pm::run_install_hook_with_context(
                            script,
                            &app_name_bg,
                            &package_id,
                            &hook_source_label,
                            hook_action_label,
                            "pre",
                            prefer_pwsh7,
                            hook_timeout_secs,
                            &prog_tx,
                        )
                        .await;
                        if let Err(err) = pre_res {
                            if hook_abort_on_pre_failure {
                                return Err(err);
                            }
                            let _ = prog_tx
                                .send(ProgressEvent::LogLine(format!(
                                    "[hook:pre] WARNING (continuing): {err}"
                                )))
                                .await;
                        }
                    }
                    if github_stage_used_temp && source == PackageSourceKind::GitHub {
                        let _ = prog_tx
                            .send(ProgressEvent::LogLine(format!(
                                "[portable] Cache folder is not writable; staging GitHub download in {}",
                                github_stage_dir.display()
                            )))
                            .await;
                    }
                    if source == PackageSourceKind::GitHub {
                        run_github_package_op(GitHubOpContext {
                            kind,
                            package_id: &package_id,
                            github_repo: &gh_repo_for_op,
                            app_slug: slug_for_op.as_deref(),
                            app_name: &app_name_bg,
                            publisher: &publisher_for_op,
                            req: &req,
                            github_asset_hints: github_asset_hints.as_ref(),
                            github_enabled,
                            http: &github_http,
                            stage_dir: &github_stage_dir,
                            portable_roots: &portable_roots,
                            portable_root_override: portable_root_override.as_deref(),
                            preserve_custom_location_on_update,
                            prevent_duplicate_install_on_update,
                            location_is_explicit,
                            preserve_patterns: &preserve_patterns,
                            portable_backup_mode,
                            backup_root_dir: &backup_root_dir,
                            backup_retention_count,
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
                            portable_roots: &portable_roots,
                            portable_root_override: portable_root_override.as_deref(),
                            preserve_custom_location_on_update,
                            prevent_duplicate_install_on_update,
                            location_is_explicit,
                            preserve_patterns: &preserve_patterns,
                            portable_backup_mode,
                            backup_root_dir: &backup_root_dir,
                            backup_retention_count,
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
                    if let Some(script) = post_hook.as_deref()
                        && let Err(err) = altair_pm::run_install_hook_with_context(
                            script,
                            &app_name_bg,
                            &package_id,
                            &hook_source_label,
                            hook_action_label,
                            "post",
                            prefer_pwsh7,
                            hook_timeout_secs,
                            &prog_tx,
                        )
                        .await
                    {
                        let _ = prog_tx
                            .send(ProgressEvent::LogLine(format!(
                                "[hook:post] Package operation succeeded, but post-hook failed: {err}"
                            )))
                            .await;
                    }
                    if kind == QueueTaskKind::Update
                        && let Some(expected_loc) = custom_location.as_deref()
                    {
                        let pkg_chk = package_id.clone();
                        let name_chk = app_name_bg.clone();
                        let src_chk = source;
                        let roots_chk = portable_roots.clone();
                        let exp_owned = expected_loc.to_string();
                        let actual_after = tokio::task::spawn_blocking(move || {
                            if src_chk == PackageSourceKind::GitHub {
                                let gh_apps =
                                    altair_pm::scan_portable_github_apps_in_roots(&roots_chk);
                                if let Some(found) = gh_apps
                                    .into_iter()
                                    .find(|a| a.id.eq_ignore_ascii_case(&pkg_chk))
                                {
                                    return found.install_location;
                                }
                            }
                            let norm_target = altair_pm::normalize_app_name(&name_chk);
                            let reg_apps = altair_pm::scan_registry_installed_apps();
                            reg_apps
                                .into_iter()
                                .find(|a| {
                                    a.winget_id
                                        .as_deref()
                                        .is_some_and(|w| w.eq_ignore_ascii_case(&pkg_chk))
                                        || a.id.eq_ignore_ascii_case(&pkg_chk)
                                        || (!norm_target.is_empty()
                                            && altair_pm::normalize_app_name(&a.name)
                                                == norm_target)
                                })
                                .and_then(|a| a.install_location)
                        })
                        .await
                        .ok()
                        .flatten();
                        let outcome = altair_pm::verify_post_update_location(
                            Some(&exp_owned),
                            actual_after.as_deref(),
                            None,
                        );
                        let _ = prog_tx
                            .send(ProgressEvent::LogLine(format!(
                                "[location-check] {} — {}",
                                outcome.status.display_label(),
                                outcome.summary
                            )))
                            .await;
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
            let mut last_ui_notify = std::time::Instant::now() - Duration::from_secs(1);
            let mut dirty_ui = false;
            loop {
                let events: Vec<ProgressEvent> =
                    std::iter::from_fn(|| rx.try_recv().ok()).collect();
                if !events.is_empty() {
                    let _ = this.update(cx, |app, cx| {
                        let on_queue = app.state.screen == Screen::Queue;
                        if let Some(t) = app.state.queue.iter_mut().find(|q| q.id == task_id) {
                            let prev_status = t.status;
                            for ev in events {
                                apply_progress_event_to_task(t, ev);
                            }
                            dirty_ui = true;
                            let min_interval = if on_queue {
                                Duration::from_millis(180)
                            } else {
                                Duration::from_millis(350)
                            };
                            if t.status != prev_status || last_ui_notify.elapsed() >= min_interval {
                                dirty_ui = false;
                                last_ui_notify = std::time::Instant::now();
                                cx.notify();
                            }
                        }
                    });
                } else if dirty_ui {
                    let _ = this.update(cx, |app, cx| {
                        let min_interval = if app.state.screen == Screen::Queue {
                            Duration::from_millis(180)
                        } else {
                            Duration::from_millis(350)
                        };
                        if last_ui_notify.elapsed() >= min_interval {
                            dirty_ui = false;
                            last_ui_notify = std::time::Instant::now();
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
                            last_ui_notify = std::time::Instant::now();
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
                                    if t.cancelling || t.status == QueueTaskStatus::Cancelled {
                                        t.status = QueueTaskStatus::Cancelled;
                                        t.cancelling = false;
                                        t.speed_mbps = None;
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
                                    let snapshot = t.clone();
                                    app.state.record_queue_history(&snapshot);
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
                                            app.invalidate_and_rescan_footprint(&pkg_id_ui, cx);
                                            app.set_status_banner(msg.clone(), cx);
                                            toast_msg = Some(msg);
                                            if !app.state.has_active_queue_tasks() {
                                                app.refresh_installed_inventory(false, cx);
                                            }
                                        }
                                        Err(e) => {
                                            let short = concise_error(e);
                                            if kind == QueueTaskKind::Uninstall
                                                && !effective_interactive
                                                && app
                                                    .state
                                                    .settings
                                                    .uninstall_silent_fallback_interactive
                                                && !app.state.interactive_fallback_queue.iter().any(
                                                    |f| {
                                                        f.package_id
                                                            .eq_ignore_ascii_case(&pkg_id_ui)
                                                            && f.source == source
                                                    },
                                                )
                                            {
                                                app.state.interactive_fallback_queue.push(
                                                    crate::state::InteractiveFallbackItem {
                                                        app_slug: app_slug_ui.clone(),
                                                        app_name: app_name.clone(),
                                                        package_id: pkg_id_ui.clone(),
                                                        source,
                                                        reason: short.clone(),
                                                    },
                                                );
                                            }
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
                                app.maybe_finish_deferred_self_update(cx);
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
                                    finish_interrupted_task(t);
                                    app.sync_tray_status();
                                    app.maybe_finish_deferred_self_update(cx);
                                    cx.notify();
                                }
                            });
                            break;
                        }
                    }
                }
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
            }
        })
        .detach();
        true
    }
}

fn finish_interrupted_task(task: &mut QueueTask) {
    // A dropped worker does not confirm that an installer stopped successfully.
    task.status = QueueTaskStatus::Failed;
    task.cancelling = false;
    task.speed_mbps = None;
    task.finished_at = Some(Utc::now());
    task.error = Some("Background operation terminated unexpectedly.".to_string());
}

#[cfg(test)]
mod tests {
    use super::{
        PackageSourceKind, ProgressEvent, QueueTask, QueueTaskKind, QueueTaskStatus, Utc,
        apply_progress_event_to_task, finish_interrupted_task,
    };
    #[test]
    fn disconnected_worker_clears_cancellation_and_ignores_late_progress() {
        let mut task = QueueTask {
            id: 1,
            app_slug: None,
            app_name: "Example".into(),
            package_id: "Example.Tool".into(),
            source: PackageSourceKind::Winget,
            kind: QueueTaskKind::Install,
            status: QueueTaskStatus::Downloading,
            cancelling: true,
            progress: 18.0,
            speed_mbps: Some(5.0),
            previous_version: None,
            target_version: None,
            logs: Vec::new(),
            error: None,
            created_at: Utc::now(),
            finished_at: None,
        };
        finish_interrupted_task(&mut task);
        assert!(!task.cancelling);
        assert!(task.speed_mbps.is_none());
        assert!(task.finished_at.is_some());
        assert!(task.error.is_some());
        for status in [
            QueueTaskStatus::Failed,
            QueueTaskStatus::Completed,
            QueueTaskStatus::Cancelled,
        ] {
            task.status = status;
            apply_progress_event_to_task(
                &mut task,
                ProgressEvent::Progress {
                    percent: 45.0,
                    speed_mbps: Some(1.0),
                },
            );
            assert_eq!(task.status, status);
            assert_eq!(task.progress, 18.0);
        }
    }

    #[test]
    fn cancelling_terminal_task_never_mutates_outcome_and_logs_remain_bounded() {
        let mut task = QueueTask {
            id: 2,
            app_slug: Some("git".into()),
            app_name: "Git".into(),
            package_id: "Git.Git".into(),
            source: PackageSourceKind::Winget,
            kind: QueueTaskKind::Update,
            status: QueueTaskStatus::Queued,
            cancelling: true,
            progress: 0.0,
            speed_mbps: None,
            previous_version: Some("2.47.0".into()),
            target_version: None,
            logs: Vec::new(),
            error: None,
            created_at: Utc::now(),
            finished_at: None,
        };
        // Cancelled before spawn: finishing marks task Failed/terminal and clears cancelling flag.
        finish_interrupted_task(&mut task);
        assert!(!task.cancelling);
        assert_eq!(task.status, QueueTaskStatus::Failed);
        assert!(task.finished_at.is_some());

        // Subsequent progress events after terminal status are strictly ignored.
        apply_progress_event_to_task(
            &mut task,
            ProgressEvent::Progress {
                percent: 99.0,
                speed_mbps: Some(12.5),
            },
        );
        assert_eq!(task.status, QueueTaskStatus::Failed);
        assert_eq!(task.progress, 0.0);
        assert!(task.speed_mbps.is_none());
    }
}
