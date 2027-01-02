mod actions;
mod banners;
pub(crate) mod chrome;
mod ipc_dispatch;
mod keybindings;
mod modals;
mod queue_runner;
pub(crate) mod sync_tasks;
mod tray_bridge;

use banners::show_fatal_startup_error;

use crate::components::{
    altair_logo, animate_enter, animate_fade, animate_pop_in, badge_pill, dev_build_badge,
};
use crate::media::{
    cache_files_need_refresh, dir_size_bytes, extract_html_description, extract_readme_summary,
    extract_screenshot_urls, validate_image_bytes,
};
use crate::notifications::NotificationTarget;
use crate::state::{
    AltairState, BannerAction, BannerSeverity, InstallerHostChange, MediaSource, Screen,
    SelfUpdateStatus, ShortcutAction, StatusBannerState, prune_expired_queue_tasks,
    winget_hit_to_catalog_app,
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
    ChocoProvider, ElevatedBatchEvent, ElevatedCommandSpec, ElevatedStartupOp, ElevatedStartupSpec,
    InstallRequest, PackageManagerKind, PackageProvider, ProgressEvent, ScoopProvider,
    SelfUpdateRelease, StartupAppEntry, WingetProvider, concise_error,
};
use chrono::{Local, Utc};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarItem, SidebarMenuItem,
    SidebarToggleButton,
};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, TitleBar, h_flex,
    v_flex,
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
    pub pack_name_input: Entity<InputState>,
    pub pack_desc_input: Entity<InputState>,
    pub pack_search_input: Entity<InputState>,
    pub gist_url_input: Entity<InputState>,
    pub detail_location_input: Entity<InputState>,
    pub detail_override_input: Entity<InputState>,
    pub detail_github_repo_input: Entity<InputState>,
    pub proxy_url_input: Entity<InputState>,
    pub pre_hook_input: Entity<InputState>,
    pub post_hook_input: Entity<InputState>,
    pub accent_hex_input: Entity<InputState>,
    pub custom_theme_name_input: Entity<InputState>,
    pub catalog_url_input: Entity<InputState>,
    pub audit_search_input: Entity<InputState>,
    pub settings_search_input: Entity<InputState>,
    pub debloat_search_input: Entity<InputState>,
    pub updates_filter_input: Entity<InputState>,
    pub terminal_search_input: Entity<InputState>,
    pub github_pat_input: Entity<InputState>,
    pub backup_gist_pat_input: Entity<InputState>,
    pub dev_tool_exact_input: Entity<InputState>,
    pub backup_prefix_input: Entity<InputState>,
    pub restore_point_desc_input: Entity<InputState>,
    pub custom_install_dir_input: Entity<InputState>,
    pub portable_root_input: Entity<InputState>,
    pub custom_scan_folder_input: Entity<InputState>,
    pub custom_scan_label_input: Entity<InputState>,
    pub scan_exclude_input: Entity<InputState>,
    pub preserve_pattern_input: Entity<InputState>,
    pub external_target_input: Entity<InputState>,
    pub external_name_input: Entity<InputState>,
    pub external_asset_input: Entity<InputState>,
    pub browse_scroll_handle: gpui_kit::component::VirtualListScrollHandle,
    pub last_browse_scroll_seq: std::cell::Cell<u64>,
    pub library_scroll_handle: gpui_kit::component::VirtualListScrollHandle,
    pub queue_list_scroll_handle: ScrollHandle,
    pub queue_terminal_scroll_handle: ScrollHandle,
    pub terminal_last_log_sig: std::cell::Cell<(usize, Option<u64>, bool, bool)>,
    pub terminal_last_set_y: std::cell::Cell<Option<f32>>,
    pub terminal_last_observed_y: std::cell::Cell<f32>,
    pub terminal_paused_base_lines: std::cell::Cell<Option<usize>>,
    pub terminal_was_open: std::cell::Cell<bool>,
    queue_paused_flag: Arc<AtomicBool>,
    cancel_flags: HashMap<u64, Arc<AtomicBool>>,
    window_handle: AnyWindowHandle,
    main_hwnd: Option<isize>,
    tray: TrayController,
    quitting: bool,
    toast_timer_running: bool,
    banner_dismiss_task: Option<Task<()>>,
    queue_cleanup_timer_running: bool,
    spotlight_timer_running: bool,
    bounds_save_seq: u64,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// Target package entry passed to [`AltairApp::enqueue_detected_installs`].
