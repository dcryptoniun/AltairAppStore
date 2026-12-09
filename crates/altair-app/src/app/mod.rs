mod chrome;

use crate::components::{altair_logo, animate_enter, animate_fade, dev_build_badge};
use crate::media::{
    cache_files_need_refresh, dir_size_bytes, extract_screenshot_urls, validate_image_bytes,
};
use crate::notifications::NotificationTarget;
use crate::state::{
    AltairState, InstallerHostChange, MediaSource, Screen, SelfUpdateStatus, ShortcutAction,
    StatusBannerState, prune_expired_queue_tasks, winget_hit_to_catalog_app,
};
use crate::theme_loader::{apply_theme, find_theme};
use crate::toasts::{
    ToastLevel, dismiss_toast_item, infer_toast_level, prune_expired_toasts, push_toast_item,
    render_toast_overlay,
};
use crate::tray::{TrayBadgeStatus, TrayController, TrayEvent};
use crate::views;
use altair_catalog::SyncOutcome;
use altair_core::{
    AltairBundle, AltairThemeDef, AuditCategory, AuditLevel, AuditLogEntry, BackdropMode,
    BundleAppEntry, CatalogApp, InstallScope, InstalledApp, KeyboardShortcuts, MAX_AUDIT_ENTRIES,
    NotificationPlacement, PackageSourceKind, QueueTask, QueueTaskKind, QueueTaskStatus,
    SearchBarWidth, SelfUpdateMode, UpdateMode, WindowModeState, WindowPlacementState,
    append_audit_entry, build_channel_label, clear_audit_log, delete_custom_pack,
    format_audit_export_text, is_debug_build, load_custom_packs, normalize_hex_color,
    save_custom_pack,
};
use altair_pm::{
    ChocoProvider, ElevatedBatchEvent, ElevatedCommandSpec, InstallRequest, PackageManagerKind,
    PackageProvider, ProgressEvent, ScoopProvider, SelfUpdateRelease, StartupAppEntry,
    WingetProvider, concise_error,
};
use chrono::{Local, Utc};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarItem, SidebarMenuItem,
    SidebarToggleButton,
};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, TitleBar, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

