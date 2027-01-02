use super::super::*;

impl AltairApp {
    /// Appends a structured event to `<data_dir>/logs/audit.jsonl` and prepends it to live UI state.
    pub fn log_audit(
        &mut self,
        category: AuditCategory,
        level: AuditLevel,
        action: &str,
        target: Option<&str>,
        details: &str,
    ) {
        let id = self.state.next_audit_id;
        self.state.next_audit_id += 1;
        let entry = AuditLogEntry {
            id,
            timestamp: Utc::now(),
            category,
            level,
            action: action.to_string(),
            target: target.map(str::to_string),
            details: details.to_string(),
        };
        self.state.audit_logs.insert(0, entry.clone());
        if self.state.audit_logs.len() > MAX_AUDIT_ENTRIES {
            self.state.audit_logs.truncate(MAX_AUDIT_ENTRIES);
        }
        let _ = append_audit_entry(
            &self.state.paths.audit_log_path(),
            &entry,
            MAX_AUDIT_ENTRIES,
        );
    }

    /// Convenience logger for Settings toggles/selectors.
    pub fn audit_setting_change(&mut self, setting_name: &str, new_value: &str) {
        self.log_audit(
            AuditCategory::Settings,
            AuditLevel::Info,
            "Setting Updated",
            Some(setting_name),
            &format!("Set to {new_value}"),
        );
    }

    /// Clears persisted audit history from disk and memory.
    pub fn clear_audit_logs(&mut self, cx: &mut Context<Self>) {
        self.state.audit_logs.clear();
        let _ = clear_audit_log(&self.state.paths.audit_log_path());
        self.log_audit(
            AuditCategory::System,
            AuditLevel::Info,
            "Activity Logs Cleared",
            None,
            "User cleared prior Activity Logs entries",
        );
        self.push_toast(
            None,
            "Activity log history cleared.",
            Some(ToastLevel::Info),
            cx,
        );
        cx.notify();
    }

    /// Updates the age retention policy (in days, 0 = manual) for persistent Activity Logs and
    /// immediately prunes expired entries on disk and in memory.
    pub fn set_audit_log_retention_days(&mut self, days: u16, cx: &mut Context<Self>) {
        self.state.settings.audit_log_retention_days = days;
        self.state.save_settings();
        let before = self.state.audit_logs.len();
        if days > 0
            && let Ok(kept) =
                altair_core::prune_audit_log_by_age(&self.state.paths.audit_log_path(), days)
        {
            self.state.audit_logs = kept;
        }
        let pruned = before.saturating_sub(self.state.audit_logs.len());
        let label = if days == 0 {
            "Manual (Keep Forever)".to_string()
        } else {
            format!("{days} days")
        };
        self.audit_setting_change("Activity Log Retention", &label);
        if pruned > 0 {
            self.push_toast(
                None,
                format!("Activity Log retention set to {label} ({pruned} older event(s) pruned)."),
                Some(ToastLevel::Success),
                cx,
            );
        }
        cx.notify();
    }

    /// Updates rolling diagnostic log file retention (`altair-diag-YYYY-MM-DD.log`, 0 = manual)
    /// and immediately prunes stale diagnostic log files on disk.
    pub fn set_diagnostic_log_retention_days(&mut self, days: u16, cx: &mut Context<Self>) {
        self.state.settings.diagnostic_log_retention_days = days;
        self.state.save_settings();
        let pruned = altair_core::prune_diagnostic_logs_by_age(&self.state.paths.logs_dir(), days);
        let label = if days == 0 {
            "Manual (Keep Forever)".to_string()
        } else {
            format!("{days} days")
        };
        self.audit_setting_change("Diagnostic Log Retention", &label);
        if pruned > 0 {
            self.push_toast(
                None,
                format!("Diagnostic retention set to {label} ({pruned} old log file(s) pruned)."),
                Some(ToastLevel::Success),
                cx,
            );
        }
        cx.notify();
    }