pub(super) struct PendingInstallItem {
    pub(super) app_slug: Option<String>,
    pub(super) app_name: String,
    pub(super) package_id: String,
    pub(super) source: PackageSourceKind,
    pub(super) no_admin_required: bool,
    pub(super) custom_args: Option<String>,
    pub(super) version: Option<String>,
}

/// Target package entry passed to [`AltairApp::enqueue_detected_upgrades`].
pub(super) struct PendingUpgradeItem {
    pub(super) app_slug: Option<String>,
    pub(super) app_name: String,
    pub(super) package_id: String,
    pub(super) source: PackageSourceKind,
    pub(super) previous_version: Option<String>,
}

/// Optional overrides passed into `enqueue_package_op_with_options` / `enqueue_package_op_inner`.
#[derive(Default)]
pub(super) struct PackageOpOptions {
    pub(super) version: Option<String>,
    pub(super) override_location: Option<String>,
    pub(super) custom_args: Option<String>,
    pub(super) previous_version: Option<String>,
    pub(super) scope_override: Option<altair_core::InstallScope>,
    pub(super) force_allusers: bool,
    pub(super) clean_upgrade: bool,
    pub(super) elevate: bool,
    pub(super) skip_leftover_scan: bool,
    pub(super) quiet_queued_toast: bool,
    pub(super) uninstall_command_override: Option<String>,
}