/// Root GPUI view for Altair App Store.
pub struct AltairApp {
    pub state: AltairState,
    pub search_input: Entity<InputState>,
    pub palette_input: Entity<InputState>,
    pub palette_query: String,
    pub pack_name_input: Entity<InputState>,
    pub pack_desc_input: Entity<InputState>,
    pub pack_search_input: Entity<InputState>,
    pub gist_url_input: Entity<InputState>,
    pub detail_location_input: Entity<InputState>,
    pub detail_override_input: Entity<InputState>,
    pub proxy_url_input: Entity<InputState>,
    pub pre_hook_input: Entity<InputState>,
    pub post_hook_input: Entity<InputState>,
    pub accent_hex_input: Entity<InputState>,
    pub catalog_url_input: Entity<InputState>,
    pub audit_search_input: Entity<InputState>,
    queue_paused_flag: Arc<AtomicBool>,
    cancel_flags: HashMap<u64, Arc<AtomicBool>>,
    window_handle: AnyWindowHandle,
    main_hwnd: Option<isize>,
    tray: TrayController,
    quitting: bool,
    toast_timer_running: bool,
    banner_timer_running: bool,
    queue_cleanup_timer_running: bool,
    bounds_save_seq: u64,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl AltairApp {
    pub fn new(
        window: &mut Window,
        start_minimized: bool,
        initial_target: Option<NotificationTarget>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut state = AltairState::bootstrap().expect("Failed to initialize Altair state");
        match initial_target {
            Some(NotificationTarget::Updates) => state.screen = Screen::Updates,
            Some(NotificationTarget::Queue) => state.screen = Screen::Queue,
            Some(NotificationTarget::Home) | None => {}
        }

        if start_minimized && let Some(wp) = state.settings.window_placement {
            match wp.mode {
                WindowModeState::Maximized => window.zoom_window(),
                WindowModeState::Fullscreen => window.toggle_fullscreen(),
                WindowModeState::Windowed => {}
            }
        }

        let theme = find_theme(&state.themes, &state.settings.theme_name).clone();
        apply_theme(&theme, &state.settings, Some(window), cx);

        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Search apps, WinGet IDs, or press Ctrl+K...")
        });
        let palette_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Jump to any app, screen, or action...")
        });
        let pack_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("My Custom Pack (e.g., Fresh Windows Setup)")
        });
        let pack_desc_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Optional short description for this pack...")
        });
        let pack_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search curated/installed apps or enter exact WinGet ID...")
        });
        let gist_url_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Paste GitHub Gist URL or raw .toml bundle URL...")
        });
        let detail_location_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Optional custom install directory (--location)")
        });
        let detail_override_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Optional installer flags (--override)")
        });
        let init_proxy = state.settings.proxy_url.clone().unwrap_or_default();
        let init_pre = state.settings.pre_install_hook.clone().unwrap_or_default();
        let init_post = state.settings.post_install_hook.clone().unwrap_or_default();
        let init_accent = state.settings.custom_accent_hex.clone().unwrap_or_default();
        let init_catalog_url = state
            .settings
            .catalog_manifest_url
            .clone()
            .unwrap_or_default();
        let proxy_url_input = cx.new(|cx| {
            let mut st =
                InputState::new(window, cx).placeholder("http://127.0.0.1:8080 or socks5://...");
            if !init_proxy.is_empty() {
                st.set_value(init_proxy, window, cx);
            }
            st
        });
        let pre_hook_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx)
                .placeholder("Optional PowerShell pre-install command...");
            if !init_pre.is_empty() {
                st.set_value(init_pre, window, cx);
            }
            st
        });
        let post_hook_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx)
                .placeholder("Optional PowerShell post-install command...");
            if !init_post.is_empty() {
                st.set_value(init_post, window, cx);
            }
            st
        });
        let accent_hex_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("#6366F1");
            if !init_accent.is_empty() {
                st.set_value(init_accent, window, cx);
            }
            st
        });
        let catalog_url_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx)
                .placeholder(altair_catalog::DEFAULT_CATALOG_MANIFEST_URL);
            if !init_catalog_url.is_empty() {
                st.set_value(init_catalog_url, window, cx);
            }
            st
        });
        let audit_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Filter logs by app, action, or detail...")
        });

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe_in(
            &audit_search_input,
            window,
            |this, state_entity, event, _, cx| {
                if let InputEvent::Change = event {
                    this.state.audit_search = state_entity.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &search_input,
            window,
            |this, state_entity, event, _, cx| match event {
                InputEvent::Change => {
                    let q = state_entity.read(cx).value().to_string();
                    this.state.search_text = q.clone();
                    this.state.refresh_browse_results();
                    if !q.trim().is_empty() && this.state.screen == Screen::Discover {
                        this.state.previous_screen = this.state.screen.clone();
                        this.state.screen = Screen::Browse;
                    }
                    this.trigger_live_winget_search(&q, 350, cx);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let q = state_entity.read(cx).value().to_string();
                    this.state.search_text = q.clone();
                    this.state.refresh_browse_results();
                    if this.state.screen != Screen::Library {
                        this.navigate(Screen::Browse, cx);
                    }
                    this.trigger_live_winget_search(&q, 0, cx);
                    cx.notify();
                }
                _ => {}
            },
        ));

        subscriptions.push(cx.subscribe_in(
            &palette_input,
            window,
            |this, state_entity, event, _, cx| match event {
                InputEvent::Change => {
                    let q = state_entity.read(cx).value().to_string();
                    this.palette_query = q.clone();
                    this.trigger_live_winget_search(&q, 350, cx);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let q = state_entity.read(cx).value().trim().to_string();
                    if let Some(first) = this.state.matching_palette_apps(&q).first().copied() {
                        let slug = first.slug.clone();
                        this.state.command_palette_open = false;
                        this.open_app_detail(&slug, cx);
                    } else if q.len() >= 2 {
                        this.trigger_live_winget_search(&q, 0, cx);
                    }
                }
                _ => {}
            },
        ));

        subscriptions.push(cx.subscribe_in(
            &pack_search_input,
            window,
            |this, state_entity, event, _, cx| {
                if let InputEvent::Change = event {
                    this.state.pack_builder_query = state_entity.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));

        let (tray, mut tray_rx) = TrayController::spawn();
        let main_hwnd = crate::tray::hwnd_from_window(window);
        if let Err(err) = altair_pm::sync_launch_at_login(
            state.settings.launch_at_login,
            state.settings.start_minimized_to_tray,
        ) {
            tracing::warn!("Failed to sync Windows launch-at-login entry: {err}");
        }

        let close_entity = cx.entity().downgrade();
        let close_tray = tray.clone();
        window.on_window_should_close(cx, move |window, cx| {
            let hide = close_entity
                .update(cx, |app, _cx| {
                    app.capture_window_placement(window);
                    app.state.save_settings();
                    if app.quitting || !app.state.settings.minimize_to_tray_on_close {
                        false
                    } else {
                        if let Some(hwnd) = app.main_hwnd {
                            crate::tray::hide_main_window(hwnd);
                        } else {
                            window.minimize_window();
                        }
                        true
                    }
                })
                .unwrap_or(false);

            if hide {
                false
            } else {
                close_tray.shutdown();
                true
            }
        });

        subscriptions.push(cx.observe_window_bounds(window, |this, window, cx| {
            this.on_window_bounds_changed(window, cx);
        }));

        cx.spawn(async move |this, cx| {
            while let Some(ev) = tray_rx.recv().await {
                let _ = this.update(cx, |app, cx| match ev {
                    TrayEvent::ShowWindow => app.restore_from_tray(cx),
                    TrayEvent::OpenUpdates => {
                        app.restore_from_tray(cx);
                        app.navigate(Screen::Updates, cx);
                    }
                    TrayEvent::OpenQueue => {
                        app.restore_from_tray(cx);
                        app.navigate(Screen::Queue, cx);
                    }
                    TrayEvent::CheckUpdates => {
                        app.restore_from_tray(cx);
                        app.navigate(Screen::Updates, cx);
                        app.refresh_installed_inventory(true, cx);
                    }
                    TrayEvent::UpdateAll => {
                        app.restore_from_tray(cx);
                        app.navigate(Screen::Updates, cx);
                        app.enqueue_update_all_cx(cx);
                    }
                    TrayEvent::QuitApp => app.quit_app(cx),
                });
            }
        })
        .detach();

        let mut app = Self {
            state,
            search_input,
            palette_input,
            palette_query: String::new(),
            pack_name_input,
            pack_desc_input,
            pack_search_input,
            gist_url_input,
            detail_location_input,
            detail_override_input,
            proxy_url_input,
            pre_hook_input,
            post_hook_input,
            accent_hex_input,
            catalog_url_input,
            audit_search_input,
            queue_paused_flag: Arc::new(AtomicBool::new(false)),
            cancel_flags: HashMap::new(),
            window_handle: window.window_handle(),
            main_hwnd,
            tray,
            quitting: false,
            toast_timer_running: false,
            banner_timer_running: false,
            queue_cleanup_timer_running: false,
            bounds_save_seq: 0,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };

        app.log_audit(
            AuditCategory::System,
            AuditLevel::Info,
            "Session Started",
            Some(build_channel_label()),
            &format!(
                "Altair v{} launched ({})",
                env!("CARGO_PKG_VERSION"),
                if app.state.paths.is_portable {
                    "Portable"
                } else {
                    "Standard"
                }
            ),
        );
        // Kick off background WinGet inventory, icon caching, dependency probe & schedulers
        altair_pm::set_tool_custom_paths(app.state.settings.tool_custom_paths.clone());
        app.sync_tray_status();
        app.refresh_installed_inventory_with_options(false, true, cx);
        app.refresh_pm_dependencies(cx);
        app.refresh_cli_path_status(cx);
        if app.state.settings.auto_sync_remote_catalog {
            app.sync_remote_catalog_with_mode(true, cx);
        }
        if app.state.settings.auto_fetch_icons {
            app.prefetch_catalog_icons(cx);
        }
        if app.state.settings.self_update_mode != SelfUpdateMode::Manual {
            app.check_for_self_update(false, cx);
        }
        app.start_auto_update_scheduler(cx);
        app.start_queue_auto_clear_loop(cx);
        app
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.state.sidebar_collapsed = !self.state.sidebar_collapsed;
        self.state.settings.sidebar_collapsed = self.state.sidebar_collapsed;
        self.state.save_settings();
        cx.notify();
    }

    pub fn navigate(&mut self, next: Screen, cx: &mut Context<Self>) {
        if matches!(next, Screen::Changelog) && self.state.remote_changelog.is_none() {
            self.refresh_remote_changelog(cx);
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
        self.state.selected_install_version = None;
        if let Some(app) = self.state.resolve_catalog_app(slug) {
            if let Some(winget_id) = &app.sources.winget {
                self.fetch_package_versions(winget_id, cx);
            }
            if let Some(repo) = &app.sources.github_repo {
                self.fetch_release_notes_if_needed(&app.slug, repo, cx);
            }
            if self.state.settings.auto_fetch_screenshots {
                self.fetch_app_screenshots(&app, false, cx);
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

    pub fn check_remote_catalog_update(&mut self, cx: &mut Context<Self>) {
        self.sync_remote_catalog_with_mode(false, cx);
    }

    pub fn sync_remote_catalog_with_mode(&mut self, quiet: bool, cx: &mut Context<Self>) {
        if self.state.syncing_remote_catalog {
            return;
        }
        let custom_url = self.catalog_url_input.read(cx).value().trim().to_string();
        self.state.settings.catalog_manifest_url =
            (!custom_url.is_empty()).then_some(custom_url.clone());
        if !quiet {
            self.state.save_settings();
        }

        let feed_url = if custom_url.is_empty() {
            altair_catalog::DEFAULT_CATALOG_MANIFEST_URL.to_string()
        } else {
            custom_url
        };
        self.state.syncing_remote_catalog = true;
        cx.notify();

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let db_arc = self.state.db.clone();
        let db_path = self.state.paths.catalog_db_path();
        let current_ver = self.state.settings.synced_catalog_version.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let outcome = altair_catalog::sync_catalog_into_db(
                &http,
                &feed_url,
                current_ver.as_deref(),
                &db_arc,
                &db_path,
            )
            .await;
            let _ = tx.send(outcome);
        });

        let db_reload = self.state.db.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.syncing_remote_catalog = false;
                    match res {
                        Ok(SyncOutcome::UpToDate(v)) => {
                            if !quiet {
                                app.push_toast(
                                    Some("Catalog Sync"),
                                    format!("Catalog is already up to date (v{v})."),
                                    Some(ToastLevel::Success),
                                    cx,
                                );
                            }
                        }
                        Ok(SyncOutcome::NoRemoteFeed(_)) => {
                            if !quiet {
                                app.push_toast(
                                    Some("Catalog Sync"),
                                    format!(
                                        "Using built-in curated catalog ({} apps) — no remote feed published at URL yet.",
                                        app.state.curated_apps.len()
                                    ),
                                    Some(ToastLevel::Info),
                                    cx,
                                );
                            }
                        }
                        Ok(SyncOutcome::Updated { version, .. }) => {
                            app.state.settings.synced_catalog_version = Some(version.clone());
                            app.state.save_settings();
                            if let Ok(db) = db_reload.lock() {
                                if let Ok(apps) = db.query(&altair_core::CatalogQuery {
                                    limit: 500,
                                    ..Default::default()
                                }) {
                                    app.state.curated_apps = apps;
                                }
                                if let Ok(packs) = db.starter_packs() {
                                    app.state.starter_packs = packs;
                                }
                                if let Ok(counts) = db.category_counts() {
                                    app.state.category_counts = counts;
                                }
                                if let Ok(stats) = db.stats() {
                                    app.state.catalog_stats = stats;
                                }
                            }
                            app.state.refresh_browse_results();
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Success,
                                "Remote Catalog Synced",
                                Some(&version),
                                &format!("Synced external catalog feed v{version}"),
                            );
                            app.push_toast(
                                Some("Catalog Updated"),
                                format!("Synced remote catalog v{version} cleanly."),
                                Some(ToastLevel::Success),
                                cx,
                            );
                        }
                        Err(err) => {
                            if !quiet {
                                app.push_toast(
                                    Some("Catalog Sync Failed"),
                                    err.to_string(),
                                    Some(ToastLevel::Error),
                                    cx,
                                );
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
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

    pub fn preview_leftovers(&mut self, app_name: &str, publisher: &str, cx: &mut Context<Self>) {
        let name_owned = app_name.to_string();
        let pub_owned = publisher.to_string();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let entries = tokio::task::spawn_blocking(move || {
                altair_pm::scan_leftovers(&name_owned, &pub_owned)
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(entries);
        });
        let app_label = app_name.to_string();
        cx.spawn(async move |this, cx| {
            if let Ok(entries) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.cleanup_preview = Some((app_label, entries));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn delete_previewed_leftovers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((app_name, entries)) = self.state.cleanup_preview.take() else {
            return;
        };
        if entries.is_empty() {
            cx.notify();
            return;
        }
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let result = tokio::task::spawn_blocking(move || {
                let mut removed = 0usize;
                let mut remaining = Vec::new();
                let mut errors = Vec::new();
                for entry in entries {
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
                (removed, remaining, errors)
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(result);
        });

        let _ = window;
        cx.spawn(async move |this, cx| {
            if let Ok((removed, remaining, errors)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let msg = if errors.is_empty() {
                        format!("Removed {removed} leftover folder(s) for {app_name}.")
                    } else {
                        app.state.cleanup_preview = Some((app_name.clone(), remaining));
                        format!(
                            "Removed {removed} leftover folder(s) for {app_name}; {} could not be deleted (in use or needs Admin): {}",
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
                i.winget_id
                    .as_deref()
                    .is_some_and(|id| id.eq_ignore_ascii_case(&entry.package_id))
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
                    let key = a.winget_id.as_deref().unwrap_or(&a.id);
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
                    let key = a.winget_id.as_deref().unwrap_or(&a.id);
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

    /// Recomputes and publishes the dynamic colored badge dot + tooltip onto the System Tray icon.
    pub fn sync_tray_status(&self) {
        let active_queue = self
            .state
            .queue
            .iter()
            .filter(|t| t.status.is_active())
            .count();
        let failed_count = self.state.failed_tasks().len();
        let upd_count = self.state.actionable_updates().len();

        let status = if active_queue > 0 {
            TrayBadgeStatus::Updating {
                active: active_queue,
            }
        } else if self.state.queue_paused || !self.state.guard_status.is_clear() {
            TrayBadgeStatus::Paused
        } else if failed_count > 0 {
            TrayBadgeStatus::Error(failed_count)
        } else if upd_count > 0 {
            TrayBadgeStatus::UpdatesAvailable(upd_count)
        } else {
            TrayBadgeStatus::Idle
        };
        self.tray
            .set_status(status, self.state.settings.show_tray_status_badges);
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

    pub fn fetch_package_versions(&mut self, pkg_id: &str, cx: &mut Context<Self>) {
        if self.state.available_versions.contains_key(pkg_id)
            || self.state.loading_versions.as_deref() == Some(pkg_id)
        {
            return;
        }
        let id = pkg_id.to_string();
        self.state.loading_versions = Some(id.clone());
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let id_bg = id.clone();
        rt.spawn(async move {
            let winget = WingetProvider::new();
            let res = winget.list_versions(&id_bg).await;
            let show_sha = winget
                .fetch_show_info(&id_bg)
                .await
                .ok()
                .and_then(|txt| altair_pm::parse_winget_installer_sha256(&txt));
            let _ = tx.send((id_bg, res, show_sha));
        });
        cx.spawn(async move |this, cx| {
            if let Ok((pkg, res, show_sha)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_versions = None;
                    if let Ok(versions) = res {
                        app.state.available_versions.insert(pkg.clone(), versions);
                    }
                    if let Some(digest) = show_sha {
                        app.state
                            .release_sha256
                            .entry(pkg)
                            .or_insert((digest, "WinGet manifest".to_string()));
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn toggle_update_notes(&mut self, pkg_id: &str, cx: &mut Context<Self>) {
        if !self.state.expanded_update_notes.remove(pkg_id) {
            self.state.expanded_update_notes.insert(pkg_id.to_string());
            if !self.state.update_release_notes.contains_key(pkg_id) {
                self.fetch_update_notes(pkg_id, cx);
            }
        }
        cx.notify();
    }

    fn fetch_update_notes(&mut self, pkg_id: &str, cx: &mut Context<Self>) {
        let key = pkg_id.to_string();
        self.state.loading_update_notes = Some(key.clone());
        let github_repo = self
            .state
            .curated_apps
            .iter()
            .find(|a| {
                a.sources
                    .winget
                    .as_deref()
                    .is_some_and(|id| id.eq_ignore_ascii_case(&key))
            })
            .and_then(|a| a.sources.github_repo.clone());
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let pkg_bg = key.clone();

        rt.spawn(async move {
            let text = if let Some(repo) = github_repo
                && let Ok(rel) = altair_pm::fetch_latest_release(&http, &repo).await
            {
                let header = format!(
                    "{} ({})",
                    rel.name.unwrap_or_else(|| rel.tag_name.clone()),
                    rel.tag_name
                );
                let body = rel
                    .body
                    .unwrap_or_else(|| "No release notes text provided.".to_string());
                format!("{header}\n\n{body}")
            } else {
                match WingetProvider::new().fetch_show_info(&pkg_bg).await {
                    Ok(info) => info.lines().take(18).collect::<Vec<_>>().join("\n"),
                    Err(err) => format!("Could not load notes: {err}"),
                }
            };
            let _ = tx.send((pkg_bg, text));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((pkg, notes)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_update_notes = None;
                    app.state.update_release_notes.insert(pkg, notes);
                    cx.notify();
                });
            }
        })
        .detach();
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

    pub fn prefetch_catalog_icons(&mut self, cx: &mut Context<Self>) {
        if !self.state.settings.auto_fetch_icons {
            return;
        }
        let icons_dir = self.state.paths.icons_cache_dir();
        let max_bytes = u64::from(self.state.settings.cache_limit_mb.max(64)) * 1024 * 1024;
        let current_bytes = dir_size_bytes(&icons_dir);
        if current_bytes >= max_bytes {
            return;
        }

        let targets: Vec<(String, String)> = self
            .state
            .curated_apps
            .iter()
            .filter(|a| !self.state.icon_paths.contains_key(&a.slug))
            .filter_map(|app| {
                let url = app
                    .media
                    .icon
                    .clone()
                    .filter(|u| u.starts_with("http"))
                    .or_else(|| {
                        app.sources.github_repo.as_deref().and_then(|repo| {
                            repo.split('/')
                                .next()
                                .filter(|o| !o.is_empty())
                                .map(|owner| format!("https://github.com/{owner}.png?size=128"))
                        })
                    })
                    .or_else(|| {
                        reqwest::Url::parse(&app.homepage)
                            .ok()
                            .and_then(|u| u.host_str().map(str::to_string))
                            .map(|host| {
                                format!("https://www.google.com/s2/favicons?domain={host}&sz=128")
                            })
                    })?;
                Some((app.slug.clone(), url))
            })
            .take(40)
            .collect();

        if targets.is_empty() {
            return;
        }
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, mut rx) = mpsc::unbounded_channel::<(String, std::path::PathBuf)>();

        rt.spawn(async move {
            let _ = std::fs::create_dir_all(&icons_dir);
            let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
            let mut handles = Vec::with_capacity(targets.len());
            for (slug, url) in targets {
                let permit = sem.clone();
                let http = http.clone();
                let icons_dir = icons_dir.clone();
                let tx = tx.clone();
                handles.push(tokio::spawn(async move {
                    let Ok(_guard) = permit.acquire().await else {
                        return;
                    };
                    let Ok(resp) = http.get(&url).send().await else {
                        return;
                    };
                    if !resp.status().is_success() {
                        return;
                    }
                    let Ok(bytes) = resp.bytes().await else {
                        return;
                    };
                    // Validate PNG magic header before persisting for safe GPUI rendering.
                    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() <= 512 * 1024 {
                        let dest = icons_dir.join(format!("{slug}.png"));
                        if std::fs::write(&dest, &bytes).is_ok() {
                            let _ = tx.send((slug, dest));
                        }
                    }
                }));
            }
            for h in handles {
                let _ = h.await;
            }
        });

        cx.spawn(async move |this, cx| {
            while let Some(first) = rx.recv().await {
                let mut batch = vec![first];
                while let Ok(more) = rx.try_recv() {
                    batch.push(more);
                }
                let _ = this.update(cx, |app, cx| {
                    for (slug, path) in batch {
                        app.state.icon_paths.insert(slug, path);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Lazily fetches and caches app screenshots on demand when viewing App Detail.
    pub fn fetch_app_screenshots(
        &mut self,
        app: &CatalogApp,
        force_refresh: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.state.settings.auto_fetch_screenshots && !force_refresh {
            return;
        }
        if self.state.loading_screenshots.as_deref() == Some(&app.slug) {
            return;
        }
        const SCREENSHOT_MAX_AGE_SECS: u64 = 7 * 24 * 3600;
        if !force_refresh
            && let Some(existing) = self.state.cached_screenshots.get(&app.slug)
            && !cache_files_need_refresh(existing, SCREENSHOT_MAX_AGE_SECS)
        {
            return;
        }
        let shots_root = self.state.paths.screenshots_cache_dir();
        let max_bytes = u64::from(self.state.settings.cache_limit_mb.max(64)) * 1024 * 1024;
        if dir_size_bytes(&shots_root) >= max_bytes {
            return;
        }

        let slug = app.slug.clone();
        self.state.loading_screenshots = Some(slug.clone());
        let seeded_urls = app.media.screenshots.clone();
        let homepage = app.homepage.clone();
        let github_repo = app.sources.github_repo.clone();
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel::<(String, Vec<std::path::PathBuf>)>();

        rt.spawn(async move {
            let mut urls: Vec<String> = seeded_urls
                .into_iter()
                .filter(|u| u.starts_with("http"))
                .collect();

            if urls.is_empty()
                && let Some(repo) = github_repo.as_deref()
            {
                let api_url = format!("https://api.github.com/repos/{repo}/readme");
                if let Ok(resp) = http
                    .get(&api_url)
                    .header("Accept", "application/vnd.github.raw+json")
                    .send()
                    .await
                    && resp.status().is_success()
                    && let Ok(md) = resp.text().await
                {
                    let base = format!("https://raw.githubusercontent.com/{repo}/HEAD/");
                    urls.extend(extract_screenshot_urls(Some(&base), &md));
                }
                if urls.is_empty() {
                    urls.push(format!("https://opengraph.githubassets.com/1/{repo}"));
                }
            }

            if urls.is_empty()
                && homepage.starts_with("http")
                && let Ok(resp) = http.get(&homepage).send().await
                && resp.status().is_success()
                && let Ok(html) = resp.text().await
            {
                urls.extend(extract_screenshot_urls(Some(&homepage), &html));
            }

            let app_dir = shots_root.join(&slug);
            if force_refresh {
                let _ = std::fs::remove_dir_all(&app_dir);
            }
            let mut saved = Vec::new();
            for url in urls.into_iter().take(6) {
                if saved.len() >= 4 {
                    break;
                }
                let Ok(resp) = http.get(&url).send().await else {
                    continue;
                };
                if !resp.status().is_success() {
                    continue;
                }
                let Ok(bytes) = resp.bytes().await else {
                    continue;
                };
                if let Some(ext) = validate_image_bytes(&bytes) {
                    if std::fs::create_dir_all(&app_dir).is_err() {
                        break;
                    }
                    let dest = app_dir.join(format!("{}.{ext}", saved.len()));
                    if std::fs::write(&dest, &bytes).is_ok() {
                        saved.push(dest);
                    }
                }
            }
            let _ = tx.send((slug, saved));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((slug, paths)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    if app.state.loading_screenshots.as_deref() == Some(&slug) {
                        app.state.loading_screenshots = None;
                    }
                    if !paths.is_empty() {
                        app.state.cached_screenshots.insert(slug, paths);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Re-evaluates Windows Smart Guards and running processes asynchronously.
    pub fn recheck_guards_and_processes(&mut self, cx: &mut Context<Self>) {
        let rt = self.state.runtime.clone();
        let settings = self.state.settings.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                (
                    altair_pm::evaluate_guards(&settings),
                    altair_pm::running_process_names(),
                )
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok((guards, procs)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.guard_status = guards;
                    app.state.running_processes = procs;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn start_auto_update_scheduler(&self, cx: &mut Context<Self>) {
        let (tx, mut rx) = mpsc::unbounded_channel::<std::collections::HashSet<String>>();
        let rt = self.state.runtime.clone();

        // Background ticker refreshes running process snapshot every 60s and triggers scheduled checks.
        rt.spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(60));
            ticker.tick().await; // skip immediate tick since startup refresh runs right away
            loop {
                ticker.tick().await;
                let procs = tokio::task::spawn_blocking(altair_pm::running_process_names)
                    .await
                    .unwrap_or_default();
                if tx.send(procs).is_err() {
                    break;
                }
            }
        });

        cx.spawn(async move |this, cx| {
            while let Some(procs) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    app.state.running_processes = procs;
                    app.state.refresh_guard_status();

                    if app.state.settings.update_mode != UpdateMode::Manual
                        && let Some(interval_secs) =
                            app.state.settings.update_schedule.interval_secs()
                    {
                        let elapsed = app
                            .state
                            .last_auto_check_at
                            .map(|last| (Utc::now() - last).num_seconds().max(0) as u64)
                            .unwrap_or(interval_secs);
                        if elapsed >= interval_secs {
                            app.refresh_installed_inventory_with_options(false, true, cx);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn maybe_apply_auto_update_policy(&mut self, cx: &mut Context<Self>) {
        self.state.refresh_guard_status();
        let effective_mode = if self.state.settings.update_mode == UpdateMode::Manual {
            UpdateMode::Manual
        } else if self.state.settings.is_auto_update_enabled() {
            UpdateMode::SilentAuto
        } else {
            UpdateMode::Notify
        };
        if effective_mode == UpdateMode::Manual {
            return;
        }

        let pending = self.state.actionable_updates();
        if pending.is_empty() {
            return;
        }

        if !self.state.guard_status.is_clear() {
            let reason = self.state.guard_status.summary_reasons();
            self.set_status_banner(format!("Auto-updates paused by Smart Guard: {reason}"), cx);
            self.log_audit(
                AuditCategory::System,
                AuditLevel::Warning,
                "Auto-Update Paused",
                Some("Smart Guard"),
                &reason,
            );
            return;
        }

        match effective_mode {
            UpdateMode::Manual => {}
            UpdateMode::Notify => {
                let count = pending.len();
                self.notify_user_for(
                    "Updates Available",
                    &format!("{count} app update(s) ready in Updates."),
                    NotificationTarget::Updates,
                    cx,
                );
            }
            UpdateMode::SilentAuto => {
                let is_elevated = altair_pm::is_running_elevated();
                let auto_elevate = self.state.settings.auto_elevate_admin_packages;
                let mut to_queue = Vec::new();
                let mut elevated_batch: Vec<QueueTask> = Vec::new();
                let mut skipped_running = 0usize;
                let mut skipped_admin = 0usize;
                for app in pending {
                    if self.state.active_task_for_installed(app).is_some() {
                        continue;
                    }
                    let pkg_id = app.winget_id.clone().unwrap_or_else(|| app.id.clone());
                    let stopped_previously = self
                        .state
                        .queue
                        .iter()
                        .find(|t| {
                            t.kind == QueueTaskKind::Update
                                && t.package_id.eq_ignore_ascii_case(&pkg_id)
                        })
                        .is_some_and(|latest| {
                            matches!(
                                latest.status,
                                QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
                            )
                        });
                    if stopped_previously {
                        continue;
                    }
                    if self.state.is_installed_app_running(app) {
                        skipped_running += 1;
                        continue;
                    }
                    let prev_ver =
                        (!app.installed_version.is_empty()).then(|| app.installed_version.clone());
                    let needs_admin = !is_elevated
                        && app.likely_requires_admin()
                        && !matches!(app.source, PackageSourceKind::Scoop);
                    if needs_admin {
                        if auto_elevate {
                            elevated_batch.push(QueueTask {
                                id: 0,
                                app_slug: app.catalog_slug.clone(),
                                app_name: app.name.clone(),
                                package_id: pkg_id,
                                source: app.source,
                                kind: QueueTaskKind::Update,
                                status: QueueTaskStatus::Queued,
                                progress: 0.0,
                                speed_mbps: None,
                                logs: Vec::new(),
                                error: None,
                                previous_version: prev_ver,
                                created_at: Utc::now(),
                                finished_at: None,
                            });
                        } else {
                            skipped_admin += 1;
                        }
                        continue;
                    }
                    to_queue.push((
                        app.catalog_slug.clone(),
                        app.name.clone(),
                        pkg_id,
                        app.source,
                        prev_ver,
                        app.install_scope,
                    ));
                }
                let queued = to_queue.len() + elevated_batch.len();
                let admin_queued = elevated_batch.len();
                for (slug, name, pkg_id, src, prev_ver, detected_scope) in to_queue {
                    self.enqueue_package_op_with_options(
                        slug,
                        name,
                        pkg_id,
                        src,
                        QueueTaskKind::Update,
                        false,
                        PackageOpOptions {
                            previous_version: prev_ver,
                            scope_override: detected_scope,
                            ..Default::default()
                        },
                        cx,
                    );
                }
                if !elevated_batch.is_empty() {
                    self.enqueue_tasks_elevated_cx(elevated_batch, cx);
                }
                if queued > 0 || skipped_running > 0 || skipped_admin > 0 {
                    let mut parts = Vec::new();
                    if queued > 0 {
                        if admin_queued > 0 {
                            parts.push(format!(
                                "queued {queued} app(s) ({admin_queued} via Admin UAC)"
                            ));
                        } else {
                            parts.push(format!("queued {queued} app(s)"));
                        }
                    }
                    if skipped_running > 0 {
                        parts.push(format!("skipped {skipped_running} running"));
                    }
                    if skipped_admin > 0 {
                        parts.push(format!("skipped {skipped_admin} requiring Admin UAC"));
                    }
                    let msg = format!("Auto-update {}.", parts.join("; "));
                    self.set_status_banner(msg.clone(), cx);
                    self.log_audit(
                        AuditCategory::Packages,
                        AuditLevel::Info,
                        "Auto-Update Policy Run",
                        None,
                        &msg,
                    );
                    self.notify_user_for("Auto-Update", &msg, NotificationTarget::Updates, cx);
                }
            }
        }
    }

    /// Checks GitHub Releases for a newer Altair release and optionally auto-downloads it.
    pub fn check_for_self_update(&mut self, manual: bool, cx: &mut Context<Self>) {
        if matches!(
            self.state.self_update,
            SelfUpdateStatus::Checking | SelfUpdateStatus::Downloading { .. }
        ) {
            return;
        }
        self.state.self_update = SelfUpdateStatus::Checking;
        if self.state.remote_changelog.is_none() {
            self.refresh_remote_changelog(cx);
        }
        cx.notify();

        let http = self.state.http.clone();
        let is_portable = self.state.paths.is_portable;
        let current_ver = env!("CARGO_PKG_VERSION").to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();

        self.state.runtime.spawn(async move {
            let res = altair_pm::check_for_altair_update(&http, &current_ver, is_portable)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(Some(release)) => {
                        let skipped = !manual
                            && app.state.settings.skipped_self_version.as_deref()
                                == Some(release.version.as_str());
                        if skipped {
                            app.state.self_update = SelfUpdateStatus::UpToDate;
                        } else if app.state.settings.self_update_mode
                            == SelfUpdateMode::AutoDownloadPrompt
                        {
                            app.start_self_update_download(release, cx);
                            return;
                        } else {
                            let tag = release.tag_name.clone();
                            app.state.self_update = SelfUpdateStatus::Available(release);
                            app.notify_user(
                                "Altair Update Available",
                                &format!("Altair {tag} is available. Open Changelog to update."),
                                cx,
                            );
                        }
                    }
                    Ok(None) => {
                        app.state.self_update = SelfUpdateStatus::UpToDate;
                        if manual {
                            app.set_status_banner(
                                format!("Altair v{} is up to date.", env!("CARGO_PKG_VERSION")),
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        app.state.self_update = if manual {
                            SelfUpdateStatus::Failed(err.clone())
                        } else {
                            SelfUpdateStatus::Idle
                        };
                        if manual {
                            app.set_status_banner(format!("Self-update check failed: {err}"), cx);
                            app.log_audit(
                                AuditCategory::Errors,
                                AuditLevel::Error,
                                "Self-Update Check Failed",
                                None,
                                &err,
                            );
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Downloads and SHA-256 verifies an Altair release installer/binary into `self_update_dir`.
    pub fn start_self_update_download(
        &mut self,
        release: SelfUpdateRelease,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            self.state.self_update,
            SelfUpdateStatus::Downloading { .. } | SelfUpdateStatus::ReadyToInstall { .. }
        ) {
            return;
        }

        let rel_for_dl = release.clone();
        self.state.self_update = SelfUpdateStatus::Downloading {
            release: release.clone(),
            percent: 0.0,
        };
        cx.notify();

        let http = self.state.http.clone();
        let dest_dir = self.state.paths.self_update_dir();
        let (tx, mut rx) =
            mpsc::unbounded_channel::<Result<Result<std::path::PathBuf, String>, f32>>();

        self.state.runtime.spawn(async move {
            let (prog_tx, mut prog_rx) = mpsc::unbounded_channel::<f32>();
            let tx_prog = tx.clone();
            let fwd = tokio::spawn(async move {
                while let Some(pct) = prog_rx.recv().await {
                    if tx_prog.send(Err(pct)).is_err() {
                        break;
                    }
                }
            });
            let res =
                altair_pm::download_and_verify_self_update(&http, &rel_for_dl, &dest_dir, prog_tx)
                    .await
                    .map_err(|e| e.to_string());
            let _ = fwd.await;
            let _ = tx.send(Ok(res));
        });

        cx.spawn(async move |this, cx| {
            while let Some(msg) = rx.recv().await {
                let _ = this.update(cx, |app, cx| match msg {
                    Err(pct) => {
                        if let SelfUpdateStatus::Downloading { percent, .. } =
                            &mut app.state.self_update
                        {
                            *percent = pct;
                            cx.notify();
                        }
                    }
                    Ok(Ok(path)) => {
                        let tag = release.tag_name.clone();
                        app.state.self_update = SelfUpdateStatus::ReadyToInstall {
                            release: release.clone(),
                            downloaded_path: path,
                        };
                        app.notify_user(
                            "Altair Update Ready",
                            &format!("Altair {tag} is verified and ready to install & restart."),
                            cx,
                        );
                        cx.notify();
                    }
                    Ok(Err(err)) => {
                        app.state.self_update = SelfUpdateStatus::Failed(err.clone());
                        app.set_status_banner(format!("Self-update download failed: {err}"), cx);
                        app.log_audit(
                            AuditCategory::Errors,
                            AuditLevel::Error,
                            "Self-Update Download Failed",
                            None,
                            &err,
                        );
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Launches the downloaded self-update helper and quits Altair so the replacement succeeds.
    pub fn apply_self_update_and_restart(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let SelfUpdateStatus::ReadyToInstall {
            downloaded_path, ..
        } = &self.state.self_update
        else {
            return;
        };

        match altair_pm::install_downloaded_update_and_relaunch(
            downloaded_path,
            self.state.paths.is_portable,
        ) {
            Ok(()) => {
                self.quitting = true;
                cx.quit();
            }
            Err(err) => {
                let msg = format!("Could not launch updater: {err}");
                self.state.self_update = SelfUpdateStatus::Failed(msg.clone());
                self.push_toast(Some("Self-Update Error"), msg, Some(ToastLevel::Error), cx);
                cx.notify();
            }
        }
    }

    fn refresh_remote_changelog(&self, cx: &mut Context<Self>) {
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let res = http
                .get("https://raw.githubusercontent.com/dcryptoniun/AltairAppStore/main/CHANGELOG.md")
                .timeout(Duration::from_secs(10))
                .send()
                .await
                .ok();
            let text = match res {
                Some(r) if r.status().is_success() => r.text().await.ok(),
                _ => None,
            };
            let _ = tx.send(text);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(Some(md)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.remote_changelog = Some(md);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Captures the current window mode and non-minimized bounds into `settings.window_placement`.
    fn capture_window_placement(&mut self, window: &Window) {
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

    fn on_window_bounds_changed(&mut self, window: &Window, cx: &mut Context<Self>) {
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
            "Audit Logs Cleared",
            None,
            "User cleared prior audit log entries",
        );
        self.push_toast(
            None,
            "Audit log history cleared.",
            Some(ToastLevel::Info),
            cx,
        );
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

    /// Probes system availability of WinGet, Scoop, Chocolatey, and Git concurrently.
    pub fn refresh_pm_dependencies(&mut self, cx: &mut Context<Self>) {
        if self.state.checking_pm_deps {
            return;
        }
        altair_pm::set_tool_custom_paths(self.state.settings.tool_custom_paths.clone());
        self.state.checking_pm_deps = true;
        cx.notify();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let statuses = altair_pm::check_package_manager_dependencies().await;
            let _ = tx.send(statuses);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(statuses) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.checking_pm_deps = false;
                    app.state.pm_dependencies = statuses;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Installs or updates a system package manager dependency (`WinGet`, `Scoop`, `Chocolatey`, `Git`).
    pub fn install_or_update_pm_dependency(
        &mut self,
        kind: PackageManagerKind,
        is_update: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.installing_pm_dep.is_some() {
            return;
        }
        self.state.installing_pm_dep = Some(kind);
        let verb = if is_update { "Updating" } else { "Installing" };
        self.set_status_banner(format!("{verb} {}...", kind.display_name()), cx);

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = altair_pm::install_or_update_package_manager(kind, is_update, &http)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.installing_pm_dep = None;
                    match res {
                        Ok(msg) => {
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Success,
                                if is_update {
                                    "Updated Dependency"
                                } else {
                                    "Installed Dependency"
                                },
                                Some(kind.short_name()),
                                &msg,
                            );
                            app.set_status_banner(msg.clone(), cx);
                            app.push_toast(
                                Some("Package Manager"),
                                msg,
                                Some(ToastLevel::Success),
                                cx,
                            );
                            app.refresh_pm_dependencies(cx);
                            app.refresh_installed_inventory(false, cx);
                        }
                        Err(err) => {
                            let msg = format!(
                                "Failed to {} {}: {err}",
                                if is_update { "update" } else { "install" },
                                kind.display_name()
                            );
                            app.log_audit(
                                AuditCategory::Errors,
                                AuditLevel::Error,
                                "Dependency Setup Failed",
                                Some(kind.short_name()),
                                &err,
                            );
                            app.set_status_banner(msg.clone(), cx);
                            app.push_toast(
                                Some("Package Manager Error"),
                                msg,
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

    /// Prompts for a custom executable/script path for a package manager or tool dependency.
    pub fn browse_custom_tool_path(
        &mut self,
        kind: PackageManagerKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt = format!("Select executable or script for {}", kind.display_name());
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let clean = path.to_string_lossy().into_owned();
            let _ = this.update_in(window, |app, _, cx| {
                let target = match kind {
                    PackageManagerKind::Winget => &mut app.state.settings.tool_custom_paths.winget,
                    PackageManagerKind::PowerShell7 => {
                        &mut app.state.settings.tool_custom_paths.pwsh7
                    }
                    PackageManagerKind::Scoop => &mut app.state.settings.tool_custom_paths.scoop,
                    PackageManagerKind::Chocolatey => {
                        &mut app.state.settings.tool_custom_paths.chocolatey
                    }
                    PackageManagerKind::Git => &mut app.state.settings.tool_custom_paths.git,
                };
                *target = Some(clean.clone());
                altair_pm::set_tool_custom_paths(app.state.settings.tool_custom_paths.clone());
                app.state.save_settings();
                app.audit_setting_change(&format!("Custom Path: {}", kind.short_name()), &clean);
                app.push_toast(
                    None,
                    format!("Set custom {} path; re-probing...", kind.short_name()),
                    Some(ToastLevel::Success),
                    cx,
                );
                app.refresh_pm_dependencies(cx);
            });
            Some(())
        })
        .detach();
    }

    /// Clears any custom executable override for `kind` and falls back to automatic detection.
    pub fn clear_custom_tool_path(&mut self, kind: PackageManagerKind, cx: &mut Context<Self>) {
        let target = match kind {
            PackageManagerKind::Winget => &mut self.state.settings.tool_custom_paths.winget,
            PackageManagerKind::PowerShell7 => &mut self.state.settings.tool_custom_paths.pwsh7,
            PackageManagerKind::Scoop => &mut self.state.settings.tool_custom_paths.scoop,
            PackageManagerKind::Chocolatey => &mut self.state.settings.tool_custom_paths.chocolatey,
            PackageManagerKind::Git => &mut self.state.settings.tool_custom_paths.git,
        };
        *target = None;
        altair_pm::set_tool_custom_paths(self.state.settings.tool_custom_paths.clone());
        self.state.save_settings();
        self.audit_setting_change(
            &format!("Custom Path: {}", kind.short_name()),
            "Cleared (Auto)",
        );
        self.refresh_pm_dependencies(cx);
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

    /// Displays an in-app toast in Altair's jitter-free overlay and arms auto-dismiss timing.
    pub fn push_toast(
        &mut self,
        title: Option<&str>,
        message: impl Into<String>,
        level: Option<ToastLevel>,
        cx: &mut Context<Self>,
    ) {
        let msg = message.into();
        let resolved_level = level.unwrap_or_else(|| infer_toast_level(title, &msg));
        let dur = self.state.settings.sanitized_notification_duration();
        push_toast_item(
            &mut self.state.toasts,
            &mut self.state.next_toast_id,
            title.map(str::to_string),
            msg,
            resolved_level,
            dur,
            std::time::Instant::now(),
        );
        self.ensure_toast_timer(cx);
        cx.notify();
    }

    fn ensure_toast_timer(&mut self, cx: &mut Context<Self>) {
        if self.toast_timer_running || self.state.toasts.is_empty() {
            return;
        }
        self.toast_timer_running = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(450))
                    .await;
                let keep_going = this
                    .update(cx, |app, cx| {
                        let changed =
                            prune_expired_toasts(&mut app.state.toasts, std::time::Instant::now());
                        if changed {
                            cx.notify();
                        }
                        if app.state.toasts.is_empty() {
                            app.toast_timer_running = false;
                            false
                        } else {
                            true
                        }
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    /// Shows an in-app toast when Altair is open in the foreground, or a clickable Windows notification when in the background.
    pub fn notify_user(&mut self, title: &str, message: &str, cx: &mut Context<Self>) {
        self.notify_user_for(title, message, NotificationTarget::Home, cx);
    }

    /// Shows an in-app toast or a clickable Windows notification targeting a specific screen when activated.
    pub fn notify_user_for(
        &mut self,
        title: &str,
        message: &str,
        target: NotificationTarget,
        cx: &mut Context<Self>,
    ) {
        if !self.state.settings.toast_notifications {
            return;
        }
        let in_foreground = self
            .main_hwnd
            .map(crate::tray::is_window_open_and_foreground)
            .unwrap_or(false);
        if in_foreground {
            self.push_toast(Some(title), message, None, cx);
        } else if !crate::notifications::show_windows_toast_for(title, message, target) {
            self.tray.show_notification(title, message);
        }
    }

    /// Sends a sample notification immediately when testing notification settings or placement.
    pub fn send_test_notification(&mut self, cx: &mut Context<Self>) {
        let msg = format!(
            "Preview toast active at {}.",
            self.state.settings.notification_placement.display_label()
        );
        self.push_toast(
            Some("Altair App Store"),
            msg.clone(),
            Some(ToastLevel::Success),
            cx,
        );
        if !crate::notifications::show_windows_toast_for(
            "Altair App Store",
            &msg,
            NotificationTarget::Home,
        ) {
            self.tray.show_notification("Altair App Store", &msg);
        }
    }

    /// Hides the main window silently into the Windows System Tray while saving its placement.
    pub fn hide_to_tray(&mut self, window: &mut Window) {
        self.capture_window_placement(window);
        self.state.save_settings();
        if let Some(hwnd) = self.main_hwnd {
            crate::tray::hide_main_window(hwnd);
        } else {
            window.minimize_window();
        }
    }

    /// Restores and activates the main window from the Windows System Tray in its saved mode.
    pub fn restore_from_tray(&mut self, cx: &mut Context<Self>) {
        let saved_mode = self
            .state
            .settings
            .window_placement
            .map(|w| w.mode)
            .unwrap_or_default();
        if let Some(hwnd) = self.main_hwnd {
            crate::tray::restore_main_window(hwnd, saved_mode);
        }
        let _ = self.window_handle.update(cx, |_, window, _cx| {
            window.activate_window();
        });
        cx.notify();
    }

    /// Exits Altair cleanly after shutting down the system tray icon.
    pub fn quit_app(&mut self, cx: &mut Context<Self>) {
        self.quitting = true;
        self.tray.shutdown();
        cx.quit();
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

    pub fn enqueue_selected_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let targets: Vec<_> = self
            .state
            .installed
            .iter()
            .filter(|app| {
                let key = app.winget_id.as_deref().unwrap_or(&app.id);
                self.state.selected_library_ids.contains(key) && app.has_pending_update()
            })
            .map(|a| PendingUpgradeItem {
                app_slug: a.catalog_slug.clone(),
                app_name: a.name.clone(),
                package_id: a.winget_id.clone().unwrap_or_else(|| a.id.clone()),
                source: a.source,
                previous_version: (!a.installed_version.is_empty())
                    .then(|| a.installed_version.clone()),
            })
            .collect();
        let count = targets.len();
        if count > 0 {
            self.enqueue_detected_upgrades(targets, window, cx);
            self.push_toast(
                None,
                format!("Queued updates for {count} selected app(s)."),
                Some(ToastLevel::Info),
                cx,
            );
        }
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

    pub fn enqueue_selected_update_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let targets: Vec<_> = self
            .state
            .actionable_updates()
            .into_iter()
            .filter(|app| {
                let key = app.winget_id.as_deref().unwrap_or(&app.id);
                self.state.selected_update_ids.contains(key)
            })
            .map(|a| PendingUpgradeItem {
                app_slug: a.catalog_slug.clone(),
                app_name: a.name.clone(),
                package_id: a.winget_id.clone().unwrap_or_else(|| a.id.clone()),
                source: a.source,
                previous_version: (!a.installed_version.is_empty())
                    .then(|| a.installed_version.clone()),
            })
            .collect();
        let count = targets.len();
        if count > 0 {
            self.state.selected_update_ids.clear();
            self.enqueue_detected_upgrades(targets, window, cx);
            self.push_toast(
                None,
                format!("Queued updates for {count} selected app(s)."),
                Some(ToastLevel::Info),
                cx,
            );
            cx.notify();
        }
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

    pub fn refresh_installed_inventory(&mut self, manual: bool, cx: &mut Context<Self>) {
        self.refresh_installed_inventory_with_options(manual, false, cx);
    }

    pub fn refresh_installed_inventory_with_options(
        &mut self,
        manual: bool,
        allow_auto_policy: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.scanning_inventory {
            return;
        }
        self.state.scanning_inventory = true;
        cx.notify();

        let rt = self.state.runtime.clone();
        let curated = self.state.curated_apps.clone();
        let settings_snapshot = self.state.settings.clone();
        let use_winget = settings_snapshot.enable_winget;
        let use_scoop = settings_snapshot.enable_scoop;
        let use_choco = settings_snapshot.enable_chocolatey;
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let mut extra_installed = Vec::new();
            let mut all_upds = Vec::new();

            if use_winget {
                let wg = WingetProvider::new();
                if wg.is_available().await {
                    extra_installed.extend(wg.list_installed().await.unwrap_or_default());
                    all_upds.extend(wg.list_updates().await.unwrap_or_default());
                }
            }
            if use_scoop {
                let scoop = ScoopProvider::new();
                if scoop.is_available().await {
                    if manual {
                        let _ = ScoopProvider::refresh_buckets().await;
                    }
                    extra_installed.extend(scoop.list_installed().await.unwrap_or_default());
                    all_upds.extend(scoop.list_updates().await.unwrap_or_default());
                }
            }
            if use_choco {
                let choco = ChocoProvider::new();
                if choco.is_available().await {
                    extra_installed.extend(choco.list_installed().await.unwrap_or_default());
                    all_upds.extend(choco.list_updates().await.unwrap_or_default());
                }
            }

            let (reg, guards, procs) = tokio::task::spawn_blocking(move || {
                (
                    altair_pm::scan_registry_installed_apps(),
                    altair_pm::evaluate_guards(&settings_snapshot),
                    altair_pm::running_process_names(),
                )
            })
            .await
            .unwrap_or_default();
            let merged = altair_pm::merge_installed_inventory(
                extra_installed,
                all_upds.clone(),
                reg,
                &curated,
            );
            let _ = tx.send((merged, all_upds, guards, procs));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((merged, wg_upds, guards, procs)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.installed = merged;
                    app.state.updates = wg_upds;
                    app.state.guard_status = guards;
                    app.state.running_processes = procs;
                    app.state.sync_installed_flags();
                    app.state.scanning_inventory = false;
                    app.state.last_refresh_at = Some(Local::now().format("%H:%M:%S").to_string());
                    app.state.last_auto_check_at = Some(Utc::now());
                    let upd_count = app.state.actionable_updates().len();
                    app.sync_tray_status();
                    if manual {
                        app.state.checked_host_versions.clear();
                        app.set_status_banner(
                            format!(
                                "Refreshed inventory: {} installed apps, {} pending update(s).",
                                app.state.installed.len(),
                                upd_count
                            ),
                            cx,
                        );
                    }
                    app.check_pending_update_installer_hosts(cx);
                    if allow_auto_policy || app.state.settings.is_auto_update_enabled() {
                        app.state.auto_update_startup_done = true;
                        app.maybe_apply_auto_update_policy(cx);
                    }
                    cx.notify();
                });
            } else {
                let _ = this.update(cx, |app, cx| {
                    app.state.scanning_inventory = false;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Asynchronously verifies whether pending updates changed installer download hosts
    /// compared to the currently installed version (surfacing a non-blocking warning badge).
    fn check_pending_update_installer_hosts(&mut self, cx: &mut Context<Self>) {
        #[derive(Clone)]
        struct PendingHostProbe {
            pkg_lower: String,
            pkg_id: String,
            source: PackageSourceKind,
            installed_version: String,
            available_version: String,
        }

        let mut probes = Vec::new();
        let mut to_mark = Vec::new();
        let mut has_scoop_pending = false;
        for app in self.state.actionable_updates() {
            let Some(avail) = app.available_version.clone() else {
                continue;
            };
            let pkg_id = app.winget_id.clone().unwrap_or_else(|| app.id.clone());
            let pkg_lower = pkg_id.trim().to_ascii_lowercase();
            if pkg_lower.is_empty()
                || self.state.checked_host_versions.get(&pkg_lower) == Some(&avail)
            {
                continue;
            }
            to_mark.push((pkg_lower.clone(), avail.clone()));
            if app.source == PackageSourceKind::Scoop {
                has_scoop_pending = true;
            } else if app.source == PackageSourceKind::Winget {
                probes.push(PendingHostProbe {
                    pkg_lower,
                    pkg_id,
                    source: app.source,
                    installed_version: app.installed_version.clone(),
                    available_version: avail,
                });
            }
        }
        for (pkg_lower, avail) in to_mark {
            self.state.checked_host_versions.insert(pkg_lower, avail);
        }

        if !has_scoop_pending && probes.is_empty() {
            return;
        }

        let persisted_hosts = self.state.settings.installer_hosts.clone();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel::<(
            Vec<(String, InstallerHostChange)>,
            Vec<(String, String)>,
            Vec<(String, String)>,
        )>();

        rt.spawn(async move {
            let mut changes = Vec::new();
            let mut baseline_updates = Vec::new();
            let mut detected_new = Vec::new();

            if has_scoop_pending {
                for (id, old_host, new_host) in ScoopProvider::new().list_host_changes().await {
                    let key = id.trim().to_ascii_lowercase();
                    detected_new.push((key.clone(), new_host.clone()));
                    changes.push((key, InstallerHostChange { old_host, new_host }));
                }
            }

            if !probes.is_empty() {
                let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
                let mut tasks = Vec::with_capacity(probes.len());
                for probe in probes {
                    let permit_sem = sem.clone();
                    let persisted = persisted_hosts.get(&probe.pkg_lower).cloned();
                    tasks.push(tokio::spawn(async move {
                        let _permit = permit_sem.acquire_owned().await.ok()?;
                        if probe.source != PackageSourceKind::Winget {
                            return None;
                        }
                        let wg = WingetProvider::new();
                        let new_show = match wg
                            .fetch_show_info_version(&probe.pkg_id, Some(&probe.available_version))
                            .await
                        {
                            Ok(s) => s,
                            Err(_) => wg.fetch_show_info(&probe.pkg_id).await.ok()?,
                        };
                        let new_host = altair_pm::parse_winget_installer_url(&new_show)
                            .as_deref()
                            .and_then(altair_pm::extract_url_host)?;

                        let old_host = if let Some(cached) = persisted {
                            Some(cached)
                        } else if !probe.installed_version.is_empty() {
                            wg.fetch_show_info_version(
                                &probe.pkg_id,
                                Some(&probe.installed_version),
                            )
                            .await
                            .ok()
                            .and_then(|out| altair_pm::parse_winget_installer_url(&out))
                            .as_deref()
                            .and_then(altair_pm::extract_url_host)
                        } else {
                            None
                        };

                        let baseline = old_host
                            .as_ref()
                            .map(|h| (probe.pkg_lower.clone(), h.clone()));
                        let change = old_host
                            .filter(|old| !old.eq_ignore_ascii_case(&new_host))
                            .map(|old| {
                                (
                                    probe.pkg_lower.clone(),
                                    InstallerHostChange {
                                        old_host: old,
                                        new_host: new_host.clone(),
                                    },
                                )
                            });
                        Some((probe.pkg_lower, new_host, baseline, change))
                    }));
                }

                for handle in tasks {
                    if let Ok(Some((pkg_lower, new_host, baseline, change))) = handle.await {
                        detected_new.push((pkg_lower, new_host));
                        if let Some(b) = baseline {
                            baseline_updates.push(b);
                        }
                        if let Some(c) = change {
                            changes.push(c);
                        }
                    }
                }
            }

            let _ = tx.send((changes, baseline_updates, detected_new));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((changes, baselines, detected)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let mut dirty = false;
                    for (k, host) in baselines {
                        if let std::collections::btree_map::Entry::Vacant(entry) =
                            app.state.settings.installer_hosts.entry(k)
                        {
                            entry.insert(host);
                            dirty = true;
                        }
                    }
                    for (k, host) in detected {
                        app.state.detected_installer_hosts.insert(k, host);
                    }
                    for (k, chg) in changes {
                        app.state.installer_host_changes.insert(k, chg);
                    }
                    if dirty {
                        app.state.save_settings();
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn sync_winget_index(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.syncing_index {
            return;
        }
        self.state.syncing_index = true;
        cx.notify();

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let db = self.state.db.clone();
        let dest_db = self.state.paths.winget_index_db_path();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let result: anyhow::Result<usize> = async {
                let bytes = http
                    .get(altair_catalog::WINGET_SOURCE2_URL)
                    .send()
                    .await?
                    .error_for_status()?
                    .bytes()
                    .await?;
                let extracted = altair_catalog::extract_db_from_msix_bytes(&bytes, &dest_db)?;
                let packages = altair_catalog::parse_winget_sqlite(&extracted, None)?;
                let mut guard = db
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Catalog lock poisoned"))?;
                guard.upsert_winget_packages(&packages)
            }
            .await;
            let _ = tx.send(result);
        });

        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.syncing_index = false;
                    match res {
                        Ok(count) => {
                            if let Ok(guard) = app.state.db.lock()
                                && let Ok(stats) = guard.stats()
                            {
                                app.state.catalog_stats = stats;
                            }
                            app.state.browse_raw_sources = true;
                            app.state.refresh_browse_results();
                            let msg = format!("Imported {count} packages from WinGet source2.msix");
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Success,
                                "WinGet Index Synced",
                                Some("source2.msix"),
                                &msg,
                            );
                            app.set_status_banner(msg, cx);
                        }
                        Err(err) => {
                            let msg = format!("WinGet index sync failed: {err}");
                            app.log_audit(
                                AuditCategory::Errors,
                                AuditLevel::Error,
                                "WinGet Index Sync Failed",
                                Some("source2.msix"),
                                &err.to_string(),
                            );
                            app.set_status_banner(msg, cx);
                        }
                    }
                    cx.notify();
                });
                let _ = window_handle;
            }
        })
        .detach();
    }

    pub fn fetch_release_notes_if_needed(
        &mut self,
        slug: &str,
        repo: &str,
        cx: &mut Context<Self>,
    ) {
        if self.state.release_notes.contains_key(slug)
            || self.state.loading_release.as_deref() == Some(slug)
        {
            return;
        }
        self.state.loading_release = Some(slug.to_string());
        cx.notify();

        let slug_owned = slug.to_string();
        let repo_owned = repo.to_string();
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let res = altair_pm::fetch_latest_release(&http, &repo_owned).await;
            let sha = match &res {
                Ok(info) => {
                    if let Some(asset) = altair_pm::pick_windows_asset(info) {
                        altair_pm::resolve_release_asset_sha256(&http, info, asset).await
                    } else {
                        None
                    }
                }
                Err(_) => None,
            };
            let _ = tx.send((res, sha));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((res, sha)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_release = None;
                    if let Ok(info) = res {
                        app.state.release_notes.insert(slug_owned.clone(), info);
                    }
                    if let Some(pair) = sha {
                        app.state.release_sha256.insert(slug_owned, pair);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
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
    fn enqueue_detected_installs(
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

    /// Queries the live `winget` CLI catalog asynchronously with debouncing for arbitrary apps.
    pub fn trigger_live_winget_search(
        &mut self,
        query: &str,
        debounce_ms: u64,
        cx: &mut Context<Self>,
    ) {
        self.state.live_search_seq = self.state.live_search_seq.wrapping_add(1);
        let seq = self.state.live_search_seq;
        let trimmed = query.trim().to_string();

        if trimmed.len() < 2 || !self.state.settings.enable_winget {
            self.state.searching_winget = false;
            self.state.live_winget_query.clear();
            self.state.live_winget_results.clear();
            self.state.refresh_browse_results();
            return;
        }

        if self.state.live_winget_query.eq_ignore_ascii_case(&trimmed)
            && !self.state.live_winget_results.is_empty()
        {
            return;
        }

        self.state.searching_winget = true;
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            if debounce_ms > 0 {
                tokio::time::sleep(Duration::from_millis(debounce_ms)).await;
            }
            let hits = WingetProvider::new()
                .search_packages(&trimmed, 36)
                .await
                .unwrap_or_default();
            let _ = tx.send((trimmed, hits));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((searched_q, hits)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    if app.state.live_search_seq != seq {
                        return;
                    }
                    app.state.searching_winget = false;
                    app.state.live_winget_query = searched_q;
                    app.state.live_winget_results =
                        hits.into_iter().map(winget_hit_to_catalog_app).collect();
                    app.state.refresh_browse_results();
                    cx.notify();
                });
            }
        })
        .detach();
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

    pub fn enqueue_update_all(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.enqueue_update_all_cx(cx);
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
        let is_tech_mismatch = task.error.as_deref().is_some_and(|e| {
            e.to_ascii_lowercase()
                .contains("install technology is different")
        });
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

    fn enqueue_tasks_elevated_cx(&mut self, source_tasks: Vec<QueueTask>, cx: &mut Context<Self>) {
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
    fn enqueue_package_op_with_options(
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
                                                effective_interactive,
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
                tokio::task::spawn_blocking(move || altair_pm::scan_leftovers(&app_scan, &pub_scan))
                    .await
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            let _ = done_tx.send((res, leftovers));
        });

        cx.spawn(async move |this, cx| {
            let mut done_rx = Some(done_rx);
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

/// Target package entry passed to [`AltairApp::enqueue_detected_installs`].
struct PendingInstallItem {
    app_slug: Option<String>,
    app_name: String,
    package_id: String,
    source: PackageSourceKind,
    no_admin_required: bool,
    custom_args: Option<String>,
    version: Option<String>,
}

/// Target package entry passed to [`AltairApp::enqueue_detected_upgrades`].
struct PendingUpgradeItem {
    app_slug: Option<String>,
    app_name: String,
    package_id: String,
    source: PackageSourceKind,
    previous_version: Option<String>,
}

/// Optional overrides passed into `enqueue_package_op_with_options` / `enqueue_package_op_inner`.
#[derive(Default)]
struct PackageOpOptions {
    version: Option<String>,
    override_location: Option<String>,
    custom_args: Option<String>,
    previous_version: Option<String>,
    scope_override: Option<altair_core::InstallScope>,
    force_allusers: bool,
    clean_upgrade: bool,
}

/// Maps a queued package operation into CLI arguments for single-UAC elevated retry execution.
fn build_elevated_command_spec(
    task: &QueueTask,
    settings_scope: altair_core::InstallScope,
    detected_scope: Option<altair_core::InstallScope>,
    detected_msi: bool,
    arch: altair_core::TargetArch,
    custom_location: Option<String>,
    custom_args: Option<String>,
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
            }
        }
        _ => {
            let err_lower = task.error.as_deref().unwrap_or("").to_ascii_lowercase();
            let is_tech_mismatch = err_lower.contains("install technology is different");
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

impl Render for AltairApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let floating = self.state.floating_queue_summary();
        let banner = self.state.status_banner.clone();
        let missing_winget = self
            .state
            .pm_dependencies
            .iter()
            .find(|d| d.kind == PackageManagerKind::Winget && !d.installed)
            .map(|_| self.state.installing_pm_dep == Some(PackageManagerKind::Winget));
        let self_update_banner = self.render_self_update_banner(&view, cx);
        let cleanup_banner = self.render_cleanup_banner(&view, cx);

        div()
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                let ctrl = ev.keystroke.modifiers.control;
                let shift = ev.keystroke.modifiers.shift;
                let alt = ev.keystroke.modifiers.alt;
                let platform = ev.keystroke.modifiers.platform;
                let function = ev.keystroke.modifiers.function;
                let key = ev.keystroke.key.as_str();

                if let Some((urls, idx)) = this.state.lightbox_media.clone() {
                    if key.eq_ignore_ascii_case("escape") {
                        this.state.lightbox_media = None;
                        cx.notify();
                        return;
                    } else if key.eq_ignore_ascii_case("left") && !urls.is_empty() {
                        let prev = if idx == 0 { urls.len() - 1 } else { idx - 1 };
                        this.state.lightbox_media = Some((urls, prev));
                        cx.notify();
                        return;
                    } else if key.eq_ignore_ascii_case("right") && !urls.is_empty() {
                        let next = (idx + 1) % urls.len();
                        this.state.lightbox_media = Some((urls, next));
                        cx.notify();
                        return;
                    }
                }

                if let Some(target) = this.state.capturing_shortcut {
                    if key.eq_ignore_ascii_case("escape") {
                        this.state.capturing_shortcut = None;
                        cx.notify();
                        return;
                    }
                    if platform
                        || function
                        || matches!(
                            key.to_ascii_lowercase().as_str(),
                            "control"
                                | "shift"
                                | "alt"
                                | "platform"
                                | "meta"
                                | "win"
                                | "super"
                                | "printscreen"
                                | "snapshot"
                        )
                    {
                        return;
                    }
                    let mut parts = Vec::new();
                    if ctrl {
                        parts.push("ctrl");
                    }
                    if shift {
                        parts.push("shift");
                    }
                    if alt {
                        parts.push("alt");
                    }
                    parts.push(key);
                    let binding = parts.join("+").to_ascii_lowercase();
                    match target {
                        ShortcutAction::CommandPalette => {
                            this.state.settings.shortcuts.command_palette = binding;
                        }
                        ShortcutAction::ToggleSidebar => {
                            this.state.settings.shortcuts.toggle_sidebar = binding;
                        }
                        ShortcutAction::Refresh => {
                            this.state.settings.shortcuts.refresh = binding;
                        }
                        ShortcutAction::FocusSearch => {
                            this.state.settings.shortcuts.focus_search = binding;
                        }
                    }
                    this.state.capturing_shortcut = None;
                    this.state.save_settings();
                    cx.notify();
                    return;
                }

                let shortcuts = &this.state.settings.shortcuts;
                if KeyboardShortcuts::matches_unreserved(
                    &shortcuts.command_palette,
                    ctrl,
                    shift,
                    alt,
                    platform,
                    function,
                    key,
                ) {
                    this.state.command_palette_open = !this.state.command_palette_open;
                    if this.state.command_palette_open {
                        this.palette_input.focus_handle(cx).focus(window, cx);
                    }
                    cx.notify();
                } else if KeyboardShortcuts::matches_unreserved(
                    &shortcuts.toggle_sidebar,
                    ctrl,
                    shift,
                    alt,
                    platform,
                    function,
                    key,
                ) {
                    this.toggle_sidebar(cx);
                } else if KeyboardShortcuts::matches_unreserved(
                    &shortcuts.refresh,
                    ctrl,
                    shift,
                    alt,
                    platform,
                    function,
                    key,
                ) || (!ctrl
                    && !shift
                    && !alt
                    && !platform
                    && !function
                    && key.eq_ignore_ascii_case("f5"))
                {
                    this.refresh_installed_inventory(true, cx);
                } else if KeyboardShortcuts::matches_unreserved(
                    &shortcuts.focus_search,
                    ctrl,
                    shift,
                    alt,
                    platform,
                    function,
                    key,
                ) {
                    this.search_input.focus_handle(cx).focus(window, cx);
                } else if ctrl && !shift && !alt && !platform && !function {
                    match key {
                        "1" => this.navigate(Screen::Discover, cx),
                        "2" => this.navigate(Screen::Browse, cx),
                        "3" => this.navigate(Screen::Packs, cx),
                        "4" => this.navigate(Screen::Library, cx),
                        "5" => this.navigate(Screen::Updates, cx),
                        "6" => this.navigate(Screen::Queue, cx),
                        "7" => this.navigate(Screen::Settings, cx),
                        "8" => this.navigate(Screen::Logs, cx),
                        "9" => this.navigate(Screen::Startup, cx),
                        _ => {}
                    }
                } else if key.eq_ignore_ascii_case("escape") && this.state.command_palette_open {
                    this.state.command_palette_open = false;
                    cx.notify();
                } else if key.eq_ignore_ascii_case("escape")
                    && matches!(this.state.screen, Screen::AppDetail(_))
                {
                    this.go_back(cx);
                }
            }))
            .child(self.render_titlebar(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .h_full()
                            .min_w_0()
                            .child(
                                v_flex()
                                    .size_full()
                                    .min_h_0()
                                    .p_6()
                                    .gap_4()
                                    .when_some(self_update_banner, |this, el| {
                                        this.child(div().flex_shrink_0().child(el))
                                    })
                                    .when_some(cleanup_banner, |this, el| {
                                        this.child(div().flex_shrink_0().child(el))
                                    })
                                    .when_some(missing_winget, |this, installing| {
                                        let v_inst_wg = view.clone();
                                        let v_open_deps = view.clone();
                                        this.child(
                                            h_flex()
                                                .flex_shrink_0()
                                                .justify_between()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_2()
                                                .px_4()
                                                .py_2p5()
                                                .rounded(px(10.0))
                                                .bg(cx.theme().danger.opacity(0.14))
                                                .border_1()
                                                .border_color(cx.theme().danger.opacity(0.45))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child("WinGet (Microsoft App Installer) was not found on this system — installs and updates require WinGet."),
                                                )
                                                .child(
                                                    h_flex()
                                                        .gap_2()
                                                        .child(
                                                            Button::new("dep-open-settings")
                                                                .outline()
                                                                .xsmall()
                                                                .label("View Dependencies")
                                                                .tooltip("Open Settings → Packages & Dependencies")
                                                                .on_click(move |_, _, cx| {
                                                                    v_open_deps.update(cx, |app, cx| {
                                                                        app.state.settings_tab = crate::state::SettingsTab::PackagesHooks;
                                                                        app.navigate(Screen::Settings, cx);
                                                                    });
                                                                }),
                                                        )
                                                        .child(
                                                            Button::new("dep-install-winget")
                                                                .primary()
                                                                .xsmall()
                                                                .loading(installing)
                                                                .icon(IconName::Download)
                                                                .label(if installing {
                                                                    "Installing WinGet..."
                                                                } else {
                                                                    "Install WinGet"
                                                                })
                                                                .tooltip("Download and install Microsoft App Installer (WinGet)")
                                                                .on_click(move |_, _, cx| {
                                                                    v_inst_wg.update(cx, |app, cx| {
                                                                        app.install_or_update_pm_dependency(
                                                                            PackageManagerKind::Winget,
                                                                            false,
                                                                            cx,
                                                                        );
                                                                    });
                                                                }),
                                                        ),
                                                ),
                                        )
                                    })
                                    .when_some(banner, |this, banner_state| {
                                        let v_dismiss = view.clone();
                                        let v_hover = view.clone();
                                        let v_admin = view.clone();
                                        let failed_n = self.state.failed_tasks().len();
                                        let msg = banner_state.message.clone();
                                        let show_admin_retry = failed_n > 0
                                            && !altair_pm::is_running_elevated()
                                            && (msg.contains("failed")
                                                || msg.contains("1603")
                                                || msg.contains("Admin"));
                                        let remaining_frac = banner_state
                                            .remaining_fraction(std::time::Instant::now());
                                        this.child(
                                            v_flex()
                                                .id(SharedString::from(format!(
                                                    "status-banner-{}",
                                                    banner_state.id
                                                )))
                                                .flex_shrink_0()
                                                .overflow_hidden()
                                                .rounded(px(10.0))
                                                .bg(cx.theme().primary.opacity(0.14))
                                                .border_1()
                                                .border_color(cx.theme().primary.opacity(0.35))
                                                .tooltip(|window, cx| {
                                                    Tooltip::new(
                                                        "Hover to pause auto-dismiss • Click × to close",
                                                    )
                                                    .build(window, cx)
                                                })
                                                .on_hover(move |hovered, _, cx| {
                                                    let h = *hovered;
                                                    v_hover.update(cx, |app, cx| {
                                                        app.set_status_banner_hovered(h, cx);
                                                    });
                                                })
                                                .child(
                                                    h_flex()
                                                        .justify_between()
                                                        .items_center()
                                                        .flex_wrap()
                                                        .gap_2()
                                                        .px_4()
                                                        .py_2p5()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().foreground)
                                                                .child(msg),
                                                        )
                                                        .child(
                                                            h_flex()
                                                                .gap_2()
                                                                .items_center()
                                                                .when(show_admin_retry, |b| {
                                                                    b.child(
                                                                        Button::new(
                                                                            "banner-retry-admin",
                                                                        )
                                                                        .outline()
                                                                        .xsmall()
                                                                        .icon(IconName::ShieldCheck)
                                                                        .label(format!(
                                                                            "Retry Failed as Admin ({failed_n})"
                                                                        ))
                                                                        .tooltip("Run all failed queue tasks sequentially under one UAC prompt")
                                                                        .on_click(
                                                                            move |_, window, cx| {
                                                                                v_admin.update(
                                                                                    cx,
                                                                                    |app, cx| {
                                                                                        app.retry_all_failed_as_admin(
                                                                                            window,
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                );
                                                                            },
                                                                        ),
                                                                    )
                                                                })
                                                                .child(
                                                                    Button::new("dismiss-banner")
                                                                        .ghost()
                                                                        .xsmall()
                                                                        .icon(IconName::X)
                                                                        .tooltip("Dismiss banner")
                                                                        .on_click(move |_, _, cx| {
                                                                            v_dismiss.update(
                                                                                cx,
                                                                                |app, cx| {
                                                                                    app.dismiss_status_banner(cx);
                                                                                },
                                                                            );
                                                                        }),
                                                                ),
                                                        ),
                                                )
                                                .when_some(remaining_frac, |bar, frac| {
                                                    bar.child(
                                                        div()
                                                            .w_full()
                                                            .h(px(3.0))
                                                            .bg(cx.theme().primary.opacity(0.12))
                                                            .child(
                                                                div()
                                                                    .h_full()
                                                                    .w(relative(frac))
                                                                    .bg(if banner_state.hovered {
                                                                        cx.theme().warning
                                                                    } else {
                                                                        cx.theme().primary
                                                                    }),
                                                            ),
                                                    )
                                                }),
                                        )
                                    })
                                    .child({
                                        let reduced = self.state.effective_reduced_motion();
                                        let anim_gen = self.state.screen_anim_gen;
                                        let (anim_id, content) = match &self.state.screen {
                                            Screen::Discover => (
                                                format!("scr-discover-{anim_gen}"),
                                                views::discover::render_discover(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Browse => (
                                                format!("scr-browse-{anim_gen}"),
                                                views::browse::render_browse(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Packs => (
                                                format!("scr-packs-{anim_gen}"),
                                                views::packs::render_packs(self, view.clone(), cx)
                                                    .into_any_element(),
                                            ),
                                            Screen::AppDetail(slug) => (
                                                format!("scr-detail-{slug}-{anim_gen}"),
                                                views::detail::render_app_detail(
                                                    self,
                                                    slug,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Library => (
                                                format!("scr-library-{anim_gen}"),
                                                views::library::render_library(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Startup => (
                                                format!("scr-startup-{anim_gen}"),
                                                views::startup::render_startup_section(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Updates => (
                                                format!("scr-updates-{anim_gen}"),
                                                views::updates::render_updates(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Queue => (
                                                format!("scr-queue-{anim_gen}"),
                                                views::queue::render_queue(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Logs => (
                                                format!("scr-logs-{anim_gen}"),
                                                views::logs::render_logs(self, view.clone(), cx)
                                                    .into_any_element(),
                                            ),
                                            Screen::Changelog => (
                                                format!("scr-changelog-{anim_gen}"),
                                                views::changelog::render_changelog(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Settings => (
                                                format!("scr-settings-{anim_gen}"),
                                                views::settings::render_settings(
                                                    self,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Support => (
                                                format!("scr-support-{anim_gen}"),
                                                views::support::render_support(&self.state, cx)
                                                    .into_any_element(),
                                            ),
                                            Screen::Sponsor => (
                                                format!("scr-sponsor-{anim_gen}"),
                                                views::sponsor::render_sponsor(cx)
                                                    .into_any_element(),
                                            ),
                                        };
                                        div().flex_1().min_h_0().w_full().child(animate_enter(
                                            anim_id,
                                            reduced,
                                            div().size_full().min_h_0().child(content),
                                        ))
                                    }),
                            )
                            // Floating Queue Pill
                            .when_some(floating, |this, (active_n, total_n, avg_pct)| {
                                let v_q = view.clone();
                                let reduced = self.state.effective_reduced_motion();
                                let pill_label = if avg_pct >= 1.0 {
                                    format!("Processing {active_n}/{total_n} ({avg_pct:.0}%)")
                                } else {
                                    format!("Processing {active_n}/{total_n}...")
                                };
                                let pill = div()
                                    .id("floating-queue-pill")
                                    .absolute()
                                    .right_5()
                                    .bottom_5()
                                    .px_4()
                                    .py_2p5()
                                    .rounded_full()
                                    .bg(cx.theme().primary)
                                    .text_color(cx.theme().primary_foreground)
                                    .shadow_lg()
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        v_q.update(cx, |app, cx| {
                                            app.navigate(Screen::Queue, cx);
                                        });
                                    })
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .child(
                                                Spinner::new()
                                                    .icon(IconName::LoaderCircle)
                                                    .xsmall()
                                                    .color(cx.theme().primary_foreground),
                                            )
                                            .child(
                                                div().text_xs().font_semibold().child(pill_label),
                                            ),
                                    );
                                this.child(animate_fade("floating-queue-anim", reduced, pill))
                            })
                            // Smooth, configurable in-app toast overlay
                            .when_some(
                                render_toast_overlay(
                                    &self.state.toasts,
                                    self.state.settings.notification_placement,
                                    self.state.effective_reduced_motion(),
                                    floating.is_some(),
                                    {
                                        let v_hover = view.clone();
                                        move |tid, hovered, cx| {
                                            v_hover.update(cx, |app, _cx| {
                                                if let Some(t) =
                                                    app.state.toasts.iter_mut().find(|x| x.id == tid)
                                                {
                                                    t.hovered = hovered;
                                                }
                                            });
                                        }
                                    },
                                    {
                                        let v_dismiss = view.clone();
                                        move |tid, cx| {
                                            v_dismiss.update(cx, |app, cx| {
                                                if dismiss_toast_item(&mut app.state.toasts, tid) {
                                                    cx.notify();
                                                }
                                            });
                                        }
                                    },
                                    cx,
                                ),
                                |this, toast_layer| this.child(toast_layer),
                            ),
                    ),
            )
            // Global Ctrl+K Command Palette overlay
            .when(self.state.command_palette_open, |this| {
                let reduced = self.state.effective_reduced_motion();
                let overlay = views::palette::render_command_palette(
                    &self.state,
                    &self.palette_input,
                    &self.palette_query,
                    view.clone(),
                    cx,
                );
                this.child(animate_fade("cmd-palette-anim", reduced, overlay))
            })
            // Global Screenshot Lightbox Modal
            .when_some(self.state.lightbox_media.as_ref(), |this, (urls, idx)| {
                let total = urls.len().max(1);
                let safe_idx = (*idx).min(total - 1);
                let current_src = urls.get(safe_idx).cloned();
                let v_prev = view.clone();
                let v_next = view.clone();
                let v_close = view;
                this.child(
                    div()
                        .id("lightbox-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00D8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_8()
                        .on_click(move |_, _, cx| {
                            v_close.update(cx, |app, cx| {
                                app.state.lightbox_media = None;
                                cx.notify();
                                app.sync_tray_status();
                            });
                        })
                        .child(
                            v_flex()
                                .id("lightbox-card")
                                .w(px(900.0))
                                .max_w_full()
                                .p_4()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().border)
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!(
                                                    "Screenshot {} / {}  (Left/Right to navigate, Esc to close)",
                                                    safe_idx + 1,
                                                    total
                                                )),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .child(
                                                    Button::new("lb-prev")
                                                        .outline()
                                                        .xsmall()
                                                        .label("Prev")
                                                        .on_click(move |_, _, cx| {
                                                            v_prev.update(cx, |app, cx| {
                                                                if let Some((u, i)) =
                                                                    &mut app.state.lightbox_media
                                                                    && !u.is_empty()
                                                                {
                                                                    *i = if *i == 0 {
                                                                        u.len() - 1
                                                                    } else {
                                                                        *i - 1
                                                                    };
                                                                }
                                                                cx.notify();
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    Button::new("lb-next")
                                                        .outline()
                                                        .xsmall()
                                                        .label("Next")
                                                        .on_click(move |_, _, cx| {
                                                            v_next.update(cx, |app, cx| {
                                                                if let Some((u, i)) =
                                                                    &mut app.state.lightbox_media
                                                                    && !u.is_empty()
                                                                {
                                                                    *i = (*i + 1) % u.len();
                                                                }
                                                                cx.notify();
                                                            });
                                                        }),
                                                ),
                                        ),
                                )
                                .when_some(current_src, |this, media_src| {
                                    let img_el = match media_src {
                                        MediaSource::File(p) => img(p).w_full().max_h(px(540.0)),
                                        MediaSource::Url(u) => img(u).w_full().max_h(px(540.0)),
                                    };
                                    this.child(
                                        div()
                                            .max_h(px(540.0))
                                            .rounded(px(10.0))
                                            .overflow_hidden()
                                            .bg(rgba(0x0000_00FF))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(img_el),
                                    )
                                }),
                        ),
                )
            })
    }
}