    /// Populates the App Detail GitHub repository input field from saved overrides or ARP hints.
    pub fn sync_detail_github_input(
        &mut self,
        package_key: &str,
        suggestion: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self
            .state
            .settings
            .custom_github_repo_for(package_key)
            .map(str::to_string)
            .or_else(|| suggestion.map(str::to_string))
            .unwrap_or_default();
        self.detail_github_repo_input
            .update(cx, |inp, cx| inp.set_value(current, window, cx));
        cx.notify();
    }

    /// Links, updates, or clears a custom GitHub `owner/repo` tracker for an app (e.g. Unmanaged ARP entries).
    pub fn set_custom_github_repo_link(
        &mut self,
        package_key: &str,
        slug: &str,
        installed_version: &str,
        explicit_repo: Option<&str>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let raw_val = match explicit_repo {
            Some(v) => Some(v.to_string()),
            None => Some(self.detail_github_repo_input.read(cx).value().to_string()),
        };
        let target_key = self
            .state
            .find_installed_by_package_id(package_key)
            .map(|inst| inst.effective_package_id().to_string())
            .unwrap_or_else(|| package_key.to_string());

        match self
            .state
            .settings
            .set_custom_github_repo(&target_key, raw_val.as_deref())
        {
            Ok(Some(normalized)) => {
                self.state.save_settings();
                if let Some(w) = window {
                    self.detail_github_repo_input
                        .update(cx, |inp, cx| inp.set_value(normalized.clone(), w, cx));
                }
                if let Some(synth) = self.state.synthesized_detail_apps.get_mut(slug) {
                    synth.repository = Some(format!("https://github.com/{normalized}"));
                    synth.sources.github_repo = Some(normalized.clone());
                    if synth.summary.contains("Unmanaged") {
                        synth.summary = format!("Tracked via GitHub Releases ({normalized}).");
                    }
                    if !synth.badges.contains(&altair_core::BadgeKind::Verified) {
                        synth.badges.push(altair_core::BadgeKind::Verified);
                    }
                }
                self.state.sync_installed_flags();
                self.state.release_notes.remove(slug);
                self.state.release_notes_errors.remove(slug);
                self.state.release_sha256.remove(slug);
                self.audit_setting_change(
                    "Linked GitHub Repo",
                    &format!("{target_key} -> {normalized}"),
                );
                self.push_toast(
                    None,
                    format!("Linked GitHub repo {normalized} — checking latest release..."),
                    Some(ToastLevel::Success),
                    cx,
                );
                self.check_single_github_repo_update(
                    &target_key,
                    &normalized,
                    installed_version,
                    slug,
                    cx,
                );
            }
            Ok(None) => {
                self.state.save_settings();
                if let Some(w) = window {
                    self.detail_github_repo_input
                        .update(cx, |inp, cx| inp.set_value(String::new(), w, cx));
                }
                if let Some(synth) = self.state.synthesized_detail_apps.get_mut(slug) {
                    synth.repository = None;
                    synth.sources.github_repo = None;
                }
                let aliases: Vec<String> = self
                    .state
                    .find_installed_by_package_id(&target_key)
                    .map(altair_core::installed_aliases)
                    .unwrap_or_else(|| vec![target_key.to_ascii_lowercase()]);
                for inst in &mut self.state.installed {
                    if altair_core::installed_aliases(inst)
                        .iter()
                        .any(|a| aliases.iter().any(|b| a == b))
                        && (inst.source == PackageSourceKind::Unknown
                            || inst.update_source == Some(PackageSourceKind::GitHub))
                    {
                        inst.available_version = None;
                        inst.update_source = None;
                    }
                }
                self.state.updates.retain(|u| {
                    !(u.source == PackageSourceKind::GitHub
                        && (aliases.iter().any(|a| u.package_id.eq_ignore_ascii_case(a))
                            || u.package_id
                                .eq_ignore_ascii_case(&raw_val.clone().unwrap_or_default())))
                });
                self.state.github_repo_statuses.remove(&target_key);
                self.state.release_notes.remove(slug);
                self.state.release_notes_errors.remove(slug);
                self.state.release_sha256.remove(slug);
                self.state.sync_installed_flags();
                self.sync_tray_status();
                self.audit_setting_change("Unlinked GitHub Repo", &target_key);
                self.push_toast(
                    None,
                    format!("Removed custom GitHub repo link for {target_key}."),
                    Some(ToastLevel::Info),
                    cx,
                );
                cx.notify();
            }
            Err(msg) => {
                self.push_toast(None, msg.to_string(), Some(ToastLevel::Warning), cx);
            }
        }
    }

