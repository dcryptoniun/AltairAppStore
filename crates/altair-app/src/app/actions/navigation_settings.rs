use super::super::*;

impl AltairApp {
    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.state.sidebar_collapsed = !self.state.sidebar_collapsed;
        self.state.settings.sidebar_collapsed = self.state.sidebar_collapsed;
        self.state.save_settings();
        cx.notify();
    }

    pub fn mark_current_changelog_read(&mut self, cx: &mut Context<Self>) {
        if self
            .state
            .settings
            .mark_changelog_read(env!("CARGO_PKG_VERSION"))
        {
            self.state.save_settings();
            cx.notify();
        }
    }

    pub fn navigate(&mut self, next: Screen, cx: &mut Context<Self>) {
        if matches!(next, Screen::About) {
            if self.state.github_contributors.is_empty() && !self.state.loading_contributors {
                self.refresh_github_contributors(false, cx);
            }
            if self.state.about_changelog_expanded {
                self.mark_current_changelog_read(cx);
                if self.state.remote_changelog.is_none() {
                    self.refresh_remote_changelog(cx);
                }
            }
        }
        if matches!(next, Screen::Cleaner) {
            self.refresh_cleaner_receipts(cx);
        }
        if matches!(next, Screen::Library) && !self.state.footprint_scanning {
            let viewport_keys: Vec<String> = self
                .state
                .installed
                .iter()
                .take(40)
                .map(|a| a.effective_package_id().to_string())
                .collect();
            self.start_footprint_scan(false, viewport_keys, cx);
        }
        if matches!(next, Screen::Queue) && self.state.settings.always_show_queue_terminal {
            self.state.terminal_drawer_open = true;
        }
        if matches!(next, Screen::Debloater) && self.state.debloat.scan.is_none() {
            self.refresh_debloat_scan(cx);
        }
        if matches!(next, Screen::Recovery) {
            self.refresh_uninstall_backup_sessions(cx);
            if altair_pm::is_running_elevated() && self.state.restore_points_status.is_none() {
                self.refresh_restore_points(cx);
            }
        }
        if self.state.screen != next {
            self.state.previous_screen = self.state.screen.clone();
            self.state.screen = next;
            self.state.screen_anim_gen = self.state.screen_anim_gen.wrapping_add(1);
            cx.notify();
        }
    }

    pub fn open_app_detail(&mut self, slug: &str, cx: &mut Context<Self>) {
        self.state.detail_tab = crate::state::AppDetailTab::Overview;
        self.state.detail_options_open = false;
        self.state.detail_versions_show_all = false;
        self.state.selected_install_version = None;
        if let Some(app) = self.state.resolve_catalog_app(slug) {
            if let Some(winget_id) = &app.sources.winget {
                self.fetch_package_versions_for_slug(Some(&app.slug), winget_id, cx);
            }
            let effective_repo = app
                .sources
                .github_repo
                .clone()
                .or_else(|| self.state.discovered_github_repos.get(&app.slug).cloned())
                .or_else(|| altair_pm::extract_github_owner_repo(&app.homepage));
            if let Some(repo) = &effective_repo {
                self.state
                    .discovered_github_repos
                    .entry(app.slug.clone())
                    .or_insert_with(|| repo.clone());
                self.fetch_release_notes_if_needed(&app.slug, repo, cx);
                self.fetch_github_versions(repo, cx);
            }
            let want_shots = self.state.settings.auto_fetch_screenshots;
            let need_readme = !self.state.readme_descriptions.contains_key(&app.slug)
                && (effective_repo.is_some() || app.homepage.starts_with("http"));
            if want_shots || need_readme {
                self.fetch_app_media_overview(&app, false, want_shots, cx);
            }
        }
        self.navigate(Screen::AppDetail(slug.to_string()), cx);
    }

    /// Opens the App Detail screen for any installed app (curated or synthesized from system inventory).
    pub fn open_installed_app_detail(&mut self, inst: &InstalledApp, cx: &mut Context<Self>) {
        let slug = self.state.register_installed_detail_app(inst);
        self.open_app_detail(&slug, cx);
    }

    /// Resolves an `altair://app/<slug>` or `altair://install?id=<id>&source=<src>` deeplink
    /// against the curated catalog, falling back to pre-filled Browse + live WinGet search.
    pub fn open_deeplink_app(
        &mut self,
        id: &str,
        source: Option<&str>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if let Some(slug) = find_deeplink_catalog_slug(&self.state.curated_apps, id, source) {
            self.open_app_detail(&slug, cx);
            return;
        }
        // Fallback: open Browse with the visible search bar pre-filled and trigger live search.
        let query = id.to_string();
        self.state.search_text = query.clone();
        if let Some(win) = window {
            self.search_input.update(cx, |inp, cx| {
                inp.set_value(query.clone(), win, cx);
            });
        }
        self.state.refresh_browse_results();
        self.trigger_live_winget_search(&query, 0, cx);
        self.navigate(Screen::Browse, cx);
        self.push_toast(
            Some("Altair Link"),
            format!("Searching catalog for '{id}'…"),
            Some(ToastLevel::Info),
            cx,
        );
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        let target = match &self.state.previous_screen {
            Screen::AppDetail(_) => Screen::Discover,
            other => other.clone(),
        };
        if self.state.screen != target {
            self.state.screen = target;
            self.state.screen_anim_gen = self.state.screen_anim_gen.wrapping_add(1);
            cx.notify();
        }
    }

    pub(in crate::app) fn apply_current_theme(&self, window: Option<&mut Window>, cx: &mut App) {
        let def = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        apply_theme(&def, &self.state.settings, window, cx);
    }

    /// Forks the active locked preset into the device-local `Custom` theme if not already on it.
    /// Returns `Some(base_preset_name)` only when a new fork occurred.
    fn ensure_local_custom_theme(&mut self) -> Option<String> {
        let active = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        if altair_core::is_custom_local_theme(&active.name) {
            return None;
        }
        let base_name = active.name.clone();
        let forked = active.fork_to_local_custom();
        if let Err(err) = forked.save_atomic(&self.state.paths.local_custom_theme_path()) {
            tracing::warn!(error = %err, "Failed to persist device-local Custom theme");
        }
        if let Some(slot) = self
            .state
            .themes
            .iter_mut()
            .find(|t| altair_core::is_custom_local_theme(&t.name))
        {
            *slot = forked;
        } else {
            self.state.themes.push(forked);
        }
        self.state.settings.theme_name = altair_core::CUSTOM_LOCAL_THEME_NAME.to_string();
        // Reset backdrop to the base preset before applying the user's new override so
        // only the setting the user actually touched changes relative to the preset.
        self.state.settings.backdrop = active.backdrop;
        self.state.settings.custom_accent_hex = None;
        self.state.settings.sync_windows_accent = false;
        Some(base_name)
    }

    fn persist_local_custom_theme_backdrop(&mut self) {
        if let Some(slot) = self
            .state
            .themes
            .iter_mut()
            .find(|t| altair_core::is_custom_local_theme(&t.name))
        {
            slot.backdrop = self.state.settings.backdrop;
            let _ = slot.save_atomic(&self.state.paths.local_custom_theme_path());
        }
    }

    fn notify_forked_to_custom(&mut self, base_name: Option<String>, cx: &mut Context<Self>) {
        if let Some(base) = base_name {
            self.push_toast(
                Some("Switched to Custom Theme"),
                format!(
                    "'{base}' is a locked preset. Changes saved to your device-local Custom theme."
                ),
                Some(ToastLevel::Info),
                cx,
            );
        }
    }

    fn resolved_theme_for_export(&self, export_name: &str) -> AltairThemeDef {
        let active = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        if !altair_core::is_custom_local_theme(&active.name) {
            return active.with_exported_overrides(export_name, active.backdrop, None);
        }
        let dwm_pair = if self.state.settings.sync_windows_accent {
            crate::theme_loader::read_windows_dwm_accent_hex_pair()
        } else {
            None
        };
        let custom_pair = self
            .state
            .settings
            .custom_accent_hex
            .as_deref()
            .and_then(normalize_hex_color)
            .map(|hex| {
                let fg = altair_core::contrast_foreground_hex(&hex).to_string();
                (hex, fg)
            });
        let effective_pair = custom_pair.or(dwm_pair);
        let pair_refs = effective_pair
            .as_ref()
            .map(|(p, pf)| (p.as_str(), pf.as_str()));
        active.with_exported_overrides(export_name, self.state.settings.backdrop, pair_refs)
    }

    pub fn select_theme(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let def = find_theme(&self.state.themes, name).clone();
        let is_custom = altair_core::is_custom_local_theme(&def.name);
        self.state.settings.theme_name = def.name.clone();
        if !is_custom {
            // Presets (built-in or file-loaded) apply their recommended accent & backdrop locked.
            self.state.settings.backdrop = def.backdrop;
            self.state.settings.custom_accent_hex = None;
            self.state.settings.sync_windows_accent = false;
            self.accent_hex_input.update(cx, |input, cx| {
                input.set_value(String::new(), window, cx);
            });
        } else {
            self.state.settings.backdrop = def.backdrop;
            let accent_val = self
                .state
                .settings
                .custom_accent_hex
                .clone()
                .unwrap_or_default();
            self.accent_hex_input.update(cx, |input, cx| {
                input.set_value(accent_val, window, cx);
            });
        }
        apply_theme(&def, &self.state.settings, Some(window), cx);
        self.state.save_settings();
        self.audit_setting_change("Theme", &def.name);
        cx.notify();
    }

    pub fn set_backdrop(
        &mut self,
        mode: BackdropMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        let current_effective = if altair_core::is_custom_local_theme(&active.name) {
            self.state.settings.backdrop
        } else {
            active.backdrop
        };
        if current_effective == mode {
            return;
        }
        let forked = self.ensure_local_custom_theme();
        self.state.settings.backdrop = mode;
        self.persist_local_custom_theme_backdrop();
        self.apply_current_theme(Some(window), cx);
        self.state.save_settings();
        self.audit_setting_change("Window Backdrop", &format!("{mode:?}"));
        self.notify_forked_to_custom(forked, cx);
        cx.notify();
    }

    pub fn set_sync_windows_accent(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        let is_custom = altair_core::is_custom_local_theme(&active.name);
        if !is_custom && !enabled {
            return;
        }
        let forked = self.ensure_local_custom_theme();
        self.state.settings.sync_windows_accent = enabled;
        if enabled {
            self.state.settings.custom_accent_hex = None;
            self.accent_hex_input.update(cx, |input, cx| {
                input.set_value(String::new(), window, cx);
            });
        }
        self.apply_current_theme(Some(window), cx);
        self.state.save_settings();
        self.audit_setting_change(
            "Sync Windows Accent",
            if enabled { "Enabled" } else { "Disabled" },
        );
        self.notify_forked_to_custom(forked, cx);
        cx.notify();
    }

    pub fn set_custom_accent(
        &mut self,
        hex: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        let is_custom = altair_core::is_custom_local_theme(&active.name);
        let forked = match hex {
            Some(raw) => {
                if let Some(norm) = normalize_hex_color(&raw) {
                    let f = self.ensure_local_custom_theme();
                    self.state.settings.custom_accent_hex = Some(norm.clone());
                    self.state.settings.sync_windows_accent = false;
                    self.accent_hex_input.update(cx, |input, cx| {
                        input.set_value(norm, window, cx);
                    });
                    f
                } else {
                    self.push_toast(
                        None,
                        "Enter a valid #RRGGBB hex color (e.g. #38BDF8).".to_string(),
                        Some(ToastLevel::Warning),
                        cx,
                    );
                    return;
                }
            }
            None => {
                if !is_custom {
                    // Already using the locked preset's default accent.
                    return;
                }
                self.state.settings.custom_accent_hex = None;
                self.state.settings.sync_windows_accent = false;
                self.accent_hex_input.update(cx, |input, cx| {
                    input.set_value(String::new(), window, cx);
                });
                None
            }
        };
        self.apply_current_theme(Some(window), cx);
        self.state.save_settings();
        let accent_lbl = self
            .state
            .settings
            .custom_accent_hex
            .clone()
            .unwrap_or_else(|| "Theme Default".to_string());
        self.audit_setting_change("Accent Color", &accent_lbl);
        self.notify_forked_to_custom(forked, cx);
        cx.notify();
    }

    pub fn apply_custom_accent_from_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.accent_hex_input.read(cx).value().trim().to_string();
        if raw.is_empty() {
            self.set_custom_accent(None, window, cx);
        } else {
            self.set_custom_accent(Some(raw), window, cx);
        }
    }

    /// Saves the device-local `Custom` theme as a standalone reusable preset in `themes_dir()`.
    pub fn save_local_custom_theme_as_preset(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let typed = self
            .custom_theme_name_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let base_hint = find_theme(&self.state.themes, &self.state.settings.theme_name)
            .base_theme
            .clone()
            .unwrap_or_else(|| "Altair".to_string());
        let chosen_name = if typed.is_empty() {
            format!("My {base_hint}")
        } else {
            typed
        };
        if altair_core::is_custom_local_theme(&chosen_name) {
            self.push_toast(
                Some("Reserved Theme Name"),
                "'Custom' is reserved for your device-local working theme. Pick another name."
                    .to_string(),
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        let slug = altair_core::sanitize_pack_slug(&chosen_name);
        let dest = self.state.paths.themes_dir().join(format!("{slug}.toml"));
        let export_def = self.resolved_theme_for_export(&chosen_name);
        if let Err(err) = export_def.save_atomic(&dest) {
            self.push_toast(
                Some("Save Theme Failed"),
                format!("Could not save theme preset: {err}"),
                Some(ToastLevel::Error),
                cx,
            );
            return;
        }
        self.custom_theme_name_input.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
        self.state.themes = crate::theme_loader::load_all_themes_with_local(
            &self.state.paths.themes_dir(),
            &self.state.paths.local_custom_theme_path(),
        );
        self.select_theme(&chosen_name, window, cx);
        self.push_toast(
            Some("Theme Saved"),
            format!("Saved '{chosen_name}' to your Themes library and applied it as a preset."),
            Some(ToastLevel::Success),
            cx,
        );
    }

    /// Opens a native Save dialog to export the active theme (with effective overrides baked in).
    pub fn export_active_theme_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        let typed = self
            .custom_theme_name_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let export_name = if altair_core::is_custom_local_theme(&active.name) {
            if !typed.is_empty() && !altair_core::is_custom_local_theme(&typed) {
                typed
            } else {
                let base_hint = active.base_theme.as_deref().unwrap_or("Altair");
                format!("My {base_hint}")
            }
        } else {
            active.name.clone()
        };
        let export_def = self.resolved_theme_for_export(&export_name);
        let serialized = match export_def.to_toml() {
            Ok(raw) => raw,
            Err(err) => {
                self.push_toast(
                    Some("Export Theme Failed"),
                    format!("Could not serialize theme: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
                return;
            }
        };
        let dir = self.state.paths.themes_dir();
        let _ = std::fs::create_dir_all(&dir);
        let suggested = format!("{}.toml", altair_core::sanitize_pack_slug(&export_name));
        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
        cx.spawn_in(window, async move |this, window| {
            let mut path = rx.await.ok()?.ok()??;
            if path.extension().is_none() {
                path.set_extension("toml");
            }
            let res = std::fs::write(&path, serialized.as_bytes());
            let _ = this.update_in(window, |app, _, cx| match res {
                Ok(()) => {
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("theme.toml")
                        .to_string();
                    app.audit_setting_change("Theme Exported", &format!("{export_name} → {fname}"));
                    app.push_toast(
                        Some("Theme Exported"),
                        format!("Exported '{export_name}' to {fname}."),
                        Some(ToastLevel::Success),
                        cx,
                    );
                }
                Err(err) => {
                    app.push_toast(
                        Some("Export Theme Failed"),
                        format!("Could not write theme file: {err}"),
                        Some(ToastLevel::Error),
                        cx,
                    );
                }
            });
            Some(())
        })
        .detach();
    }

    /// Discards the device-local `Custom` theme and reverts to its base preset.
    pub fn discard_local_custom_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let local_path = self.state.paths.local_custom_theme_path();
        let base_target = self
            .state
            .themes
            .iter()
            .find(|t| altair_core::is_custom_local_theme(&t.name))
            .and_then(|t| t.base_theme.clone())
            .unwrap_or_else(|| "Altair Midnight (OLED)".to_string());
        let _ = std::fs::remove_file(&local_path);
        self.custom_theme_name_input.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
        self.state.themes = crate::theme_loader::load_all_themes(&self.state.paths.themes_dir());
        self.select_theme(&base_target, window, cx);
        self.push_toast(
            Some("Custom Theme Reset"),
            format!("Discarded local Custom theme and restored preset '{base_target}'."),
            Some(ToastLevel::Info),
            cx,
        );
    }

    pub fn set_font_scale(&mut self, scale: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.state.settings.font_scale = scale.clamp(0.90, 1.15);
        self.apply_current_theme(Some(window), cx);
        self.state.save_settings();
        self.audit_setting_change(
            "UI Scale",
            &format!("{:.0}%", self.state.settings.font_scale * 100.0),
        );
        cx.notify();
    }

    pub fn set_notification_placement(
        &mut self,
        placement: NotificationPlacement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.settings.notification_placement = placement;
        self.apply_current_theme(Some(window), cx);
        self.state.save_settings();
        self.audit_setting_change("Toast Placement", placement.display_label());
        self.push_toast(
            Some("Notification Placement"),
            format!("In-app toasts moved to {}.", placement.display_label()),
            Some(ToastLevel::Info),
            cx,
        );
        cx.notify();
    }

    pub fn set_respect_os_reduced_motion(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.state.settings.respect_os_reduced_motion = enabled;
        self.state.os_reduced_motion = altair_pm::os_animations_disabled();
        self.state.save_settings();
        self.audit_setting_change(
            "Sync Windows Reduced Motion",
            if enabled { "Enabled" } else { "Disabled" },
        );
        cx.notify();
    }

    pub fn set_background_scheduler(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.state.settings.background_scheduler_enabled = enabled;
        self.state.save_settings();
        match altair_pm::sync_background_scheduler(enabled, self.state.settings.update_schedule) {
            Ok(()) => {
                let msg = if enabled {
                    format!(
                        "Scheduled Windows background checks ({}).",
                        self.state.settings.update_schedule.display_label()
                    )
                } else {
                    "Disabled Windows Task Scheduler background checks.".to_string()
                };
                self.audit_setting_change("Background Task Scheduler", &msg);
                self.push_toast(None, msg, Some(ToastLevel::Success), cx);
            }
            Err(err) => {
                self.log_audit(
                    AuditCategory::Errors,
                    AuditLevel::Error,
                    "Background Scheduler Failed",
                    Some("schtasks"),
                    &err.to_string(),
                );
                self.push_toast(
                    Some("Scheduler Error"),
                    format!("Could not update Windows Task Scheduler: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub fn import_custom_theme_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select Altair Theme (.toml)".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let raw = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("Could not read theme file: {err}"),
                            Some(ToastLevel::Error),
                            cx,
                        );
                    });
                    return Some(());
                }
            };
            match AltairThemeDef::from_toml(&raw) {
                Ok(parsed) => {
                    let _ = this.update_in(window, |app, win, cx| {
                        if altair_core::is_custom_local_theme(&parsed.name) {
                            app.push_toast(
                                Some("Reserved Theme Name"),
                                "'Custom' is reserved for your device-local working theme. Rename the theme in the .toml file and try again."
                                    .to_string(),
                                Some(ToastLevel::Warning),
                                cx,
                            );
                            return;
                        }
                        let dest_name =
                            format!("{}.toml", altair_core::sanitize_pack_slug(&parsed.name));
                        let dest = app.state.paths.themes_dir().join(dest_name);
                        let mut clean_def = parsed.clone();
                        clean_def.base_theme = None;
                        if let Err(err) = clean_def.save_atomic(&dest) {
                            app.push_toast(
                                None,
                                format!("Failed to save theme: {err}"),
                                Some(ToastLevel::Error),
                                cx,
                            );
                            return;
                        }
                        app.state.themes = crate::theme_loader::load_all_themes_with_local(
                            &app.state.paths.themes_dir(),
                            &app.state.paths.local_custom_theme_path(),
                        );
                        app.select_theme(&parsed.name, win, cx);
                        app.push_toast(
                            None,
                            format!("Imported and locked preset theme '{}'", parsed.name),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("Invalid .toml theme: {err}"),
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

    pub fn toggle_pin(&mut self, key: &str, cx: &mut Context<Self>) {
        let now_pinned = if let Some(pos) = self
            .state
            .settings
            .pinned_packages
            .iter()
            .position(|p| p.eq_ignore_ascii_case(key))
        {
            self.state.settings.pinned_packages.remove(pos);
            false
        } else {
            self.state.settings.pinned_packages.push(key.to_string());
            true
        };
        let label = self
            .state
            .find_installed_by_package_id(key)
            .map(|inst| inst.name.clone())
            .unwrap_or_else(|| key.to_string());
        self.state.sync_installed_flags();
        self.state.save_settings();
        let msg = if now_pinned {
            format!("Pinned {label} — automatic updates paused.")
        } else {
            format!("Unpinned {label} — future updates enabled.")
        };
        self.set_status_banner(msg.clone(), cx);
        self.push_toast(None, msg, Some(ToastLevel::Info), cx);
        self.log_audit(
            AuditCategory::Packages,
            AuditLevel::Info,
            if now_pinned {
                "Pinned Package"
            } else {
                "Unpinned Package"
            },
            Some(key),
            if now_pinned {
                "Excluded package from automatic version updates"
            } else {
                "Re-enabled automatic updates for package"
            },
        );
        cx.notify();
    }

    /// Jumps straight to the canonical Ignore List inside Library.
    pub fn open_ignore_list_in_library(&mut self, cx: &mut Context<Self>) {
        self.state.library_filter = crate::state::LibraryFilter::Ignored;
        self.state.ignore_list_filter = crate::state::IgnoreListFilter::All;
        self.navigate(Screen::Library, cx);
    }

    /// Dismisses the first-run Notify Me / auto-update policy clarity notice permanently.
    pub fn dismiss_update_policy_notice(&mut self, cx: &mut Context<Self>) {
        self.state.settings.update_policy_notice_dismissed = true;
        self.state.save_settings();
        cx.notify();
    }

    pub fn skip_version(&mut self, pkg_id: &str, version: &str, cx: &mut Context<Self>) {
        if !self
            .state
            .settings
            .skipped_versions
            .iter()
            .any(|(p, v)| p.eq_ignore_ascii_case(pkg_id) && v == version)
        {
            let label = self
                .state
                .find_installed_by_package_id(pkg_id)
                .map(|inst| inst.name.clone())
                .unwrap_or_else(|| pkg_id.to_string());
            self.state
                .settings
                .skipped_versions
                .push((pkg_id.to_string(), version.to_string()));
            self.state.save_settings();
            let msg =
                format!("Skipped {label} v{version}. Restore anytime from Library → Ignore List.");
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(None, msg, Some(ToastLevel::Info), cx);
            self.log_audit(
                AuditCategory::Packages,
                AuditLevel::Info,
                "Skipped Version",
                Some(pkg_id),
                &format!("Skipped update version {version}"),
            );
        }
        cx.notify();
    }

    pub fn unskip_version(&mut self, pkg_id: &str, version: &str, cx: &mut Context<Self>) {
        let before = self.state.settings.skipped_versions.len();
        self.state
            .settings
            .skipped_versions
            .retain(|(p, v)| !(p.eq_ignore_ascii_case(pkg_id) && v == version));
        if self.state.settings.skipped_versions.len() < before {
            let label = self
                .state
                .find_installed_by_package_id(pkg_id)
                .map(|inst| inst.name.clone())
                .unwrap_or_else(|| pkg_id.to_string());
            self.state.save_settings();
            let msg = format!("Restored v{version} updates for {label}.");
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(None, msg, Some(ToastLevel::Success), cx);
            self.log_audit(
                AuditCategory::Packages,
                AuditLevel::Info,
                "Cleared Skipped Version",
                Some(pkg_id),
                &format!("Cleared skipped update version {version}"),
            );
        }
        cx.notify();
    }

    pub fn ignore_package(&mut self, pkg_id: &str, cx: &mut Context<Self>) {
        if !self
            .state
            .settings
            .ignored_packages
            .iter()
            .any(|p| p.eq_ignore_ascii_case(pkg_id))
        {
            let label = self
                .state
                .find_installed_by_package_id(pkg_id)
                .map(|inst| inst.name.clone())
                .unwrap_or_else(|| pkg_id.to_string());
            self.state
                .settings
                .ignored_packages
                .push(pkg_id.to_string());
            self.state.sync_installed_flags();
            self.state.save_settings();
            let msg =
                format!("Ignored updates for {label}. Restore anytime from Library → Ignore List.");
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(None, msg, Some(ToastLevel::Info), cx);
            self.log_audit(
                AuditCategory::Packages,
                AuditLevel::Warning,
                "Ignored Package Updates",
                Some(pkg_id),
                "Hidden future updates for this package",
            );
        }
        cx.notify();
    }

    pub fn unignore_package(&mut self, pkg_id: &str, cx: &mut Context<Self>) {
        let before = self.state.settings.ignored_packages.len();
        self.state
            .settings
            .ignored_packages
            .retain(|p| !p.eq_ignore_ascii_case(pkg_id));
        if self.state.settings.ignored_packages.len() < before {
            let label = self
                .state
                .find_installed_by_package_id(pkg_id)
                .map(|inst| inst.name.clone())
                .unwrap_or_else(|| pkg_id.to_string());
            self.state.sync_installed_flags();
            self.state.save_settings();
            let msg = format!("Restored updates for {label}.");
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(None, msg, Some(ToastLevel::Success), cx);
            self.log_audit(
                AuditCategory::Packages,
                AuditLevel::Info,
                "Unignored Package Updates",
                Some(pkg_id),
                "Re-enabled update visibility for this package",
            );
        }
        cx.notify();
    }

    pub fn toggle_ignore_package(&mut self, pkg_id: &str, cx: &mut Context<Self>) {
        if self
            .state
            .settings
            .ignored_packages
            .iter()
            .any(|p| p.eq_ignore_ascii_case(pkg_id))
        {
            self.unignore_package(pkg_id, cx);
        } else {
            self.ignore_package(pkg_id, cx);
        }
    }

    pub fn clear_all_ignored_and_skipped(&mut self, cx: &mut Context<Self>) {
        let count = self.state.suppressed_updates_count();
        if count == 0 {
            return;
        }
        self.state.settings.ignored_packages.clear();
        self.state.settings.skipped_versions.clear();
        self.state.sync_installed_flags();
        self.state.save_settings();
        let msg = format!("Restored updates for {count} ignored/skipped item(s).");
        self.set_status_banner(msg.clone(), cx);
        self.push_toast(None, msg, Some(ToastLevel::Success), cx);
        self.log_audit(
            AuditCategory::Packages,
            AuditLevel::Info,
            "Cleared Ignored & Skipped Updates",
            None,
            &format!("Restored {count} ignored package(s) and skipped version(s)"),
        );
        cx.notify();
    }

    pub fn set_package_source_enabled(
        &mut self,
        source: PackageSourceKind,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        if source == PackageSourceKind::Unknown {
            return;
        }
        if self.state.settings.is_source_enabled(source) == enabled {
            return;
        }
        self.state.settings.set_source_enabled(source, enabled);
        if source.is_dev_tool() {
            self.state.settings.dev_tools_initialized = true;
            self.state.settings.dev_tools_v2_initialized = true;
        }
        let source_name = source.display_name();
        let audit_label = format!("Source: {source_name}");

        self.state.save_settings();
        self.audit_setting_change(&audit_label, if enabled { "Enabled" } else { "Disabled" });

        if source != PackageSourceKind::GitHub {
            let new_state = if enabled {
                altair_pm::ProviderHealthState::NotScanned
            } else {
                altair_pm::ProviderHealthState::Disabled
            };
            if let Some(entry) = self
                .state
                .scan_report
                .providers
                .iter_mut()
                .find(|p| p.source == source)
            {
                entry.inventory_state = new_state;
                entry.update_state = new_state;
                entry.error_summary = None;
                if !enabled {
                    entry.inventory_count = 0;
                    entry.update_count = 0;
                }
            }

            if !enabled {
                self.state.provider_partitions.remove(&source);
                self.state.updates.retain(|u| u.source != source);
                self.state.installed.retain(|inst| inst.source != source);
                if self.state.update_provider_filter == Some(source) {
                    self.state.update_provider_filter = None;
                }
                if self.state.browse_source == Some(source) {
                    self.state.browse_source = None;
                }
            }
            self.state.sync_installed_flags();
            self.state.refresh_browse_results();
            self.sync_tray_status();
            self.set_status_banner(
                format!(
                    "{source_name} source {} — refreshing inventory.",
                    if enabled { "enabled" } else { "disabled" }
                ),
                cx,
            );
            cx.notify();
            self.refresh_installed_inventory(false, cx);
        } else {
            self.state.refresh_browse_results();
            self.set_status_banner(
                format!(
                    "{source_name} source {}.",
                    if enabled { "enabled" } else { "disabled" }
                ),
                cx,
            );
            cx.notify();
        }
    }

    pub fn toggle_leftover_selection(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some((_, entries)) = &mut self.state.cleanup_preview
            && let Some(entry) = entries.get_mut(idx)
            && entry.can_select()
        {
            entry.selected = !entry.selected;
            cx.notify();
        }
    }

    pub fn select_safe_leftovers_only(&mut self, cx: &mut Context<Self>) {
        if let Some((_, entries)) = &mut self.state.cleanup_preview {
            for entry in entries.iter_mut() {
                entry.selected = entry.safety == altair_pm::LeftoverSafety::SafeToRemove;
            }
            cx.notify();
        }
    }

    pub fn select_all_leftovers(&mut self, select: bool, cx: &mut Context<Self>) {
        if let Some((_, entries)) = &mut self.state.cleanup_preview {
            for entry in entries.iter_mut() {
                if entry.can_select() {
                    entry.selected = select;
                }
            }
            cx.notify();
        }
    }

    pub fn delete_previewed_leftovers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((app_name, entries)) = self.state.cleanup_preview.take() else {
            return;
        };
        let selected_count = entries.iter().filter(|e| e.can_delete()).count();
        if selected_count == 0 {
            self.state.cleanup_preview = Some((app_name, entries));
            self.push_toast(
                None,
                "No removable leftover folders are selected.",
                Some(ToastLevel::Warning),
                cx,
            );
            cx.notify();
            return;
        }
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let result = tokio::task::spawn_blocking(move || {
                let mut removed = 0usize;
                let mut skipped = 0usize;
                let mut remaining = Vec::new();
                let mut errors = Vec::new();
                for entry in entries {
                    if !entry.can_delete() {
                        skipped += 1;
                        remaining.push(entry);
                        continue;
                    }
                    match altair_pm::revalidate_and_remove_leftover(&entry.path) {
                        Ok(()) => removed += 1,
                        Err(err) => {
                            errors.push(format!(
                                "{}: {}",
                                entry.path.display(),
                                concise_error(&err)
                            ));
                            remaining.push(entry);
                        }
                    }
                }
                (removed, skipped, remaining, errors)
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(result);
        });

        let _ = window;
        cx.spawn(async move |this, cx| {
            if let Ok((removed, skipped, remaining, errors)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let msg = if errors.is_empty() {
                        if skipped > 0 {
                            format!(
                                "Removed {removed} selected leftover folder(s) for {app_name} ({skipped} shared/protected skipped)."
                            )
                        } else {
                            format!("Removed {removed} leftover folder(s) for {app_name}.")
                        }
                    } else {
                        app.state.cleanup_preview = Some((app_name.clone(), remaining));
                        format!(
                            "Removed {removed} leftover folder(s) for {app_name}; {} failed: {}",
                            errors.len(),
                            errors.join("; ")
                        )
                    };
                    app.log_audit(
                        AuditCategory::Packages,
                        if errors.is_empty() {
                            AuditLevel::Success
                        } else {
                            AuditLevel::Warning
                        },
                        "Clean Uninstall Cleanup",
                        Some(&app_name),
                        &msg,
                    );
                    app.set_status_banner(msg.clone(), cx);
                    app.push_toast(
                        None,
                        msg,
                        Some(if errors.is_empty() {
                            ToastLevel::Success
                        } else {
                            ToastLevel::Warning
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

    pub fn save_github_pat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let token = self.github_pat_input.read(cx).value().to_string();
        let trimmed = token.trim();
        if trimmed.is_empty() {
            self.push_toast(
                None,
                "Paste a read-only GitHub Personal Access Token before saving.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        match altair_pm::save_github_token(trimmed) {
            Ok(()) => {
                altair_pm::clear_github_release_cache();
                altair_pm::reset_github_rate_limit_status();
                self.state.github_token_configured = true;
                self.state.refresh_github_rate_limit_info();
                self.github_pat_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                self.log_audit(
                    AuditCategory::System,
                    AuditLevel::Success,
                    "GitHub Token Saved",
                    None,
                    "Saved read-only GitHub PAT in Windows Credential Manager",
                );
                self.push_toast(
                    None,
                    "GitHub token saved securely. Verifying 5,000 req/hr quota...",
                    Some(ToastLevel::Info),
                    cx,
                );
                self.probe_github_rate_limit(true, cx);
                cx.notify();
            }
            Err(err) => {
                self.push_toast(
                    None,
                    format!("Failed to save GitHub token: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
            }
        }
    }

    pub fn clear_github_pat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match altair_pm::clear_github_token() {
            Ok(()) => {
                altair_pm::clear_github_release_cache();
                altair_pm::reset_github_rate_limit_status();
                self.state.github_token_configured = false;
                self.state.refresh_github_rate_limit_info();
                self.github_pat_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                self.log_audit(
                    AuditCategory::System,
                    AuditLevel::Info,
                    "GitHub Token Removed",
                    None,
                    "Removed GitHub PAT from Windows Credential Manager",
                );
                self.push_toast(
                    None,
                    "GitHub token removed. Reverted to unauthenticated rate limit (60 req/hr).",
                    Some(ToastLevel::Info),
                    cx,
                );
                self.probe_github_rate_limit(false, cx);
                cx.notify();
            }
            Err(err) => {
                self.push_toast(
                    None,
                    format!("Failed to clear GitHub token: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
            }
        }
    }

    pub fn save_backup_gist_pat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let token = self.backup_gist_pat_input.read(cx).value().to_string();
        let trimmed = token.trim();
        if trimmed.is_empty() {
            self.push_toast(
                None,
                "Paste a GitHub Personal Access Token with Gist permission before saving.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        match altair_pm::save_backup_gist_token(trimmed) {
            Ok(()) => {
                self.state.backup_gist_token_configured = true;
                self.backup_gist_pat_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                self.log_audit(
                    AuditCategory::System,
                    AuditLevel::Success,
                    "Backup Gist Token Saved",
                    None,
                    "Saved dedicated Backup Gist PAT in Windows Credential Manager",
                );
                self.push_toast(
                    Some("Backup Gist Token Saved"),
                    "Dedicated Backup Gist PAT saved securely in Windows Credential Manager.",
                    Some(ToastLevel::Success),
                    cx,
                );
                cx.notify();
            }
            Err(err) => {
                self.push_toast(
                    None,
                    format!("Failed to save Backup Gist token: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
            }
        }
    }

    pub fn clear_backup_gist_pat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match altair_pm::clear_backup_gist_token() {
            Ok(()) => {
                self.state.backup_gist_token_configured = false;
                self.backup_gist_pat_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                self.log_audit(
                    AuditCategory::System,
                    AuditLevel::Info,
                    "Backup Gist Token Removed",
                    None,
                    "Removed dedicated Backup Gist PAT from Windows Credential Manager",
                );
                self.push_toast(
                    None,
                    "Backup Gist token removed from Windows Credential Manager.",
                    Some(ToastLevel::Info),
                    cx,
                );
                cx.notify();
            }
            Err(err) => {
                self.push_toast(
                    None,
                    format!("Failed to clear Backup Gist token: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
            }
        }
    }

    /// Writes a timestamped local backup of app settings (`altair-settings-*.toml`) in the backups folder.
    pub fn backup_settings_now(&mut self, cx: &mut Context<Self>) {
        let dir = altair_core::resolve_backup_dir(&self.state.settings, &self.state.paths.data_dir);
        match self.state.settings.backup_settings_snapshot(&dir) {
            Ok(path) => {
                let fname = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("altair-settings.toml")
                    .to_string();
                let msg = format!("Saved settings backup: {fname}");
                self.log_audit(
                    AuditCategory::Settings,
                    AuditLevel::Success,
                    "App Settings Backup Created",
                    Some(&fname),
                    &format!("Backed up app settings to {}", path.display()),
                );
                self.set_status_banner(msg.clone(), cx);
                self.push_toast(Some("Settings Backup"), msg, Some(ToastLevel::Success), cx);
            }
            Err(err) => {
                self.log_audit(
                    AuditCategory::Errors,
                    AuditLevel::Error,
                    "App Settings Backup Failed",
                    None,
                    &err.to_string(),
                );
                self.push_toast(
                    Some("Settings Backup Failed"),
                    format!("Could not back up settings: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
            }
        }
        cx.notify();
    }

    /// Exports current app settings (excluding Credential Manager PATs) to a user-selected `.toml` file.
    pub fn export_settings_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = altair_core::resolve_backup_dir(&self.state.settings, &self.state.paths.data_dir);
        let stamp = chrono::Local::now().format("%Y-%m-%d");
        let suggested = format!("altair-settings-{stamp}.toml");
        let serialized = match self.state.settings.to_toml_string() {
            Ok(toml_text) => toml_text,
            Err(err) => {
                self.push_toast(
                    Some("Export Failed"),
                    format!("Could not serialize app settings: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
                return;
            }
        };
        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
        cx.spawn_in(window, async move |this, window| {
            let mut path = rx.await.ok()?.ok()??;
            if path.extension().is_none() {
                path.set_extension("toml");
            }
            let res = std::fs::write(&path, serialized.as_bytes());
            let _ = this.update_in(window, |app, _, cx| match res {
                Ok(()) => {
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("altair-settings.toml")
                        .to_string();
                    let msg = format!("Exported app settings to {fname}");
                    app.log_audit(
                        AuditCategory::Settings,
                        AuditLevel::Success,
                        "App Settings Exported",
                        Some(&fname),
                        &format!("Exported settings to {}", path.display()),
                    );
                    app.set_status_banner(msg.clone(), cx);
                    app.push_toast(
                        Some("Settings Exported"),
                        msg,
                        Some(ToastLevel::Success),
                        cx,
                    );
                }
                Err(err) => {
                    app.push_toast(
                        Some("Export Failed"),
                        format!("Could not write settings file: {err}"),
                        Some(ToastLevel::Error),
                        cx,
                    );
                }
            });
            Some(())
        })
        .detach();
    }

    /// Imports app settings from a `.toml` file after creating an automatic safety backup of current settings.
    pub fn import_settings_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select Altair App Settings (.toml)".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let raw = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            Some("Import Failed"),
                            format!("Could not read settings file: {err}"),
                            Some(ToastLevel::Error),
                            cx,
                        );
                    });
                    return Some(());
                }
            };
            match altair_core::AltairSettings::from_toml_str(&raw) {
                Ok(parsed) => {
                    let _ = this.update_in(window, |app, win, cx| {
                        let backup_dir = altair_core::resolve_backup_dir(
                            &app.state.settings,
                            &app.state.paths.data_dir,
                        );
                        let safety_backup = app
                            .state
                            .settings
                            .backup_settings_snapshot(&backup_dir)
                            .ok();
                        let prev = app.state.settings.clone();
                        let sources_changed = prev.enable_winget != parsed.enable_winget
                            || prev.enable_msstore != parsed.enable_msstore
                            || prev.enable_scoop != parsed.enable_scoop
                            || prev.enable_chocolatey != parsed.enable_chocolatey
                            || prev.enable_github_releases != parsed.enable_github_releases
                            || prev.enable_npm != parsed.enable_npm
                            || prev.enable_pipx != parsed.enable_pipx
                            || prev.enable_uv_tool != parsed.enable_uv_tool
                            || prev.enable_dotnet_tools != parsed.enable_dotnet_tools
                            || prev.enable_cargo != parsed.enable_cargo
                            || prev.enable_psgallery != parsed.enable_psgallery
                            || prev.enable_bun != parsed.enable_bun
                            || prev.enable_pip != parsed.enable_pip
                            || prev.enable_vcpkg != parsed.enable_vcpkg
                            || prev.check_edge_updates != parsed.check_edge_updates;
                        let mut parsed = parsed;
                        let mut skipped_sensitive = Vec::new();
                        if parsed.enable_install_hooks != prev.enable_install_hooks
                            || parsed.pre_install_hook != prev.pre_install_hook
                            || parsed.post_install_hook != prev.post_install_hook
                        {
                            parsed.enable_install_hooks = prev.enable_install_hooks;
                            parsed.pre_install_hook = prev.pre_install_hook.clone();
                            parsed.post_install_hook = prev.post_install_hook.clone();
                            skipped_sensitive.push("install hooks");
                        }
                        if parsed.tool_custom_paths != prev.tool_custom_paths {
                            parsed.tool_custom_paths = prev.tool_custom_paths.clone();
                            skipped_sensitive.push("custom tool paths");
                        }
                        if parsed.proxy_url != prev.proxy_url {
                            parsed.proxy_url = prev.proxy_url.clone();
                            skipped_sensitive.push("proxy URL");
                        }
                        if parsed.catalog_manifest_url != prev.catalog_manifest_url {
                            parsed.catalog_manifest_url = prev.catalog_manifest_url.clone();
                            skipped_sensitive.push("catalog feed URL");
                        }
                        app.state.settings = parsed;
                        app.state.sidebar_collapsed = app.state.settings.sidebar_collapsed;
                        app.state.settings_recovery_warning = None;
                        app.state.save_settings();
                        app.apply_current_theme(Some(win), cx);
                        app.state.refresh_guard_status();
                        app.sync_tray_status();
                        let fname = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("settings.toml")
                            .to_string();
                        let backup_note = safety_backup
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .and_then(|n| n.to_str())
                            .map(|n| format!(" (previous settings backed up to {n})"))
                            .unwrap_or_default();
                        let security_note = if skipped_sensitive.is_empty() {
                            String::new()
                        } else {
                            format!(
                                " Skipped sensitive fields for safety: {}. Review and reconfigure them manually if intended.",
                                skipped_sensitive.join(", ")
                            )
                        };
                        let msg = format!(
                            "Imported app settings from {fname}{backup_note}.{security_note}"
                        );
                        app.log_audit(
                            AuditCategory::Settings,
                            if skipped_sensitive.is_empty() {
                                AuditLevel::Success
                            } else {
                                AuditLevel::Warning
                            },
                            "App Settings Imported",
                            Some(&fname),
                            &msg,
                        );
                        app.set_status_banner(msg.clone(), cx);
                        app.push_toast(
                            Some(if skipped_sensitive.is_empty() {
                                "Settings Imported"
                            } else {
                                "Settings Imported (Sensitive Fields Skipped)"
                            }),
                            msg,
                            Some(if skipped_sensitive.is_empty() {
                                ToastLevel::Success
                            } else {
                                ToastLevel::Warning
                            }),
                            cx,
                        );
                        if sources_changed {
                            app.refresh_installed_inventory(true, cx);
                        }
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            Some("Invalid Settings File"),
                            format!("Could not parse .toml settings: {err}"),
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
}

/// Resolves an `altair://` deeplink `id` (slug or provider package ID) against `apps`.
/// Exact slug / provider matches take priority over Scoop unprefixed basename fallback.
pub(crate) fn find_deeplink_catalog_slug(
    apps: &[CatalogApp],
    id: &str,
    source: Option<&str>,
) -> Option<String> {
    let needle = id.trim();
    if needle.is_empty() {
        return None;
    }

    // 1. Exact slug match (case-insensitive)
    if let Some(app) = apps.iter().find(|a| a.slug.eq_ignore_ascii_case(needle)) {
        return Some(app.slug.clone());
    }

    // 2. Source-preferred exact package ID match
    let src_match = |app: &CatalogApp, src: &str| -> bool {
        match src {
            "winget" => app
                .sources
                .winget
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case(needle)),
            "scoop" => app.sources.scoop.as_deref().is_some_and(|v| {
                v.eq_ignore_ascii_case(needle)
                    || v.rsplit('/')
                        .next()
                        .is_some_and(|b| b.eq_ignore_ascii_case(needle))
            }),
            "choco" | "chocolatey" => app
                .sources
                .choco
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case(needle)),
            "github" => app
                .sources
                .github_repo
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case(needle)),
            _ => false,
        }
    };

    if let Some(src) = source
        && let Some(app) = apps.iter().find(|a| src_match(a, src))
    {
        return Some(app.slug.clone());
    }

    // 3. Any provider exact ID match
    if let Some(app) = apps.iter().find(|a| {
        src_match(a, "winget")
            || src_match(a, "scoop")
            || src_match(a, "choco")
            || src_match(a, "github")
    }) {
        return Some(app.slug.clone());
    }

    // 4. Exact human-readable app name match (case-insensitive)
    apps.iter()
        .find(|a| a.name.eq_ignore_ascii_case(needle))
        .map(|a| a.slug.clone())
}

#[cfg(test)]
mod deeplink_tests {
    use super::find_deeplink_catalog_slug;
    use altair_core::{CatalogApp, PackageSources};

    fn sample_app(slug: &str, sources: PackageSources) -> CatalogApp {
        CatalogApp {
            slug: slug.to_string(),
            name: slug.to_string(),
            publisher: "Test".to_string(),
            summary: "Test app".to_string(),
            description: String::new(),
            categories: Vec::new(),
            tags: Vec::new(),
            badges: Vec::new(),
            license: "MIT".to_string(),
            homepage: "https://example.com".to_string(),
            repository: None,
            version: "1.0.0".to_string(),
            size_mb: Some(10.0),
            installer_type: "exe".to_string(),
            self_updating: false,
            no_admin_required: true,
            is_curated: true,
            popularity_score: 50,
            updated_at: None,
            sources,
            media: Default::default(),
        }
    }

    #[test]
    fn resolves_slug_winget_and_scoop_deeplinks() {
        let apps = vec![
            sample_app(
                "powertoys",
                PackageSources {
                    winget: Some("Microsoft.PowerToys".to_string()),
                    scoop: Some("extras/powertoys".to_string()),
                    ..Default::default()
                },
            ),
            sample_app(
                "cherrystudio",
                PackageSources {
                    winget: Some("kangfenmao.CherryStudio".to_string()),
                    github_repo: Some("CherryHQ/cherry-studio".to_string()),
                    ..Default::default()
                },
            ),
        ];

        assert_eq!(
            find_deeplink_catalog_slug(&apps, "powertoys", None).as_deref(),
            Some("powertoys")
        );
        assert_eq!(
            find_deeplink_catalog_slug(&apps, "Microsoft.PowerToys", Some("winget")).as_deref(),
            Some("powertoys")
        );
        assert_eq!(
            find_deeplink_catalog_slug(&apps, "extras/powertoys", Some("scoop")).as_deref(),
            Some("powertoys")
        );
        assert_eq!(
            find_deeplink_catalog_slug(&apps, "CherryHQ/cherry-studio", Some("github")).as_deref(),
            Some("cherrystudio")
        );
        assert_eq!(
            find_deeplink_catalog_slug(&apps, "CherryStudio", None).as_deref(),
            Some("cherrystudio")
        );
        assert_eq!(
            find_deeplink_catalog_slug(&apps, "nonexistent.app", Some("winget")),
            None
        );
    }
}