impl AltairApp {
    pub fn new(
        window: &mut Window,
        start_minimized: bool,
        initial_target: Option<NotificationTarget>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut state = match AltairState::bootstrap() {
            Ok(state) => state,
            Err(err) => {
                let msg = format!(
                    "Altair could not start because its local data or settings could not be initialized.\n\nError: {err}\n\nIf you are running the portable version, make sure the folder is writable and not blocked by Windows/antivirus."
                );
                tracing::error!("Fatal startup error: {err}");
                show_fatal_startup_error(&msg);
                std::process::exit(1);
            }
        };
        let initial_app_target = match initial_target {
            Some(NotificationTarget::Browse) => {
                state.screen = Screen::Browse;
                None
            }
            Some(NotificationTarget::Packs) => {
                state.screen = Screen::Packs;
                None
            }
            Some(NotificationTarget::Library) => {
                state.screen = Screen::Library;
                None
            }
            Some(NotificationTarget::Startup) => {
                state.screen = Screen::Startup;
                None
            }
            Some(NotificationTarget::Cleaner) => {
                state.screen = Screen::Cleaner;
                None
            }
            Some(NotificationTarget::Debloater) => {
                state.screen = Screen::Debloater;
                None
            }
            Some(NotificationTarget::Recovery) => {
                state.screen = Screen::Recovery;
                None
            }
            Some(NotificationTarget::Updates) => {
                state.screen = Screen::Updates;
                None
            }
            Some(NotificationTarget::Queue) => {
                state.screen = Screen::Queue;
                None
            }
            Some(NotificationTarget::Logs) => {
                state.screen = Screen::Logs;
                None
            }
            Some(NotificationTarget::Settings) => {
                state.screen = Screen::Settings;
                None
            }
            Some(NotificationTarget::Support) => {
                state.screen = Screen::Support;
                None
            }
            Some(NotificationTarget::About) => {
                state.screen = Screen::About;
                None
            }
            Some(NotificationTarget::App { id, source }) => Some((id, source)),
            Some(NotificationTarget::Home) | None => None,
        };

        if start_minimized && let Some(wp) = state.settings.window_placement {
            match wp.mode {
                WindowModeState::Maximized => window.zoom_window(),
                WindowModeState::Fullscreen => window.toggle_fullscreen(),
                WindowModeState::Windowed => {}
            }
        }

        let theme = find_theme(&state.themes, &state.settings.theme_name).clone();
        apply_theme(&theme, &state.settings, Some(window), cx);

        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(state.t("tb-search-placeholder")));
        let palette_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(state.t("palette-search-placeholder"))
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
        let detail_github_repo_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("owner/repo or https://github.com/owner/repo")
        });
        let init_custom_dir = state
            .settings
            .custom_install_dir
            .clone()
            .unwrap_or_default();
        let init_portable_root = state
            .settings
            .portable_custom_root
            .clone()
            .unwrap_or_default();
        let custom_install_dir_input = cx.new(|cx| {
            let mut st =
                InputState::new(window, cx).placeholder(r"e.g. D:\Apps (default installer root)");
            if !init_custom_dir.is_empty() {
                st.set_value(init_custom_dir, window, cx);
            }
            st
        });
        let portable_root_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder(
                r"e.g. D:\Portable (overrides %LOCALAPPDATA%\Programs\AltairPortable)",
            );
            if !init_portable_root.is_empty() {
                st.set_value(init_portable_root, window, cx);
            }
            st
        });
        let custom_scan_folder_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(r"Add folder to scan (e.g. E:\MyApps or D:\Games)...")
        });
        let custom_scan_label_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Optional label (e.g. Portable SSD)")
        });
        let scan_exclude_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Folder name or glob to skip (e.g. SteamLibrary)")
        });
        let preserve_pattern_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Data path or glob to keep (e.g. user.db, saves)")
        });
        let external_target_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("group/project, codeberg.org/o/r, creator.itch.io/app, or 'beta'")
        });
        let external_name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Optional display name"));
        let external_asset_input = cx
            .new(|cx| InputState::new(window, cx).placeholder("Optional asset filter (e.g. x64)"));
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
        let custom_theme_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Name for saved theme (e.g. My Glass)")
        });
        let catalog_url_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx)
                .placeholder("Optional custom catalog manifest URL (https://.../catalog.json)");
            if !init_catalog_url.is_empty() {
                st.set_value(init_catalog_url, window, cx);
            }
            st
        });
        let audit_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Filter logs by app, action, or detail...")
        });
        let settings_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Search settings, providers, or options...")
        });
        let debloat_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search tweaks, apps, registry keys, or services...")
        });
        let updates_filter_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter updates..."));
        let terminal_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search logs..."));
        let github_pat_input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Paste read-only GitHub PAT (github_pat_... or ghp_...)")
        });
        let backup_gist_pat_input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Paste GitHub Gist PAT with `gist` scope (ghp_... or github_pat_...)")
        });
        let dev_tool_exact_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Exact global package name (e.g. black, ruff, @scope/pkg)")
        });
        let init_backup_prefix = state
            .settings
            .backup_filename_prefix
            .clone()
            .unwrap_or_default();
        let backup_prefix_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx)
                .placeholder("Optional filename prefix (default: <PC>-installed-packages)");
            if !init_backup_prefix.is_empty() {
                st.set_value(init_backup_prefix, window, cx);
            }
            st
        });
        let restore_point_desc_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Description (e.g., Altair — Before driver or app changes)")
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
            &settings_search_input,
            window,
            |this, state_entity, event, _, cx| {
                if let InputEvent::Change = event {
                    this.state.settings_search_query = state_entity.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &debloat_search_input,
            window,
            |this, state_entity, event, _, cx| {
                if let InputEvent::Change = event {
                    this.state.debloat.search_query = state_entity.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &updates_filter_input,
            window,
            |this, state_entity, event, _, cx| {
                if let InputEvent::Change = event {
                    this.state.updates_filter_text = state_entity.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &terminal_search_input,
            window,
            |this, state_entity, event, _, cx| {
                if let InputEvent::Change = event {
                    this.state.terminal_search_text = state_entity.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &proxy_url_input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.apply_proxy_setting(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &catalog_url_input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.apply_custom_catalog_url(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &github_pat_input,
            window,
            |this, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.save_github_pat(window, cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &pre_hook_input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.save_install_hooks(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &post_hook_input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.save_install_hooks(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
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
                    match this.state.browse_source {
                        Some(PackageSourceKind::GitHub) => {
                            this.trigger_live_github_search(&q, 350, cx);
                        }
                        Some(
                            src @ (PackageSourceKind::MsStore
                            | PackageSourceKind::Npm
                            | PackageSourceKind::DotNet
                            | PackageSourceKind::Cargo
                            | PackageSourceKind::PowerShellGallery
                            | PackageSourceKind::Bun
                            | PackageSourceKind::Vcpkg),
                        ) => {
                            this.trigger_dev_tool_search(src, &q, 350, cx);
                        }
                        _ => {}
                    }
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
                    match this.state.browse_source {
                        Some(PackageSourceKind::GitHub) => {
                            this.trigger_live_github_search(&q, 0, cx);
                        }
                        Some(
                            src @ (PackageSourceKind::MsStore
                            | PackageSourceKind::Npm
                            | PackageSourceKind::DotNet
                            | PackageSourceKind::Cargo
                            | PackageSourceKind::PowerShellGallery
                            | PackageSourceKind::Bun
                            | PackageSourceKind::Vcpkg),
                        ) => {
                            this.trigger_dev_tool_search(src, &q, 0, cx);
                        }
                        _ => {}
                    }
                    cx.notify();
                }
                _ => {}
            },
        ));

        subscriptions.push(cx.subscribe_in(
            &palette_input,
            window,
            |this, state_entity, event, window, cx| match event {
                InputEvent::Change => {
                    let q = state_entity.read(cx).value().to_string();
                    this.trigger_live_winget_search(&q, 350, cx);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let q = state_entity.read(cx).value().trim().to_string();
                    if let Some(first) = this.state.matching_palette_apps(&q).first().copied() {
                        let slug = first.slug.clone();
                        this.close_command_palette(window, cx);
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
                    TrayEvent::OpenRoute(target) => {
                        app.restore_from_tray(cx);
                        let screen = match target {
                            NotificationTarget::Home => Screen::Discover,
                            NotificationTarget::Browse => Screen::Browse,
                            NotificationTarget::Packs => Screen::Packs,
                            NotificationTarget::Library => Screen::Library,
                            NotificationTarget::Startup => Screen::Startup,
                            NotificationTarget::Cleaner => Screen::Cleaner,
                            NotificationTarget::Debloater => Screen::Debloater,
                            NotificationTarget::Recovery => Screen::Recovery,
                            NotificationTarget::Updates => Screen::Updates,
                            NotificationTarget::Queue => Screen::Queue,
                            NotificationTarget::Logs => Screen::Logs,
                            NotificationTarget::Settings => Screen::Settings,
                            NotificationTarget::Support => Screen::Support,
                            NotificationTarget::About => Screen::About,
                            NotificationTarget::App { .. } => Screen::Discover,
                        };
                        app.navigate(screen, cx);
                    }
                    TrayEvent::OpenApp { id, source } => {
                        app.restore_from_tray(cx);
                        let wh = app.window_handle;
                        let search_ent = app.search_input.clone();
                        app.open_deeplink_app(&id, source.as_deref(), None, cx);
                        if matches!(app.state.screen, Screen::Browse) {
                            let q = id.clone();
                            cx.spawn(async move |_, cx| {
                                let _ = wh.update(cx, |_, window, cx| {
                                    search_ent.update(cx, |inp, cx| {
                                        inp.set_value(q, window, cx);
                                    });
                                });
                            })
                            .detach();
                        }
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

        let (ipc_tx, mut ipc_rx) = mpsc::unbounded_channel::<(
            altair_core::IpcCommand,
            std::sync::mpsc::SyncSender<altair_core::IpcResponse>,
        )>();
        altair_cli::ipc_pipe::start_control_pipe_server(move |cmd| {
            let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel(1);
            if ipc_tx.send((cmd, reply_tx)).is_err() {
                return altair_core::IpcResponse::error(
                    altair_core::IpcErrorCode::Internal,
                    "Altair GUI IPC channel is closed.",
                );
            }
            match reply_rx.recv_timeout(Duration::from_secs(5)) {
                Ok(resp) => resp,
                Err(_) => altair_core::IpcResponse::error(
                    altair_core::IpcErrorCode::Timeout,
                    "Timed out waiting for Altair GUI main thread.",
                ),
            }
        });
        cx.spawn(async move |this, cx| {
            while let Some((cmd, reply)) = ipc_rx.recv().await {
                let resp = this
                    .update(cx, |app, cx| app.handle_ipc_command(cmd, cx))
                    .unwrap_or_else(|_| {
                        altair_core::IpcResponse::error(
                            altair_core::IpcErrorCode::Internal,
                            "Altair GUI is shutting down.",
                        )
                    });
                let _ = reply.send(resp);
            }
        })
        .detach();

        let mut app = Self {
            state,
            search_input,
            palette_input,
            pack_name_input,
            pack_desc_input,
            pack_search_input,
            gist_url_input,
            detail_location_input,
            detail_override_input,
            detail_github_repo_input,
            proxy_url_input,
            pre_hook_input,
            post_hook_input,
            accent_hex_input,
            custom_theme_name_input,
            catalog_url_input,
            audit_search_input,
            settings_search_input,
            debloat_search_input,
            updates_filter_input,
            terminal_search_input,
            github_pat_input,
            backup_gist_pat_input,
            dev_tool_exact_input,
            backup_prefix_input,
            restore_point_desc_input,
            custom_install_dir_input,
            portable_root_input,
            custom_scan_folder_input,
            custom_scan_label_input,
            scan_exclude_input,
            preserve_pattern_input,
            external_target_input,
            external_name_input,
            external_asset_input,
            browse_scroll_handle: gpui_kit::component::VirtualListScrollHandle::new(),
            last_browse_scroll_seq: std::cell::Cell::new(0),
            library_scroll_handle: gpui_kit::component::VirtualListScrollHandle::new(),
            queue_list_scroll_handle: ScrollHandle::new(),
            queue_terminal_scroll_handle: ScrollHandle::new(),
            terminal_last_log_sig: std::cell::Cell::new((0, None, false, false)),
            terminal_last_set_y: std::cell::Cell::new(None),
            terminal_last_observed_y: std::cell::Cell::new(0.0),
            terminal_paused_base_lines: std::cell::Cell::new(None),
            terminal_was_open: std::cell::Cell::new(false),
            queue_paused_flag: Arc::new(AtomicBool::new(false)),
            cancel_flags: HashMap::new(),
            window_handle: window.window_handle(),
            main_hwnd,
            tray,
            quitting: false,
            toast_timer_running: false,
            banner_dismiss_task: None,
            queue_cleanup_timer_running: false,
            spotlight_timer_running: false,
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
        app.state.refresh_github_rate_limit_info();
        if let Some(warn) = app.state.settings_recovery_warning.clone() {
            app.set_status_banner(warn, cx);
        }
        app.sync_tray_status();
        app.refresh_installed_inventory_with_options(false, true, cx);
        app.refresh_startup_apps_quiet(cx);
        app.refresh_pm_dependencies(cx);
        app.refresh_cli_path_status(cx);
        if app.state.is_effective_online() {
            if app.state.settings.auto_sync_remote_catalog {
                app.sync_remote_catalog_with_mode(true, cx);
            }
            if app.state.settings.auto_fetch_icons {
                app.prefetch_catalog_icons(cx);
            }
            if app.state.settings.self_update_mode != SelfUpdateMode::Manual {
                app.check_for_self_update(false, cx);
            }
        }
        app.start_auto_update_scheduler(cx);
        app.start_queue_auto_clear_loop(cx);
        app.start_spotlight_rotation_loop(cx);
        if let Some((id, source)) = initial_app_target {
            app.open_deeplink_app(&id, source.as_deref(), Some(window), cx);
        }
        app
    }
}

impl Render for AltairApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let banner = self.state.status_banner.clone();
        let settings_save_error_banner = self.render_settings_save_error_banner(&view, cx);
        let missing_dep_banners = self.render_missing_dependency_banners(&view, cx);
        let self_update_banner = self.render_self_update_banner(&view, cx);
        let cleanup_banner = self.render_cleanup_banner(&view, cx);
        let donation_banner = self.render_donation_banner(&view, cx);
        let shortcut_overlay = self.render_shortcut_overlay(cx);

        let root = div()
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_modifiers_changed(cx.listener(|this, ev: &ModifiersChangedEvent, _window, cx| {
                this.handle_modifiers_changed(ev, cx);
            }))
            .on_key_up(cx.listener(|this, ev: &KeyUpEvent, _window, cx| {
                this.handle_key_up(ev, cx);
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                this.handle_key_down(ev, window, cx);
            }))
            .child(self.render_titlebar(window.viewport_size().width.as_f32(), cx))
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
                                    .when_some(donation_banner, |this, el| {
                                        this.child(div().flex_shrink_0().child(el))
                                    })
                                    .when_some(settings_save_error_banner, |this, el| {
                                        this.child(el)
                                    })
                                    .children(missing_dep_banners)
                                    .when_some(banner, |this, banner_state| {
                                        let v_dismiss = view.clone();
                                        let v_hover = view.clone();
                                        let v_admin = view.clone();
                                        let v_queue = view.clone();
                                        let failed_n = self.state.failed_tasks().len();
                                        let msg = banner_state.message.clone();
                                        let show_admin_retry = banner_state.action
                                            == Some(BannerAction::RetryFailedAdmin)
                                            && failed_n > 0
                                            && !altair_pm::is_running_elevated();
                                        let show_open_queue = banner_state.action
                                            == Some(BannerAction::OpenQueue)
                                            && self.state.screen != Screen::Queue
                                            && self.state.has_active_queue_tasks();
                                        let accent_color = match banner_state.severity {
                                            BannerSeverity::Info => cx.theme().primary,
                                            BannerSeverity::Success => cx.theme().success,
                                            BannerSeverity::Warning => cx.theme().warning,
                                            BannerSeverity::Error => cx.theme().danger,
                                        };
                                        let now = std::time::Instant::now();
                                        let remaining_frac = banner_state.remaining_fraction(now);
                                        let remaining_dur = banner_state.remaining_duration(now);
                                        let reduced = self.state.effective_reduced_motion();
                                        let bar_id = SharedString::from(format!(
                                            "status-banner-bar-{}-{}",
                                            banner_state.id, banner_state.resume_epoch
                                        ));
                                        this.child(
                                            v_flex()
                                                .id(SharedString::from(format!(
                                                    "status-banner-{}",
                                                    banner_state.id
                                                )))
                                                .flex_shrink_0()
                                                .overflow_hidden()
                                                .rounded(px(10.0))
                                                .bg(accent_color.opacity(0.14))
                                                .border_1()
                                                .border_color(accent_color.opacity(0.35))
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
                                                                .when(show_open_queue, |b| {
                                                                    b.child(
                                                                        Button::new("banner-open-queue")
                                                                            .outline()
                                                                            .xsmall()
                                                                            .icon(IconName::Inbox)
                                                                            .label("View Queue")
                                                                            .tooltip("Open Activity Queue to inspect live download and install progress")
                                                                            .on_click(move |_, _, cx| {
                                                                                v_queue.update(cx, |app, cx| {
                                                                                    app.navigate(Screen::Queue, cx);
                                                                                });
                                                                            }),
                                                                    )
                                                                })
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
                                                    let dur = remaining_dur.unwrap_or_default();
                                                    bar.child(
                                                        div()
                                                            .mx_1p5()
                                                            .mb_1()
                                                            .h(px(3.0))
                                                            .rounded_full()
                                                            .overflow_hidden()
                                                            .bg(accent_color.opacity(0.14))
                                                            .child(
                                                                if banner_state.hovered
                                                                    || reduced
                                                                    || dur.is_zero()
                                                                {
                                                                    div()
                                                                        .h_full()
                                                                        .w(relative(frac))
                                                                        .rounded_full()
                                                                        .bg(if banner_state.hovered {
                                                                            cx.theme().warning
                                                                        } else {
                                                                            accent_color
                                                                        })
                                                                        .into_any_element()
                                                                } else {
                                                                    div()
                                                                        .h_full()
                                                                        .rounded_full()
                                                                        .bg(accent_color)
                                                                        .with_animation(
                                                                            bar_id,
                                                                            Animation::new(dur),
                                                                            move |el, delta| {
                                                                                el.w(relative(
                                                                                    (frac
                                                                                        * (1.0
                                                                                            - delta))
                                                                                        .clamp(
                                                                                            0.0,
                                                                                            1.0,
                                                                                        ),
                                                                                ))
                                                                            },
                                                                        )
                                                                        .into_any_element()
                                                                },
                                                            ),
                                                    )
                                                }),
                                        )
                                    })
                                    .child({
                                        let reduced = self.state.effective_reduced_motion();
                                        let anim_gen = self.state.screen_anim_gen;
                                        let sidebar_w = if self.state.settings.sidebar_collapsed {
                                            48.0
                                        } else {
                                            220.0
                                        };
                                        let content_w = (window.viewport_size().width.as_f32()
                                            - sidebar_w
                                            - 64.0)
                                            .max(320.0);
                                        let (anim_id, content) = match &self.state.screen {
                                            Screen::Discover => {
                                                (
                                                    format!("scr-discover-{anim_gen}"),
                                                    views::discover::render_discover(
                                                        &self.state,
                                                        view.clone(),
                                                        content_w,
                                                        cx,
                                                    )
                                                    .into_any_element(),
                                                )
                                            }
                                            Screen::Browse => (
                                                format!("scr-browse-{anim_gen}"),
                                                views::browse::render_browse(
                                                    self,
                                                    view.clone(),
                                                    content_w,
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
                                                    self,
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
                                            Screen::Cleaner => (
                                                format!("scr-cleaner-{anim_gen}"),
                                                views::cleaner::render_cleaner(
                                                    self,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Debloater => (
                                                format!("scr-debloater-{anim_gen}"),
                                                views::debloater::render_debloater(
                                                    self,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Recovery => (
                                                format!("scr-recovery-{anim_gen}"),
                                                views::recovery::render_recovery(
                                                    self,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Updates => (
                                                format!("scr-updates-{anim_gen}"),
                                                views::updates::render_updates(
                                                    &self.state,
                                                    &self.updates_filter_input,
                                                    view.clone(),
                                                    window,
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Queue => (
                                                format!("scr-queue-{anim_gen}"),
                                                views::queue::render_queue(
                                                    self,
                                                    view.clone(),
                                                    window,
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Logs => (
                                                format!("scr-logs-{anim_gen}"),
                                                views::logs::render_logs(self, view.clone(), cx)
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
                                                views::support::render_support(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::About => (
                                                format!("scr-about-{anim_gen}"),
                                                views::about::render_about(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                        };
                                        div()
                                            .flex_1()
                                            .min_h_0()
                                            .w_full()
                                            .flex()
                                            .flex_col()
                                            .child(animate_enter(
                                                anim_id,
                                                reduced,
                                                div()
                                                    .size_full()
                                                    .min_h_0()
                                                    .flex()
                                                    .flex_col()
                                                    .child(content),
                                            ))
                                    }),
                            )
                            // Smooth, configurable in-app toast overlay
                            .when_some(
                                render_toast_overlay(
                                    &self.state.toasts,
                                    self.state.settings.notification_placement,
                                    self.state.effective_reduced_motion(),
                                    false,
                                    {
                                        let v_hover = view.clone();
                                        move |tid, hovered, cx| {
                                            v_hover.update(cx, |app, cx| {
                                                if let Some(t) =
                                                    app.state.toasts.iter_mut().find(|x| x.id == tid)
                                                {
                                                    t.set_hovered(
                                                        hovered,
                                                        std::time::Instant::now(),
                                                    );
                                                    cx.notify();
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
                            )
                            .when_some(shortcut_overlay, |this, hud| this.child(hud)),
                    ),
            )
            // Global Ctrl+K Command Palette overlay
            .when(self.state.command_palette_open, |this| {
                let reduced = self.state.effective_reduced_motion();
                let overlay = views::palette::render_command_palette(
                    &self.state,
                    &self.palette_input,
                    view.clone(),
                    cx,
                );
                this.child(animate_fade("cmd-palette-anim", reduced, overlay))
            })
            // 3-step First-Run Onboarding Wizard overlay
            .when(self.state.onboarding_open, |this| {
                let reduced = self.state.effective_reduced_motion();
                let overlay =
                    views::onboarding::render_onboarding_wizard(&self.state, view.clone(), cx);
                this.child(animate_fade("onboarding-anim", reduced, overlay))
            })
            .when_some(
                self.state.active_pack_preview_slug.clone().and_then(|slug| {
                    self.state
                        .starter_packs
                        .iter()
                        .find(|p| p.slug == slug)
                        .cloned()
                }),
                |this, pack| {
                    let reduced = self.state.effective_reduced_motion();
                    let overlay = views::discover::render_pack_preview_modal(
                        &self.state,
                        &pack,
                        view.clone(),
                        cx,
                    );
                    this.child(animate_fade("pack-preview-anim", reduced, overlay))
                },
            )
;
        self.attach_global_modals(root, view, cx)
    }
}
