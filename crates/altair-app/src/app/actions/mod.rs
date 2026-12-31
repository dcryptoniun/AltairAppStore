use super::*;

mod audit_extras;
mod cleaner;
mod contributors;
mod debloater;
mod external_releases;
mod favorites_hooks;
mod footprint;
mod navigation_settings;
pub(in crate::app) use navigation_settings::find_deeplink_catalog_slug;
mod packs_bundles;
mod storage;
mod uninstaller;

impl AltairApp {
    pub fn refresh_startup_apps(&mut self, cx: &mut Context<Self>) {
        self.refresh_startup_apps_with_mode(false, cx);
    }

    pub fn refresh_startup_apps_quiet(&mut self, cx: &mut Context<Self>) {
        self.refresh_startup_apps_with_mode(true, cx);
    }

    pub(in crate::app) fn refresh_startup_apps_with_mode(
        &mut self,
        quiet: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.loading_startup_apps {
            return;
        }
        self.state.loading_startup_apps = true;
        cx.notify();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let entries = tokio::task::spawn_blocking(altair_pm::list_startup_apps)
                .await
                .unwrap_or_default();
            let _ = tx.send(entries);
        });
        cx.spawn(async move |this, cx| {
            let entries = rx.await.unwrap_or_default();
            let _ = this.update(cx, |app, cx| {
                let count = entries.len();
                app.state.startup_apps = entries;
                app.state.loading_startup_apps = false;
                if !quiet {
                    app.set_status_banner(format!("Found {count} Windows startup entry(s)."), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_pin_startup_entry(&mut self, id: String, cx: &mut Context<Self>) {
        let now_pinned = if let Some(pos) = self
            .state
            .settings
            .pinned_startup_ids
            .iter()
            .position(|p| p == &id)
        {
            self.state.settings.pinned_startup_ids.remove(pos);
            false
        } else {
            self.state.settings.pinned_startup_ids.push(id.clone());
            true
        };
        let label = self
            .state
            .startup_apps
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.name.clone())
            .unwrap_or(id);
        self.state.save_settings();
        self.push_toast(
            None,
            if now_pinned {
                format!("Pinned startup entry '{label}'.")
            } else {
                format!("Unpinned startup entry '{label}'.")
            },
            Some(ToastLevel::Info),
            cx,
        );
        cx.notify();
    }

    pub fn open_startup_target_location(
        &mut self,
        entry: &StartupAppEntry,
        cx: &mut Context<Self>,
    ) {
        let candidate = entry
            .target_path
            .as_deref()
            .map(std::path::PathBuf::from)
            .filter(|p| p.exists())
            .or_else(|| {
                let detail = std::path::PathBuf::from(&entry.location_detail);
                detail.exists().then_some(detail)
            });
        if let Some(path) = candidate {
            let folder = if path.is_file() {
                path.parent().unwrap_or(&path).to_path_buf()
            } else {
                path
            };
            if let Err(err) = std::process::Command::new("explorer.exe")
                .arg(&folder)
                .spawn()
            {
                self.push_toast(
                    Some("Startup"),
                    format!("Could not open folder: {err}"),
                    Some(ToastLevel::Warning),
                    cx,
                );
            }
        } else {
            self.push_toast(
                Some("Startup"),
                "Target path is virtual or missing on disk.",
                Some(ToastLevel::Info),
                cx,
            );
        }
    }

    pub fn toggle_startup_entry(
        &mut self,
        entry: StartupAppEntry,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let name = entry.name.clone();
        let entry_id = entry.id.clone();
        let loc_lbl = entry.location.display_label().to_string();
        let needs_elev = entry.requires_admin() && !altair_pm::is_running_elevated();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = if needs_elev {
                let spec = ElevatedStartupSpec {
                    location: entry.location,
                    name: entry.name.clone(),
                    command: entry.command.clone(),
                    location_detail: entry.location_detail.clone(),
                    op: ElevatedStartupOp::SetEnabled,
                    enabled,
                };
                let mut outcomes = altair_pm::run_elevated_startup_ops(vec![spec]).await;
                outcomes
                    .pop()
                    .map(|(_, r)| r)
                    .unwrap_or_else(|| Err(anyhow::anyhow!("Elevation did not complete")))
            } else {
                tokio::task::spawn_blocking(move || {
                    altair_pm::set_startup_app_enabled(&entry, enabled)
                })
                .await
                .unwrap_or_else(|e| Err(anyhow::anyhow!("{e}")))
            };
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(()) => {
                        if let Some(item) =
                            app.state.startup_apps.iter_mut().find(|e| e.id == entry_id)
                        {
                            item.enabled = enabled;
                        }
                        let state_lbl = if enabled { "Enabled" } else { "Disabled" };
                        app.set_status_banner(format!("{state_lbl} startup entry '{name}'."), cx);
                        app.log_audit(
                            AuditCategory::System,
                            AuditLevel::Info,
                            &format!("Startup Entry {state_lbl}"),
                            Some(&name),
                            &loc_lbl,
                        );
                    }
                    Err(err) => {
                        app.set_status_banner(
                            format!("Could not update startup '{name}': {err}"),
                            cx,
                        );
                        app.log_audit(
                            AuditCategory::Errors,
                            AuditLevel::Error,
                            "Startup Toggle Failed",
                            Some(&name),
                            &err.to_string(),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn request_delete_startup_entry(&mut self, entry: StartupAppEntry, cx: &mut Context<Self>) {
        if !entry.can_delete() {
            self.push_toast(
                Some("Protected Startup Entry"),
                "Windows system tasks and Microsoft Store (MSIX) entries cannot be deleted here.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        self.state.confirm_delete_startup = Some(entry);
        cx.notify();
    }

    pub fn confirm_delete_startup_entry(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.state.confirm_delete_startup.take() else {
            return;
        };
        let name = entry.name.clone();
        let entry_id = entry.id.clone();
        let loc_lbl = entry.location.display_label().to_string();
        let needs_elev = entry.requires_admin() && !altair_pm::is_running_elevated();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = if needs_elev {
                let spec = ElevatedStartupSpec {
                    location: entry.location,
                    name: entry.name.clone(),
                    command: entry.command.clone(),
                    location_detail: entry.location_detail.clone(),
                    op: ElevatedStartupOp::Delete,
                    enabled: false,
                };
                let mut outcomes = altair_pm::run_elevated_startup_ops(vec![spec]).await;
                outcomes
                    .pop()
                    .map(|(_, r)| r)
                    .unwrap_or_else(|| Err(anyhow::anyhow!("Elevation did not complete")))
            } else {
                tokio::task::spawn_blocking(move || altair_pm::delete_startup_app_entry(&entry))
                    .await
                    .unwrap_or_else(|e| Err(anyhow::anyhow!("{e}")))
            };
            let _ = tx.send(res);
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(()) => {
                        app.state.startup_apps.retain(|e| e.id != entry_id);
                        app.state.selected_startup_ids.remove(&entry_id);
                        app.state
                            .settings
                            .pinned_startup_ids
                            .retain(|p| p != &entry_id);
                        app.state.save_settings();
                        app.set_status_banner(format!("Removed startup entry '{name}'."), cx);
                        app.log_audit(
                            AuditCategory::System,
                            AuditLevel::Info,
                            "Startup Entry Removed",
                            Some(&name),
                            &loc_lbl,
                        );
                    }
                    Err(err) => {
                        app.set_status_banner(
                            format!("Could not remove startup '{name}': {err}"),
                            cx,
                        );
                        app.log_audit(
                            AuditCategory::Errors,
                            AuditLevel::Error,
                            "Startup Delete Failed",
                            Some(&name),
                            &err.to_string(),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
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
        self.state.failed_icon_slugs.clear();
        self.state.cached_screenshots.clear();
        self.state.cache_usage_bytes = Some(0);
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
        self.state.queue_gate.set_limit(clamped);
        self.state.save_settings();
        let msg = format!("Parallel queue limit set to {clamped} concurrent operation(s).");
        self.push_toast(None, msg, Some(ToastLevel::Info), cx);
        cx.notify();
    }

    pub fn set_cache_limit_mb(&mut self, limit_mb: u32, cx: &mut Context<Self>) {
        self.state.settings.cache_limit_mb = limit_mb.clamp(64, 8192);
        self.state.save_settings();
        cx.notify();
    }

    pub fn apply_proxy_setting(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.proxy_url_input.read(cx).value().trim().to_string();
        if !raw.is_empty() && reqwest::Proxy::all(&raw).is_err() {
            self.push_toast(
                Some("Invalid Proxy URL"),
                format!("Could not parse proxy URL '{raw}'. Expected http://, https://, or socks5:// URL."),
                Some(ToastLevel::Error),
                cx,
            );
            cx.notify();
            return;
        }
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
        if !paused {
            self.state.queue_gate.wake_waiters();
        }
        self.sync_tray_status();
        let msg = if paused {
            "Activity Queue paused — queued items will wait until resumed."
        } else {
            "Activity Queue resumed."
        };
        self.set_status_banner(msg, cx);
        self.push_toast(None, msg, Some(ToastLevel::Info), cx);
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
                    let parsed_gist_url = reqwest::Url::parse(raw_url.trim())
                        .map_err(|_| anyhow::anyhow!("Invalid Gist URL"))?;
                    if parsed_gist_url.scheme() != "https"
                        || !parsed_gist_url
                            .host_str()
                            .is_some_and(|h| h.eq_ignore_ascii_case("gist.github.com"))
                    {
                        anyhow::bail!("Gist URL must use https://gist.github.com/");
                    }
                    let gist_id = parsed_gist_url
                        .path_segments()
                        .and_then(|mut segs| segs.rfind(|s| !s.is_empty()))
                        .unwrap_or("")
                        .trim();
                    if gist_id.is_empty()
                        || gist_id.len() > 64
                        || !gist_id.chars().all(|c| c.is_ascii_alphanumeric())
                    {
                        anyhow::bail!("Could not extract a valid Gist ID from URL");
                    }
                    let api_url = format!("https://api.github.com/gists/{gist_id}");
                    let gh_cfg = altair_pm::GitHubClientConfig::from_saved_credentials();
                    let resp = altair_pm::apply_github_auth_headers(http.get(&api_url), &gh_cfg)
                        .send()
                        .await?;
                    altair_pm::record_github_headers_from_response(resp.headers(), &gh_cfg);
                    let api_text = crate::app::sync_tasks::read_bounded_text(
                        resp.error_for_status()?,
                        2 * 1024 * 1024,
                    )
                    .await
                    .ok_or_else(|| anyhow::anyhow!("Gist API response exceeded size limit"))?;
                    let json: serde_json::Value = serde_json::from_str(&api_text)?;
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
                        let safe_raw = crate::media::validate_remote_fetch_url(raw_u, false)
                            .ok_or_else(|| anyhow::anyhow!("Blocked unsafe Gist raw_url"))?;
                        let r = http.get(safe_raw).send().await?.error_for_status()?;
                        crate::app::sync_tasks::read_bounded_text(r, 2 * 1024 * 1024)
                            .await
                            .ok_or_else(|| anyhow::anyhow!("Gist bundle exceeded 2 MiB limit"))?
                    } else {
                        anyhow::bail!("Gist file content unavailable")
                    }
                } else {
                    let safe_url = crate::media::validate_remote_fetch_url(&raw_url, false)
                        .ok_or_else(|| anyhow::anyhow!("Blocked unsafe or non-HTTPS bundle URL"))?;
                    let r = http.get(safe_url).send().await?.error_for_status()?;
                    crate::app::sync_tasks::read_bounded_text(r, 2 * 1024 * 1024)
                        .await
                        .ok_or_else(|| anyhow::anyhow!("Bundle download exceeded 2 MiB limit"))?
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
    pub(in crate::app) fn capture_window_placement(&mut self, window: &Window) {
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

    pub(in crate::app) fn on_window_bounds_changed(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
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
}