    /// Jumps to Browse filtered by `Source: GitHub` with `query` prefilled to discover matching repos.
    pub fn search_github_for_app_name(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let clean = query.trim().to_string();
        self.state.browse_category = None;
        self.state.browse_source = Some(PackageSourceKind::GitHub);
        self.state.search_text = clean.clone();
        self.search_input
            .update(cx, |inp, cx| inp.set_value(clean.clone(), window, cx));
        self.state.refresh_browse_results();
        self.navigate(Screen::Browse, cx);
        if clean.len() >= 2 {
            self.trigger_live_github_search(&clean, 0, cx);
        }
        cx.notify();
    }

    /// Exports visible audit log entries to a user-selected `.txt` or `.jsonl` file.
    pub fn export_audit_logs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let export_entries = self.state.audit_logs.clone();
        let logs_dir = self.state.paths.logs_dir();
        let rx = cx.prompt_for_new_path(&logs_dir, Some("altair-audit-log.txt"));
        cx.spawn_in(window, async move |this, window| {
            let mut path = rx.await.ok()?.ok()??;
            if path.extension().is_none() {
                path.set_extension("txt");
            }
            let content = if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("jsonl"))
            {
                export_entries
                    .iter()
                    .filter_map(|e| serde_json::to_string(e).ok())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                format_audit_export_text(&export_entries)
            };
            match std::fs::write(&path, content) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!(
                                "Exported {} audit entries to {path_str}",
                                export_entries.len()
                            ),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("Audit log export failed: {err}"),
                            Some(ToastLevel::Error),
                            cx,
                        );
                    });
                }
            }
            Some(())
        })
        .detach();
    }

    /// Sets the top workspace status banner with optional auto-dismiss timer (`duration_secs`),
    /// automatically keeping banners with an actionable Admin retry button pinned until resolved.
    pub fn set_status_banner(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        let msg = message.into();
        let can_admin_retry = !self.state.failed_tasks().is_empty()
            && !altair_pm::is_running_elevated()
            && (msg.contains("failed") || msg.contains("1603") || msg.contains("Admin"));
        let can_open_queue = self.state.screen != Screen::Queue
            && self.state.has_active_queue_tasks()
            && (msg.contains("Queue") || msg.contains("queue"));
        let severity = if can_admin_retry {
            BannerSeverity::Error
        } else if msg.to_ascii_lowercase().contains("warning") {
            BannerSeverity::Warning
        } else {
            BannerSeverity::Info
        };
        let action = if can_admin_retry {
            Some(BannerAction::RetryFailedAdmin)
        } else if can_open_queue {
            Some(BannerAction::OpenQueue)
        } else {
            None
        };
        self.set_status_banner_typed(msg, severity, action, cx);
    }

    /// Sets the top workspace status banner with explicit typed severity and contextual action,
    /// avoiding locale-fragile substring matching.
    pub fn set_status_banner_typed(
        &mut self,
        message: impl Into<String>,
        severity: BannerSeverity,
        action: Option<BannerAction>,
        cx: &mut Context<Self>,
    ) {
        let msg = message.into();
        let keep_pinned_for_retry = action == Some(BannerAction::RetryFailedAdmin)
            && !self.state.failed_tasks().is_empty()
            && !altair_pm::is_running_elevated();
        let duration = if keep_pinned_for_retry {
            None
        } else {
            self.state.settings.sanitized_status_banner_duration()
        };
        let id = self.state.next_banner_id;
        self.state.next_banner_id += 1;
        let now = std::time::Instant::now();
        self.state.status_banner = Some(StatusBannerState::new_typed(
            id, msg, severity, action, duration, now,
        ));
        // Cancel any previous timer immediately so replacements never drift.
        self.banner_dismiss_task = None;
        if duration.is_some() {
            self.schedule_banner_dismiss(cx);
        }
        cx.notify();
    }

    pub fn dismiss_status_banner(&mut self, cx: &mut Context<Self>) {
        self.state.status_banner = None;
        self.banner_dismiss_task = None;
        cx.notify();
    }

    pub fn set_status_banner_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let should_reschedule = if let Some(banner) = self.state.status_banner.as_mut() {
            let changed = banner.hovered != hovered;
            banner.set_hovered(hovered, std::time::Instant::now());
            changed
        } else {
            false
        };
        if should_reschedule {
            if hovered {
                self.banner_dismiss_task = None;
            } else {
                self.schedule_banner_dismiss(cx);
            }
            cx.notify();
        }
    }

    /// Schedules a single-shot cancellable task that clears the active banner exactly at expiration.
    pub(in crate::app) fn schedule_banner_dismiss(&mut self, cx: &mut Context<Self>) {
        self.banner_dismiss_task = None;
        let now = std::time::Instant::now();
        let Some(banner) = self.state.status_banner.as_ref() else {
            return;
        };
        if banner.hovered {
            return;
        }
        let Some(remaining) = banner.remaining_duration(now) else {
            return;
        };
        let target_id = banner.id;
        let target_epoch = banner.resume_epoch;
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(remaining).await;
            let _ = this.update(cx, |app, cx| {
                let matches = app.state.status_banner.as_ref().is_some_and(|b| {
                    b.id == target_id && b.resume_epoch == target_epoch && !b.hovered
                });
                if matches {
                    app.state.status_banner = None;
                    app.banner_dismiss_task = None;
                    cx.notify();
                }
            });
        });
        self.banner_dismiss_task = Some(task);
    }

    /// Starts the background interval loop that removes finished Activity Queue entries once
    /// they age past `settings.queue_auto_clear_minutes`.
    pub fn start_queue_auto_clear_loop(&mut self, cx: &mut Context<Self>) {
        if self.queue_cleanup_timer_running {
            return;
        }
        self.queue_cleanup_timer_running = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(20))
                    .await;
                let alive = this
                    .update(cx, |app, cx| {
                        let mins = app.state.settings.queue_auto_clear_minutes;
                        if mins > 0 {
                            let removed = prune_expired_queue_tasks(
                                &mut app.state.queue,
                                mins,
                                app.state.settings.queue_auto_clear_scope,
                                Utc::now(),
                            );
                            if removed > 0 {
                                cx.notify();
                            }
                        }
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    /// Auto-rotates the Discover hero featured starter pack every 8 seconds when Discover is visible,
    /// rotation is unpaused, and reduced motion is not active.
    pub fn start_spotlight_rotation_loop(&mut self, cx: &mut Context<Self>) {
        if self.spotlight_timer_running {
            return;
        }
        self.spotlight_timer_running = true;
        // 8s cadence matches the GPU-driven 60fps circular pie timer inside Discover's hero card.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(8)).await;
                let alive = this
                    .update(cx, |app, cx| {
                        let len = app.state.starter_packs.len();
                        let recently_interacted = app
                            .state
                            .spotlight_manual_interaction_at
                            .is_some_and(|at| at.elapsed() < Duration::from_secs(16));
                        if app.state.screen == Screen::Discover
                            && !app.state.effective_reduced_motion()
                            && !app.state.spotlight_paused
                            && !recently_interacted
                            && app.state.active_pack_preview_slug.is_none()
                            && len > 1
                        {
                            app.state.spotlight_slide_dir = 1;
                            app.state.spotlight_index = (app.state.spotlight_index + 1) % len;
                            app.state.spotlight_anim_gen =
                                app.state.spotlight_anim_gen.wrapping_add(1);
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    /// Sets the active UI language (`None` = follow Windows display locale) and reloads `.ftl` bundles.
    pub fn set_language(&mut self, language: Option<String>, cx: &mut Context<Self>) {
        self.state.settings.language = language.clone();
        self.state.save_settings();
        self.state.reload_localizer();
        let active = self.state.localizer.active_tag().to_string();
        let label = language.as_deref().unwrap_or("System Auto");
        self.audit_setting_change("Display Language", &format!("{label} ({active})"));
        cx.notify();
    }

    /// Re-scans embedded and `<data_dir>/locales` `.ftl` translation files live.
    pub fn reload_translations(&mut self, cx: &mut Context<Self>) {
        self.state.reload_localizer();
        let count = self.state.localizer.available_locales().len();
        self.push_toast(
            None,
            format!("Reloaded translations ({count} locale(s) available)."),
            Some(ToastLevel::Success),
            cx,
        );
        cx.notify();
    }

    /// Opens the user's local `.ftl` translation folder in File Explorer for live testing.
    pub fn open_locales_folder(&mut self, cx: &mut Context<Self>) {
        let dir = self.state.paths.locales_dir();
        if let Err(err) = std::fs::create_dir_all(&dir) {
            let msg = format!("Could not create locales folder {}: {err}", dir.display());
            tracing::warn!("{msg}");
            self.push_toast(Some("Folder Error"), msg, Some(ToastLevel::Error), cx);
            return;
        }
        #[cfg(windows)]
        let spawn_res = std::process::Command::new("explorer.exe").arg(&dir).spawn();
        #[cfg(not(windows))]
        let spawn_res: std::io::Result<std::process::Child> = Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "File Explorer is only available on Windows",
        ));
        if let Err(err) = spawn_res {
            let msg = format!("Could not open locales folder {}: {err}", dir.display());
            tracing::warn!("{msg}");
            self.push_toast(Some("Folder Error"), msg, Some(ToastLevel::Error), cx);
            return;
        }
        self.push_toast(
            None,
            format!("Opened locales folder: {}", dir.display()),
            Some(ToastLevel::Info),
            cx,
        );
    }

    /// Enables or disables launching Altair automatically at Windows sign-in (`HKCU\...\Run`).
    pub fn set_launch_at_login(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.state.settings.launch_at_login = enabled;
        self.state.save_settings();
        if let Err(err) =
            altair_pm::sync_launch_at_login(enabled, self.state.settings.start_minimized_to_tray)
        {
            self.set_status_banner(format!("Failed to update Windows startup entry: {err}"), cx);
            self.log_audit(
                AuditCategory::Errors,
                AuditLevel::Error,
                "Startup Registration Failed",
                Some("Launch at Login"),
                &err.to_string(),
            );
        } else {
            let msg = if enabled {
                "Enabled auto-start when signing in to Windows.".to_string()
            } else {
                "Disabled auto-start at Windows sign-in.".to_string()
            };
            self.set_status_banner(msg, cx);
            self.audit_setting_change(
                "Launch at Login",
                if enabled { "Enabled" } else { "Disabled" },
            );
        }
        cx.notify();
    }

    /// Configures whether Altair starts in a window or minimized to the system tray.
    pub fn set_start_minimized(&mut self, minimized: bool, cx: &mut Context<Self>) {
        self.state.settings.start_minimized_to_tray = minimized;
        self.state.save_settings();
        if self.state.settings.launch_at_login {
            let _ = altair_pm::sync_launch_at_login(true, minimized);
        }
        cx.notify();
    }

    pub fn save_selected_catalog_as_pack(&mut self, cx: &mut Context<Self>) {
        let mut selected_slugs: Vec<String> =
            self.state.selected_catalog_slugs.iter().cloned().collect();
        selected_slugs.sort();
        let mut entries = Vec::new();
        for slug in selected_slugs {
            let Some(app) = self.resolve_catalog_app(&slug) else {
                continue;
            };
            if let Some((source, id)) = app.sources.preferred(&self.state.settings.source_priority)
            {
                entries.push(BundleAppEntry {
                    name: app.name.clone(),
                    slug: Some(app.slug.clone()),
                    source,
                    package_id: id.to_string(),
                    version: None,
                    pinned: false,
                    custom_args: None,
                });
            }
        }
        if entries.is_empty() {
            return;
        }
        let added = entries.len();
        self.state.pack_draft_id = None;
        self.state.pack_draft_apps = entries;
        self.state.pack_builder_open = true;
        self.state.selected_catalog_slugs.clear();
        self.navigate(Screen::Packs, cx);
        self.push_toast(
            None,
            format!("Loaded {added} selected app(s) into Pack Builder."),
            Some(ToastLevel::Info),
            cx,
        );
    }

    pub fn ignore_selected_update_rows(&mut self, cx: &mut Context<Self>) {
        let keys: Vec<String> = self.state.selected_update_ids.iter().cloned().collect();
        if keys.is_empty() {
            return;
        }
        let mut added = 0usize;
        for key in &keys {
            if !self
                .state
                .settings
                .ignored_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(key))
            {
                self.state.settings.ignored_packages.push(key.clone());
                added += 1;
            }
        }
        self.state.selected_update_ids.clear();
        self.state.sync_installed_flags();
        self.state.save_settings();
        self.sync_tray_status();
        self.set_status_banner(
            format!("Ignored updates for {added} selected package(s)."),
            cx,
        );
        self.log_audit(
            AuditCategory::Packages,
            AuditLevel::Warning,
            "Bulk Ignored Updates",
            None,
            &format!("Ignored {added} package(s) from Updates"),
        );
        cx.notify();
    }

    pub fn skip_selected_update_rows(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<(String, String)> = self
            .state
            .actionable_updates()
            .into_iter()
            .filter_map(|app| {
                let k = app.effective_package_id().to_string();
                let v = app.available_version.clone()?;
                self.state
                    .selected_update_ids
                    .contains(&k)
                    .then_some((k, v))
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        let mut count = 0usize;
        for (pkg_id, ver) in targets {
            let trimmed = ver.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !self
                .state
                .settings
                .skipped_versions
                .iter()
                .any(|(p, v)| p.eq_ignore_ascii_case(&pkg_id) && v == trimmed)
            {
                self.state
                    .settings
                    .skipped_versions
                    .push((pkg_id, trimmed.to_string()));
                count += 1;
            }
        }
        self.state.selected_update_ids.clear();
        self.state.sync_installed_flags();
        self.state.save_settings();
        self.sync_tray_status();
        let noun = if count == 1 { "version" } else { "versions" };
        self.set_status_banner(format!("Skipped {count} pending update {noun}."), cx);
        cx.notify();
    }

    pub fn pin_selected_update_rows(&mut self, cx: &mut Context<Self>) {
        let keys: Vec<String> = self.state.selected_update_ids.iter().cloned().collect();
        if keys.is_empty() {
            return;
        }
        let mut added = 0usize;
        for key in &keys {
            if !self
                .state
                .settings
                .pinned_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(key))
            {
                self.state.settings.pinned_packages.push(key.clone());
                added += 1;
            }
        }
        self.state.selected_update_ids.clear();
        self.state.sync_installed_flags();
        self.state.save_settings();
        self.sync_tray_status();
        let noun = if added == 1 { "package" } else { "packages" };
        self.set_status_banner(
            format!("Pinned {added} {noun} at their current version."),
            cx,
        );
        cx.notify();
    }

    pub fn set_selected_startup_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let targets: Vec<StartupAppEntry> = self
            .state
            .startup_apps
            .iter()
            .filter(|e| self.state.selected_startup_ids.contains(&e.id) && e.enabled != enabled)
            .cloned()
            .collect();
        if targets.is_empty() {
            self.state.selected_startup_ids.clear();
            cx.notify();
            return;
        }
        self.state.selected_startup_ids.clear();
        let is_elev = altair_pm::is_running_elevated();
        let mut user_targets = Vec::new();
        let mut admin_targets = Vec::new();
        for entry in targets {
            if entry.requires_admin() && !is_elev {
                admin_targets.push(entry);
            } else {
                user_targets.push(entry);
            }
        }

        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let mut succeeded_ids = Vec::new();
            let mut failed = 0usize;

            if !user_targets.is_empty() {
                let user_res = tokio::task::spawn_blocking(move || {
                    let mut ok_ids = Vec::new();
                    let mut err_cnt = 0usize;
                    for entry in user_targets {
                        if altair_pm::set_startup_app_enabled(&entry, enabled).is_ok() {
                            ok_ids.push(entry.id);
                        } else {
                            err_cnt += 1;
                        }
                    }
                    (ok_ids, err_cnt)
                })
                .await
                .unwrap_or_default();
                succeeded_ids.extend(user_res.0);
                failed += user_res.1;
            }

            if !admin_targets.is_empty() {
                let specs: Vec<ElevatedStartupSpec> = admin_targets
                    .iter()
                    .map(|e| ElevatedStartupSpec {
                        location: e.location,
                        name: e.name.clone(),
                        command: e.command.clone(),
                        location_detail: e.location_detail.clone(),
                        op: ElevatedStartupOp::SetEnabled,
                        enabled,
                    })
                    .collect();
                let outcomes = altair_pm::run_elevated_startup_ops(specs).await;
                for (idx, res) in outcomes {
                    if res.is_ok() {
                        if let Some(e) = admin_targets.get(idx) {
                            succeeded_ids.push(e.id.clone());
                        }
                    } else {
                        failed += 1;
                    }
                }
            }
            let _ = tx.send((succeeded_ids, failed));
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            let Ok((succeeded_ids, failed)) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                let changed = succeeded_ids.len();
                for id in &succeeded_ids {
                    if let Some(item) = app.state.startup_apps.iter_mut().find(|e| &e.id == id) {
                        item.enabled = enabled;
                    }
                }
                let state_lbl = if enabled { "Enabled" } else { "Disabled" };
                app.set_status_banner(
                    if failed == 0 {
                        format!("{state_lbl} {changed} selected startup entry(s).")
                    } else {
                        format!(
                            "{state_lbl} {changed} startup entry(s); {failed} failed or declined."
                        )
                    },
                    cx,
                );
                app.log_audit(
                    AuditCategory::System,
                    if failed == 0 {
                        AuditLevel::Info
                    } else {
                        AuditLevel::Warning
                    },
                    &format!("Bulk Startup {state_lbl}"),
                    None,
                    &format!("{changed} changed, {failed} failed"),
                );
                cx.notify();
            });
        })
        .detach();
    }

    /// Prompts confirmation to clean up all removable Startup entries whose executable target no longer exists.
    pub fn request_cleanup_missing_startup(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<StartupAppEntry> = self
            .state
            .startup_apps
            .iter()
            .filter(|e| {
                (self.state.startup_show_hidden || !e.is_hidden) && e.is_removable_missing()
            })
            .cloned()
            .collect();
        if targets.is_empty() {
            self.push_toast(
                Some("Missing Target Startup Cleanup"),
                "No removable Missing Target startup entries were found (protected Windows/MSIX tasks stay read-only).",
                Some(ToastLevel::Info),
                cx,
            );
            return;
        }
        self.state.confirm_delete_startup_batch = Some((
            format!(
                "Clean Up {} Missing-Target Startup Entry(s)?",
                targets.len()
            ),
            targets,
        ));
        cx.notify();
    }

    /// Prompts confirmation to delete all removable Startup entries currently selected in checkboxes.
    pub fn request_delete_selected_startup(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<StartupAppEntry> = self
            .state
            .startup_apps
            .iter()
            .filter(|e| self.state.selected_startup_ids.contains(&e.id) && e.can_delete())
            .cloned()
            .collect();
        if targets.is_empty() {
            self.push_toast(
                Some("Protected Startup Entries"),
                "Selected startup entries are Windows/MSIX protected and cannot be removed.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        self.state.confirm_delete_startup_batch = Some((
            format!("Remove {} Selected Startup Entry(s)?", targets.len()),
            targets,
        ));
        cx.notify();
    }

    /// Executes batched removal of confirmed Startup entries, routing Machine/Admin items via one UAC prompt.
    pub fn confirm_delete_startup_batch_entries(&mut self, cx: &mut Context<Self>) {
        let Some((_, entries)) = self.state.confirm_delete_startup_batch.take() else {
            return;
        };
        if entries.is_empty() {
            cx.notify();
            return;
        }

        let is_elev = altair_pm::is_running_elevated();
        let mut user_targets = Vec::new();
        let mut admin_targets = Vec::new();
        for entry in entries {
            if !entry.can_delete() {
                continue;
            }
            if entry.requires_admin() && !is_elev {
                admin_targets.push(entry);
            } else {
                user_targets.push(entry);
            }
        }

        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let mut removed_ids = Vec::new();
            let mut failed = 0usize;

            if !user_targets.is_empty() {
                let user_res = tokio::task::spawn_blocking(move || {
                    let mut ok_ids = Vec::new();
                    let mut err_cnt = 0usize;
                    for entry in user_targets {
                        if altair_pm::delete_startup_app_entry(&entry).is_ok() {
                            ok_ids.push(entry.id);
                        } else {
                            err_cnt += 1;
                        }
                    }
                    (ok_ids, err_cnt)
                })
                .await
                .unwrap_or_default();
                removed_ids.extend(user_res.0);
                failed += user_res.1;
            }

            if !admin_targets.is_empty() {
                let specs: Vec<ElevatedStartupSpec> = admin_targets
                    .iter()
                    .map(|e| ElevatedStartupSpec {
                        location: e.location,
                        name: e.name.clone(),
                        command: e.command.clone(),
                        location_detail: e.location_detail.clone(),
                        op: ElevatedStartupOp::Delete,
                        enabled: false,
                    })
                    .collect();
                let outcomes = altair_pm::run_elevated_startup_ops(specs).await;
                for (idx, res) in outcomes {
                    if res.is_ok() {
                        if let Some(e) = admin_targets.get(idx) {
                            removed_ids.push(e.id.clone());
                        }
                    } else {
                        failed += 1;
                    }
                }
            }

            let _ = tx.send((removed_ids, failed));
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            let Ok((removed_ids, failed)) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                let removed_count = removed_ids.len();
                if removed_count > 0 {
                    app.state
                        .startup_apps
                        .retain(|e| !removed_ids.iter().any(|r| r == &e.id));
                    for id in &removed_ids {
                        app.state.selected_startup_ids.remove(id);
                        app.state.settings.pinned_startup_ids.retain(|p| p != id);
                    }
                    app.state.save_settings();
                }
                let msg = if failed == 0 {
                    format!("Cleaned up {removed_count} orphaned/selected startup entry(s).")
                } else {
                    format!(
                        "Removed {removed_count} startup entry(s); {failed} failed or declined."
                    )
                };
                app.set_status_banner(msg.clone(), cx);
                app.log_audit(
                    AuditCategory::System,
                    if failed == 0 {
                        AuditLevel::Success
                    } else {
                        AuditLevel::Warning
                    },
                    "Startup Cleanup",
                    None,
                    &msg,
                );
                cx.notify();
            });
        })
        .detach();
    }
}
