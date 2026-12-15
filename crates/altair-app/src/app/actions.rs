use super::*;

impl AltairApp {
    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.state.sidebar_collapsed = !self.state.sidebar_collapsed;
        self.state.settings.sidebar_collapsed = self.state.sidebar_collapsed;
        self.state.save_settings();
        cx.notify();
    }

    pub fn navigate(&mut self, next: Screen, cx: &mut Context<Self>) {
        if matches!(next, Screen::About)
            && self.state.about_changelog_expanded
            && self.state.remote_changelog.is_none()
        {
            self.refresh_remote_changelog(cx);
        }
        if matches!(next, Screen::Queue) && self.state.settings.always_show_queue_terminal {
            self.state.terminal_drawer_open = true;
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

    fn apply_current_theme(&self, window: Option<&mut Window>, cx: &mut App) {
        let def = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        apply_theme(&def, &self.state.settings, window, cx);
    }

    pub fn select_theme(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let def = find_theme(&self.state.themes, name).clone();
        self.state.settings.theme_name = def.name.clone();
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
        self.state.settings.backdrop = mode;
        self.apply_current_theme(Some(window), cx);
        self.state.save_settings();
        self.audit_setting_change("Window Backdrop", &format!("{mode:?}"));
        cx.notify();
    }

    pub fn set_sync_windows_accent(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.settings.sync_windows_accent = enabled;
        if enabled {
            self.state.settings.custom_accent_hex = None;
        }
        self.apply_current_theme(Some(window), cx);
        self.state.save_settings();
        self.audit_setting_change(
            "Sync Windows Accent",
            if enabled { "Enabled" } else { "Disabled" },
        );
        cx.notify();
    }

    pub fn set_custom_accent(
        &mut self,
        hex: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match hex {
            Some(raw) => {
                if let Some(norm) = normalize_hex_color(&raw) {
                    self.state.settings.custom_accent_hex = Some(norm.clone());
                    self.state.settings.sync_windows_accent = false;
                    self.accent_hex_input.update(cx, |input, cx| {
                        input.set_value(norm, window, cx);
                    });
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
                self.state.settings.custom_accent_hex = None;
                self.accent_hex_input.update(cx, |input, cx| {
                    input.set_value(String::new(), window, cx);
                });
            }
        }
        self.apply_current_theme(Some(window), cx);
        self.state.save_settings();
        let accent_lbl = self
            .state
            .settings
            .custom_accent_hex
            .clone()
            .unwrap_or_else(|| "Theme Default".to_string());
        self.audit_setting_change("Accent Color", &accent_lbl);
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
                        let dest_name =
                            format!("{}.toml", altair_core::sanitize_pack_slug(&parsed.name));
                        let dest = app.state.paths.themes_dir().join(dest_name);
                        if let Err(err) = std::fs::write(&dest, &raw) {
                            app.push_toast(
                                None,
                                format!("Failed to save theme: {err}"),
                                Some(ToastLevel::Error),
                                cx,
                            );
                            return;
                        }
                        app.state.themes =
                            crate::theme_loader::load_all_themes(&app.state.paths.themes_dir());
                        app.select_theme(&parsed.name, win, cx);
                        app.push_toast(
                            None,
                            format!("Imported and activated theme '{}'", parsed.name),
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
        self.state.sync_installed_flags();
        self.state.save_settings();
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
            self.set_status_banner(
                format!(
                    "Skipped {label} v{version}. Restore anytime from Ignored / Skipped in Updates or Settings."
                ),
                cx,
            );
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
            self.set_status_banner(format!("Restored v{version} updates for {label}."), cx);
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
            self.set_status_banner(
                format!(
                    "Ignored updates for {label}. Restore anytime from Updates, Library → Ignored, or Settings."
                ),
                cx,
            );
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
            self.set_status_banner(format!("Restored updates for {label}."), cx);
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
        self.set_status_banner(
            format!("Restored updates for {count} ignored/skipped item(s)."),
            cx,
        );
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
        let (audit_label, source_name) = match source {
            PackageSourceKind::Winget => {
                if self.state.settings.enable_winget == enabled {
                    return;
                }
                self.state.settings.enable_winget = enabled;
                ("Source: WinGet", "WinGet")
            }
            PackageSourceKind::Scoop => {
                if self.state.settings.enable_scoop == enabled {
                    return;
                }
                self.state.settings.enable_scoop = enabled;
                ("Source: Scoop", "Scoop")
            }
            PackageSourceKind::Chocolatey => {
                if self.state.settings.enable_chocolatey == enabled {
                    return;
                }
                self.state.settings.enable_chocolatey = enabled;
                ("Source: Chocolatey", "Chocolatey")
            }
            PackageSourceKind::GitHub => {
                if self.state.settings.enable_github_releases == enabled {
                    return;
                }
                self.state.settings.enable_github_releases = enabled;
                ("Source: GitHub Releases", "GitHub Releases")
            }
            PackageSourceKind::Unknown => return,
        };

        self.state.save_settings();
        self.audit_setting_change(audit_label, if enabled { "Enabled" } else { "Disabled" });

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
                self.state.updates.retain(|u| u.source != source);
                self.state.installed.retain(|inst| inst.source != source);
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

    fn default_pack_dialog_dir(&self) -> std::path::PathBuf {
        std::env::var_os("USERPROFILE")
            .map(std::path::PathBuf::from)
            .map(|p| {
                let dl = p.join("Downloads");
                if dl.is_dir() { dl } else { p }
            })
            .unwrap_or_else(|| self.state.paths.packs_dir())
    }

    pub fn open_new_pack_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.pack_builder_open = true;
        self.state.pack_draft_id = None;
        self.state.pack_draft_apps.clear();
        self.state.pack_builder_query.clear();
        self.pack_name_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.pack_desc_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.pack_search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn edit_custom_pack(&mut self, pack_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pack) = self
            .state
            .custom_packs
            .iter()
            .find(|p| p.file_slug() == pack_id)
            .cloned()
        else {
            return;
        };
        self.state.pack_builder_open = true;
        self.state.pack_draft_id = Some(pack.file_slug());
        self.state.pack_draft_apps = pack.apps;
        self.state.pack_builder_query.clear();
        let name = pack.meta.name;
        let desc = pack.meta.description.unwrap_or_default();
        self.pack_name_input
            .update(cx, |input, cx| input.set_value(name, window, cx));
        self.pack_desc_input
            .update(cx, |input, cx| input.set_value(desc, window, cx));
        self.pack_search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn add_app_to_pack_draft(&mut self, entry: BundleAppEntry, cx: &mut Context<Self>) {
        if !self
            .state
            .pack_draft_apps
            .iter()
            .any(|a| a.package_id.eq_ignore_ascii_case(&entry.package_id))
        {
            self.state.pack_draft_apps.push(entry);
            cx.notify();
        }
    }

    pub fn remove_app_from_pack_draft(&mut self, package_id: &str, cx: &mut Context<Self>) {
        self.state
            .pack_draft_apps
            .retain(|a| !a.package_id.eq_ignore_ascii_case(package_id));
        cx.notify();
    }

    pub fn add_winget_id_to_pack_draft(&mut self, raw_id: &str, cx: &mut Context<Self>) {
        let trimmed = raw_id.trim();
        if trimmed.is_empty() {
            return;
        }
        let name = self
            .state
            .curated_apps
            .iter()
            .find(|a| {
                a.sources
                    .winget
                    .as_deref()
                    .is_some_and(|id| id.eq_ignore_ascii_case(trimmed))
            })
            .map(|a| a.name.clone())
            .unwrap_or_else(|| trimmed.to_string());
        self.add_app_to_pack_draft(
            BundleAppEntry {
                name,
                slug: None,
                source: PackageSourceKind::Winget,
                package_id: trimmed.to_string(),
                version: None,
                pinned: false,
                custom_args: None,
            },
            cx,
        );
    }

    pub fn save_pack_draft(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AltairBundle> {
        let raw_name = self.pack_name_input.read(cx).value().trim().to_string();
        let name = if raw_name.is_empty() {
            "My Custom Pack".to_string()
        } else {
            raw_name
        };
        if self.state.pack_draft_apps.is_empty() {
            self.push_toast(
                None,
                "Add at least one app before saving your pack.",
                Some(ToastLevel::Warning),
                cx,
            );
            return None;
        }
        let desc = self.pack_desc_input.read(cx).value().trim().to_string();
        let pack = AltairBundle::new_custom_pack(
            name,
            (!desc.is_empty()).then_some(desc),
            self.state.pack_draft_id.clone(),
            self.state.pack_draft_apps.clone(),
        );
        match save_custom_pack(&self.state.paths.packs_dir(), &pack) {
            Ok(_) => {
                self.state.custom_packs = load_custom_packs(&self.state.paths.packs_dir());
                self.state.pack_builder_open = false;
                self.state.pack_draft_id = None;
                self.push_toast(
                    None,
                    format!(
                        "Saved custom pack '{}' ({} apps).",
                        pack.meta.name,
                        pack.apps.len()
                    ),
                    Some(ToastLevel::Success),
                    cx,
                );
                cx.notify();
                Some(pack)
            }
            Err(err) => {
                self.push_toast(
                    None,
                    format!("Failed to save custom pack: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
                None
            }
        }
    }

    pub fn delete_custom_pack_by_id(
        &mut self,
        pack_id: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = delete_custom_pack(&self.state.paths.packs_dir(), pack_id) {
            self.push_toast(
                None,
                format!("Failed to delete pack: {err}"),
                Some(ToastLevel::Error),
                cx,
            );
            return;
        }
        self.state.custom_packs = load_custom_packs(&self.state.paths.packs_dir());
        self.push_toast(None, "Removed custom pack.", Some(ToastLevel::Success), cx);
        cx.notify();
    }

    pub fn download_pack_file(
        &mut self,
        pack: AltairBundle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial_dir = self.default_pack_dialog_dir();
        let suggested = format!("{}.toml", pack.file_slug());
        let rx = cx.prompt_for_new_path(&initial_dir, Some(&suggested));
        cx.spawn_in(window, async move |this, window| {
            let mut path = rx.await.ok()?.ok()??;
            if path.extension().is_none() {
                path.set_extension("toml");
            }
            match pack.save_to_file(&path) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let _ = this.update_in(window, |app, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path_str.clone()));
                        app.push_toast(
                            None,
                            format!(
                                "Saved '{}' ({} apps) to {path_str}",
                                pack.meta.name,
                                pack.apps.len()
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
                            format!("Failed to save pack file: {err}"),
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

    pub fn import_pack_file(
        &mut self,
        auto_install: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select Bundle (.toml, UniGetUI .ubundle, .json)".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            match AltairBundle::load_from_file(&path) {
                Ok(mut bundle) => {
                    if bundle.meta.pack_id.is_none() {
                        bundle.meta.pack_id = Some(bundle.file_slug());
                    }
                    let _ = this.update_in(window, |app, win, cx| {
                        let _ = save_custom_pack(&app.state.paths.packs_dir(), &bundle);
                        app.state.custom_packs = load_custom_packs(&app.state.paths.packs_dir());
                        app.state.imported_pack_preview = Some(bundle.clone());
                        if auto_install {
                            app.install_bundle_apps(&bundle, false, win, cx);
                        } else {
                            app.push_toast(
                                None,
                                format!(
                                    "Imported '{}' ({} apps) — ready to install in one click.",
                                    bundle.meta.name,
                                    bundle.apps.len()
                                ),
                                Some(ToastLevel::Success),
                                cx,
                            );
                        }
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("Failed to import pack file: {err}"),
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

    pub fn install_bundle_apps(
        &mut self,
        bundle: &AltairBundle,
        include_installed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut items = Vec::new();
        for entry in &bundle.apps {
            let already_installed = self.state.installed.iter().any(|i| {
                i.effective_package_id()
                    .eq_ignore_ascii_case(&entry.package_id)
                    || i.id.eq_ignore_ascii_case(&entry.package_id)
            });
            if include_installed || !already_installed {
                let no_admin = entry
                    .slug
                    .as_deref()
                    .and_then(|s| self.resolve_catalog_app(s))
                    .is_some_and(|a| a.no_admin_required);
                items.push(PendingInstallItem {
                    app_slug: entry.slug.clone(),
                    app_name: entry.name.clone(),
                    package_id: entry.package_id.clone(),
                    source: entry.source,
                    no_admin_required: no_admin,
                    custom_args: entry.custom_args.clone(),
                    version: entry.version.clone(),
                });
            }
        }
        let queued = items.len();
        if queued == 0 {
            self.push_toast(
                None,
                format!("All apps in '{}' are already installed.", bundle.meta.name),
                Some(ToastLevel::Info),
                cx,
            );
        } else {
            self.enqueue_detected_installs(items, window, cx);
            self.push_toast(
                None,
                format!("Queued {queued} app(s) from '{}'.", bundle.meta.name),
                Some(ToastLevel::Info),
                cx,
            );
            self.navigate(Screen::Queue, cx);
        }
    }

    pub fn export_pc_bundle(
        &mut self,
        only_selected: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let apps: Vec<_> = if only_selected && !self.state.selected_library_ids.is_empty() {
            self.state
                .installed
                .iter()
                .filter(|a| {
                    let key = a.effective_package_id();
                    self.state.selected_library_ids.contains(key)
                })
                .cloned()
                .collect()
        } else {
            self.state.installed.clone()
        };
        let bundle = AltairBundle::from_installed("Altair PC Snapshot", &apps);
        let initial_dir = self.default_pack_dialog_dir();
        let rx = cx.prompt_for_new_path(&initial_dir, Some("altair-pc-snapshot.toml"));
        cx.spawn_in(window, async move |this, window| {
            let mut path = rx.await.ok()?.ok()??;
            if path.extension().is_none() {
                path.set_extension("toml");
            }
            match bundle.save_to_file(&path) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let _ = this.update_in(window, |app, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path_str.clone()));
                        app.push_toast(
                            None,
                            format!("Exported {} apps to {path_str}", bundle.apps.len()),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("Bundle export failed: {err}"),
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

    fn selected_or_all_installed_apps(&self, only_selected: bool) -> Vec<InstalledApp> {
        if only_selected && !self.state.selected_library_ids.is_empty() {
            self.state
                .installed
                .iter()
                .filter(|a| {
                    let key = a.effective_package_id();
                    self.state.selected_library_ids.contains(key)
                })
                .cloned()
                .collect()
        } else {
            self.state.installed.clone()
        }
    }

    pub fn export_winget_json(
        &mut self,
        only_selected: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let apps = self.selected_or_all_installed_apps(only_selected);
        match altair_pm::export_winget_import_json(&apps) {
            Ok(content) => self.prompt_and_write_text_export(
                "altair-winget-packages.json",
                "json",
                content,
                "WinGet JSON",
                window,
                cx,
            ),
            Err(err) => self.push_toast(
                None,
                format!("WinGet JSON export failed: {err}"),
                Some(ToastLevel::Error),
                cx,
            ),
        }
    }

    pub fn export_powershell_script(
        &mut self,
        only_selected: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let apps = self.selected_or_all_installed_apps(only_selected);
        let content = altair_pm::export_powershell_bootstrap("Altair Provisioning", &apps);
        self.prompt_and_write_text_export(
            "altair-bootstrap.ps1",
            "ps1",
            content,
            "PowerShell Script",
            window,
            cx,
        );
    }

    fn prompt_and_write_text_export(
        &self,
        default_name: &str,
        ext: &'static str,
        content: String,
        label: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial_dir = self.default_pack_dialog_dir();
        let rx = cx.prompt_for_new_path(&initial_dir, Some(default_name));
        cx.spawn_in(window, async move |this, window| {
            let mut path = rx.await.ok()?.ok()??;
            if path.extension().is_none() {
                path.set_extension(ext);
            }
            match std::fs::write(&path, &content) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let _ = this.update_in(window, |app, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path_str.clone()));
                        app.push_toast(
                            None,
                            format!("Exported {label} to {path_str}"),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("{label} export failed: {err}"),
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

    pub fn ignore_selected_library(&mut self, cx: &mut Context<Self>) {
        let selected_keys: Vec<String> = self.state.selected_library_ids.iter().cloned().collect();
        if selected_keys.is_empty() {
            return;
        }
        let mut added = 0usize;
        for key in &selected_keys {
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
        self.state.selected_library_ids.clear();
        self.state.sync_installed_flags();
        self.state.save_settings();
        self.sync_tray_status();
        self.set_status_banner(
            format!("Ignored updates for {added} selected package(s). Restore anytime in Library → Ignored or Updates."),
            cx,
        );
        self.log_audit(
            AuditCategory::Packages,
            AuditLevel::Warning,
            "Bulk Ignored Packages",
            None,
            &format!("Ignored {added} package(s) from Library"),
        );
        cx.notify();
    }

    pub fn refresh_startup_apps(&mut self, cx: &mut Context<Self>) {
        self.state.startup_apps = altair_pm::list_startup_apps();
        self.set_status_banner(
            format!(
                "Found {} Windows startup entry(s).",
                self.state.startup_apps.len()
            ),
            cx,
        );
        cx.notify();
    }

    pub fn toggle_startup_entry(
        &mut self,
        entry: StartupAppEntry,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let name = entry.name.clone();
        match altair_pm::set_startup_app_enabled(&entry, enabled) {
            Ok(()) => {
                if let Some(item) = self
                    .state
                    .startup_apps
                    .iter_mut()
                    .find(|e| e.id == entry.id)
                {
                    item.enabled = enabled;
                }
                let state_lbl = if enabled { "Enabled" } else { "Disabled" };
                self.set_status_banner(format!("{state_lbl} startup entry '{name}'."), cx);
                self.log_audit(
                    AuditCategory::System,
                    AuditLevel::Info,
                    &format!("Startup Entry {state_lbl}"),
                    Some(&name),
                    entry.location.display_label(),
                );
            }
            Err(err) => {
                self.set_status_banner(format!("Could not update startup '{name}': {err}"), cx);
                self.log_audit(
                    AuditCategory::Errors,
                    AuditLevel::Error,
                    "Startup Toggle Failed",
                    Some(&name),
                    &err.to_string(),
                );
            }
        }
        cx.notify();
    }

    /// Probes whether the current executable directory is registered in Windows `PATH`.
    pub fn refresh_cli_path_status(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn_blocking(move || {
            let on_path = altair_pm::is_cli_in_user_path();
            let dir = altair_pm::current_exe_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let _ = tx.send((on_path, dir));
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Ok((on_path, dir)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.cli_on_windows_path = on_path;
                    app.state.cli_install_dir = dir;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Registers or unregisters Altair's executable folder in Windows User `PATH` (`HKCU\Environment\Path`).
    pub fn toggle_cli_windows_path(&mut self, cx: &mut Context<Self>) {
        let remove = self.state.cli_on_windows_path;
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn_blocking(move || {
            let result = if remove {
                altair_pm::unregister_cli_from_user_path().map(|()| false)
            } else {
                altair_pm::register_cli_in_user_path().map(|_| true)
            };
            let on_path = altair_pm::is_cli_in_user_path();
            let dir = altair_pm::current_exe_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let _ = tx.send((result, on_path, dir));
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Ok((result, on_path, dir)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.cli_on_windows_path = on_path;
                    app.state.cli_install_dir = dir.clone();
                    match result {
                        Ok(true) => {
                            app.push_toast(
                                None,
                                "Added Altair to Windows PATH — open a new terminal to run `altair check` or `altair ui`.",
                                Some(ToastLevel::Success),
                                cx,
                            );
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Info,
                                "Registered CLI in Windows PATH",
                                None,
                                &dir,
                            );
                        }
                        Ok(false) => {
                            app.push_toast(
                                None,
                                "Removed Altair CLI folder from Windows PATH.",
                                Some(ToastLevel::Info),
                                cx,
                            );
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Info,
                                "Removed CLI from Windows PATH",
                                None,
                                &dir,
                            );
                        }
                        Err(err) => {
                            app.push_toast(
                                None,
                                format!("Windows PATH update failed: {}", err.concise_summary()),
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

    pub fn relaunch_elevated(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        match altair_pm::relaunch_as_admin() {
            Ok(()) => self.quit_app(cx),
            Err(err) => self.push_toast(
                None,
                format!("Elevation failed: {err}"),
                Some(ToastLevel::Error),
                cx,
            ),
        }
    }

    pub fn launch_app_from_library(
        &mut self,
        install_location: Option<String>,
        app_name: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = altair_pm::launch_installed_app(install_location.as_deref(), &app_name) {
            self.push_toast(None, err.to_string(), Some(ToastLevel::Warning), cx);
        }
    }

    pub fn clear_app_cache(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let mut freed_bytes = 0u64;
        for dir in [
            self.state.paths.icons_cache_dir(),
            self.state.paths.cache_dir.clone(),
        ] {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        freed_bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
                        let _ = std::fs::remove_file(&p);
                    }
                }
            }
        }
        let shots_dir = self.state.paths.screenshots_cache_dir();
        freed_bytes += dir_size_bytes(&shots_dir);
        let _ = std::fs::remove_dir_all(&shots_dir);
        let _ = std::fs::create_dir_all(&shots_dir);

        self.state.icon_paths.clear();
        self.state.cached_screenshots.clear();
        let freed_mb = freed_bytes as f64 / (1024.0 * 1024.0);
        self.push_toast(
            None,
            format!("Cleared {freed_mb:.2} MB of cached files."),
            Some(ToastLevel::Success),
            cx,
        );
        cx.notify();
    }

    pub fn set_max_parallel_downloads(&mut self, count: u8, cx: &mut Context<Self>) {
        let clamped = count.clamp(1, 5);
        self.state.settings.max_parallel_downloads = clamped;
        self.state.download_semaphore = Arc::new(tokio::sync::Semaphore::new(clamped as usize));
        self.state.save_settings();
        cx.notify();
    }

    pub fn set_cache_limit_mb(&mut self, limit_mb: u32, cx: &mut Context<Self>) {
        self.state.settings.cache_limit_mb = limit_mb.clamp(64, 8192);
        self.state.save_settings();
        cx.notify();
    }

    pub fn apply_proxy_setting(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.proxy_url_input.read(cx).value().trim().to_string();
        self.state.settings.proxy_url = (!raw.is_empty()).then_some(raw.clone());
        self.state.http = crate::state::build_http_client(self.state.settings.proxy_url.as_deref());
        self.state.save_settings();
        self.push_toast(
            None,
            if raw.is_empty() {
                "Cleared HTTP proxy setting.".to_string()
            } else {
                format!("Configured HTTP proxy: {raw}")
            },
            Some(ToastLevel::Success),
            cx,
        );
        cx.notify();
    }

    pub fn save_install_hooks(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let pre = self.pre_hook_input.read(cx).value().trim().to_string();
        let post = self.post_hook_input.read(cx).value().trim().to_string();
        self.state.settings.pre_install_hook = (!pre.is_empty()).then_some(pre);
        self.state.settings.post_install_hook = (!post.is_empty()).then_some(post);
        self.state.save_settings();
        self.push_toast(
            None,
            "Saved pre/post-install hooks.",
            Some(ToastLevel::Success),
            cx,
        );
        cx.notify();
    }

    pub fn set_queue_paused(&mut self, paused: bool, cx: &mut Context<Self>) {
        self.state.queue_paused = paused;
        self.queue_paused_flag.store(paused, Ordering::Relaxed);
        self.sync_tray_status();
        cx.notify();
    }

    pub fn import_gist_bundle(
        &mut self,
        auto_install: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw_url = self.gist_url_input.read(cx).value().trim().to_string();
        if raw_url.is_empty() {
            self.push_toast(
                None,
                "Paste a GitHub Gist URL or raw .toml bundle URL.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        self.state.gist_loading = true;
        cx.notify();

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let result: anyhow::Result<AltairBundle> = async {
                let toml_text = if raw_url.contains("gist.github.com/") && !raw_url.contains("/raw")
                {
                    let gist_id = raw_url
                        .trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap_or("")
                        .trim();
                    if gist_id.is_empty() {
                        anyhow::bail!("Could not extract Gist ID from URL");
                    }
                    let api_url = format!("https://api.github.com/gists/{gist_id}");
                    let json: serde_json::Value = http
                        .get(&api_url)
                        .header("Accept", "application/vnd.github+json")
                        .send()
                        .await?
                        .error_for_status()?
                        .json()
                        .await?;
                    let files = json["files"]
                        .as_object()
                        .ok_or_else(|| anyhow::anyhow!("Gist contains no files"))?;
                    let chosen = files
                        .iter()
                        .find(|(name, _)| {
                            name.ends_with(".toml")
                                || name.ends_with(".ubundle")
                                || name.ends_with(".json")
                        })
                        .or_else(|| files.iter().next())
                        .ok_or_else(|| anyhow::anyhow!("Gist has no readable bundle files"))?
                        .1;
                    if let Some(content) = chosen["content"].as_str()
                        && !content.trim().is_empty()
                    {
                        content.to_string()
                    } else if let Some(raw_u) = chosen["raw_url"].as_str() {
                        http.get(raw_u)
                            .send()
                            .await?
                            .error_for_status()?
                            .text()
                            .await?
                    } else {
                        anyhow::bail!("Gist file content unavailable")
                    }
                } else {
                    http.get(&raw_url)
                        .send()
                        .await?
                        .error_for_status()?
                        .text()
                        .await?
                };
                AltairBundle::from_toml_or_json(None, &toml_text).map_err(Into::into)
            }
            .await;
            let _ = tx.send(result);
        });

        cx.spawn_in(window, async move |this, window| {
            if let Ok(res) = rx.await {
                let _ = this.update_in(window, |app, win, cx| {
                    app.state.gist_loading = false;
                    match res {
                        Ok(mut bundle) => {
                            if bundle.meta.pack_id.is_none() {
                                bundle.meta.pack_id = Some(bundle.file_slug());
                            }
                            let _ = save_custom_pack(&app.state.paths.packs_dir(), &bundle);
                            app.state.custom_packs =
                                load_custom_packs(&app.state.paths.packs_dir());
                            app.state.imported_pack_preview = Some(bundle.clone());
                            if auto_install {
                                app.install_bundle_apps(&bundle, false, win, cx);
                            } else {
                                app.push_toast(
                                    None,
                                    format!(
                                        "Loaded bundle '{}' ({} apps) from Gist/URL.",
                                        bundle.meta.name,
                                        bundle.apps.len()
                                    ),
                                    Some(ToastLevel::Success),
                                    cx,
                                );
                            }
                        }
                        Err(err) => {
                            app.push_toast(
                                None,
                                format!("Gist restore failed: {err}"),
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

    /// Captures the current window mode and non-minimized bounds into `settings.window_placement`.
    pub(super) fn capture_window_placement(&mut self, window: &Window) {
        if let Some(hwnd) = self.main_hwnd
            && !crate::tray::is_window_visible_and_not_iconic(hwnd)
        {
            return;
        }
        let wb = window.window_bounds();
        let (mode, b) = match wb {
            WindowBounds::Windowed(b) => (WindowModeState::Windowed, b),
            WindowBounds::Maximized(b) => (WindowModeState::Maximized, b),
            WindowBounds::Fullscreen(b) => (WindowModeState::Fullscreen, b),
        };
        let width = f32::from(b.size.width);
        let height = f32::from(b.size.height);
        if width < 600.0 || height < 400.0 {
            return;
        }
        let prev = self.state.settings.window_placement;
        let next = match mode {
            WindowModeState::Windowed => WindowPlacementState {
                mode,
                x: f32::from(b.origin.x),
                y: f32::from(b.origin.y),
                width,
                height,
            },
            // Keep last known normal restore rect when Maximized/Fullscreen.
            WindowModeState::Maximized | WindowModeState::Fullscreen => {
                if let Some(old) = prev {
                    WindowPlacementState { mode, ..old }
                } else {
                    WindowPlacementState {
                        mode,
                        x: f32::from(b.origin.x),
                        y: f32::from(b.origin.y),
                        width,
                        height,
                    }
                }
            }
        };
        self.state.settings.window_placement = Some(next);
    }

    pub(super) fn on_window_bounds_changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.capture_window_placement(window);
        self.bounds_save_seq = self.bounds_save_seq.wrapping_add(1);
        let seq = self.bounds_save_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            let _ = this.update(cx, |app, _cx| {
                if app.bounds_save_seq == seq {
                    app.state.save_settings();
                }
            });
        })
        .detach();
    }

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
                }
                self.state.release_notes.remove(slug);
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
                for inst in &mut self.state.installed {
                    if (inst
                        .effective_package_id()
                        .eq_ignore_ascii_case(&target_key)
                        || inst.id.eq_ignore_ascii_case(&target_key))
                        && inst.source == PackageSourceKind::Unknown
                    {
                        inst.available_version = None;
                    }
                }
                self.state.updates.retain(|u| {
                    !(u.source == PackageSourceKind::GitHub
                        && (u.package_id.eq_ignore_ascii_case(&target_key)
                            || u.package_id
                                .eq_ignore_ascii_case(&raw_val.clone().unwrap_or_default())))
                });
                self.state.github_repo_statuses.remove(&target_key);
                self.state.release_notes.remove(slug);
                self.state.release_sha256.remove(slug);
                self.state.refresh_discover_cache();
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
        let keep_pinned_for_retry = !self.state.failed_tasks().is_empty()
            && !altair_pm::is_running_elevated()
            && (msg.contains("failed") || msg.contains("1603") || msg.contains("Admin"));
        let duration = if keep_pinned_for_retry {
            None
        } else {
            self.state.settings.sanitized_status_banner_duration()
        };
        let id = self.state.next_banner_id;
        self.state.next_banner_id += 1;
        self.state.status_banner = Some(StatusBannerState::new(
            id,
            msg,
            duration,
            std::time::Instant::now(),
        ));
        if duration.is_some() {
            self.ensure_banner_timer(cx);
        }
        cx.notify();
    }

    pub fn dismiss_status_banner(&mut self, cx: &mut Context<Self>) {
        self.state.status_banner = None;
        cx.notify();
    }

    pub fn set_status_banner_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if let Some(banner) = self.state.status_banner.as_mut() {
            banner.set_hovered(hovered, std::time::Instant::now());
            cx.notify();
        }
    }

    fn ensure_banner_timer(&mut self, cx: &mut Context<Self>) {
        if self.banner_timer_running
            || self
                .state
                .status_banner
                .as_ref()
                .and_then(|b| b.duration_secs)
                .is_none()
        {
            return;
        }
        self.banner_timer_running = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let keep_going = this
                    .update(cx, |app, cx| {
                        let now = std::time::Instant::now();
                        let Some(banner) = app.state.status_banner.as_ref() else {
                            app.banner_timer_running = false;
                            return false;
                        };
                        if banner.duration_secs.is_none() {
                            app.banner_timer_running = false;
                            return false;
                        }
                        if banner.is_expired(now) {
                            app.state.status_banner = None;
                            app.banner_timer_running = false;
                            cx.notify();
                            return false;
                        }
                        if !banner.hovered {
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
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
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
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
        let mut changed = 0usize;
        let mut failed = 0usize;
        for entry in targets {
            match altair_pm::set_startup_app_enabled(&entry, enabled) {
                Ok(()) => {
                    if let Some(item) = self
                        .state
                        .startup_apps
                        .iter_mut()
                        .find(|e| e.id == entry.id)
                    {
                        item.enabled = enabled;
                    }
                    changed += 1;
                }
                Err(_) => {
                    failed += 1;
                }
            }
        }
        self.state.selected_startup_ids.clear();
        let state_lbl = if enabled { "Enabled" } else { "Disabled" };
        self.set_status_banner(
            if failed == 0 {
                format!("{state_lbl} {changed} selected startup entry(s).")
            } else {
                format!("{state_lbl} {changed} startup entry(s); {failed} failed (try Admin).")
            },
            cx,
        );
        self.log_audit(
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
    }
}
