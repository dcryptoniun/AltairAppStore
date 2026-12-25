mod actions;
pub(crate) mod chrome;
mod queue_runner;
pub(crate) mod sync_tasks;
mod tray_bridge;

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
    pub palette_query: String,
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
}

impl AltairApp {
    pub fn new(
        window: &mut Window,
        start_minimized: bool,
        initial_target: Option<NotificationTarget>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut state = AltairState::bootstrap().expect("Failed to initialize Altair state");
        let initial_app_target = match initial_target {
            Some(NotificationTarget::Updates) => {
                state.screen = Screen::Updates;
                None
            }
            Some(NotificationTarget::Queue) => {
                state.screen = Screen::Queue;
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

        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(
                "Search apps, WinGet/Store/GitHub IDs, npm/Cargo/PSGallery, or Ctrl+K...",
            )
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
        let missing_winget = self
            .state
            .pm_dependencies
            .iter()
            .find(|d| d.kind == PackageManagerKind::Winget && !d.installed)
            .map(|_| self.state.installing_pm_dep == Some(PackageManagerKind::Winget));
        let self_update_banner = self.render_self_update_banner(&view, cx);
        let cleanup_banner = self.render_cleanup_banner(&view, cx);
        let donation_banner = self.render_donation_banner(&view, cx);
        let shortcut_overlay = self.render_shortcut_overlay(cx);

        div()
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_modifiers_changed(cx.listener(|this, ev: &ModifiersChangedEvent, _window, cx| {
                if this.state.capturing_shortcut.is_some() {
                    return;
                }
                let next_active = match this
                    .state
                    .settings
                    .shortcut_overlay_key
                    .trim()
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "ctrl" | "control" => ev.modifiers.control,
                    "alt" => ev.modifiers.alt,
                    "shift" => ev.modifiers.shift,
                    "always" => true,
                    "off" => false,
                    _ => return,
                };
                if this.state.shortcut_overlay_active != next_active {
                    this.state.shortcut_overlay_active = next_active;
                    cx.notify();
                }
            }))
            .on_key_up(cx.listener(|this, ev: &KeyUpEvent, _window, cx| {
                let target = this
                    .state
                    .settings
                    .shortcut_overlay_key
                    .trim()
                    .to_ascii_lowercase();
                if target == "always" || target == "off" {
                    return;
                }
                let released = ev.keystroke.key.to_ascii_lowercase();
                let matches = released == target
                    || (target == "ctrl" && released == "control")
                    || (target == "control" && released == "ctrl");
                if matches && this.state.shortcut_overlay_active {
                    this.state.shortcut_overlay_active = false;
                    cx.notify();
                }
            }))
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
                    }
                    return;
                }

                if let Some(target) = this.state.capturing_shortcut {
                    if key.eq_ignore_ascii_case("escape") {
                        this.state.capturing_shortcut = None;
                        cx.notify();
                        return;
                    }
                    if target == ShortcutAction::OverlayHoldKey {
                        let normalized = match key.to_ascii_lowercase().as_str() {
                            "control" | "ctrl" => "ctrl".to_string(),
                            "alt" => "alt".to_string(),
                            "shift" => "shift".to_string(),
                            "platform" | "meta" | "win" | "super" | "printscreen" | "snapshot" => {
                                return;
                            }
                            other => other.to_string(),
                        };
                        this.state.settings.shortcut_overlay_key = normalized;
                        this.state.shortcut_overlay_active = false;
                        this.state.capturing_shortcut = None;
                        this.state.save_settings();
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
                        ShortcutAction::NavigateBack => {
                            this.state.settings.shortcuts.navigate_back = binding;
                        }
                        ShortcutAction::OverlayHoldKey => {}
                    }
                    this.state.capturing_shortcut = None;
                    this.state.save_settings();
                    cx.notify();
                    return;
                }

                let hold_key = this
                    .state
                    .settings
                    .shortcut_overlay_key
                    .trim()
                    .to_ascii_lowercase();
                if !matches!(
                    hold_key.as_str(),
                    "ctrl" | "control" | "alt" | "shift" | "always" | "off"
                ) && !ctrl
                    && !shift
                    && !alt
                    && !platform
                    && !function
                    && key.eq_ignore_ascii_case(&hold_key)
                {
                    if !this.state.shortcut_overlay_active {
                        this.state.shortcut_overlay_active = true;
                        cx.notify();
                    }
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
                } else if KeyboardShortcuts::matches_unreserved(
                    &shortcuts.navigate_back,
                    ctrl,
                    shift,
                    alt,
                    platform,
                    function,
                    key,
                ) && matches!(this.state.screen, Screen::AppDetail(_))
                {
                    this.go_back(cx);
                } else if ctrl && !shift && !alt && !platform && !function {
                    match key {
                        "1" => this.navigate(Screen::Discover, cx),
                        "2" => this.navigate(Screen::Browse, cx),
                        "3" => this.navigate(Screen::Packs, cx),
                        "4" => this.navigate(Screen::Library, cx),
                        "5" => this.navigate(Screen::Startup, cx),
                        "6" => this.navigate(Screen::Updates, cx),
                        "7" => this.navigate(Screen::Queue, cx),
                        "8" => this.navigate(Screen::Settings, cx),
                        "9" => this.navigate(Screen::Support, cx),
                        "0" => this.navigate(Screen::About, cx),
                        "l" => this.navigate(Screen::Logs, cx),
                        _ => {}
                    }
                } else if key.eq_ignore_ascii_case("escape") && this.state.pending_update_plan.is_some()
                {
                    this.state.pending_update_plan = None;
                    cx.notify();
                } else if key.eq_ignore_ascii_case("escape")
                    && this.state.running_conflict_prompt.is_some()
                {
                    this.resolve_running_app_prompt(false, false, cx);
                } else if key.eq_ignore_ascii_case("escape")
                    && this.state.confirm_delete_startup.is_some()
                {
                    this.state.confirm_delete_startup = None;
                    cx.notify();
                } else if key.eq_ignore_ascii_case("escape")
                    && this.state.confirm_delete_startup_batch.is_some()
                {
                    this.state.confirm_delete_startup_batch = None;
                    cx.notify();
                } else if key.eq_ignore_ascii_case("escape")
                    && this.state.uninstall_confirm_prompt.is_some()
                {
                    this.state.uninstall_confirm_prompt = None;
                    cx.notify();
                } else if key.eq_ignore_ascii_case("escape") && this.state.command_palette_open {
                    this.state.command_palette_open = false;
                    this.palette_query.clear();
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                } else if key.eq_ignore_ascii_case("escape")
                    && matches!(this.state.screen, Screen::AppDetail(_))
                {
                    this.go_back(cx);
                } else if key.eq_ignore_ascii_case("escape")
                    && this.state.shortcut_overlay_active
                {
                    this.state.shortcut_overlay_active = false;
                    cx.notify();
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
                                    .when_some(donation_banner, |this, el| {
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
                                        let (anim_id, content) = match &self.state.screen {
                                            Screen::Discover => {
                                                let sidebar_w =
                                                    if self.state.settings.sidebar_collapsed {
                                                        48.0
                                                    } else {
                                                        220.0
                                                    };
                                                let content_w =
                                                    (window.viewport_size().width.as_f32()
                                                        - sidebar_w
                                                        - 64.0)
                                                        .max(320.0);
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
                    &self.palette_query,
                    view.clone(),
                    cx,
                );
                this.child(animate_fade("cmd-palette-anim", reduced, overlay))
            })
            // Pre-Uninstall Confirmation Modal (Restore Point, Silent Fallback, Dry Run, Shared Runtime Warnings)
            .when_some(self.state.uninstall_confirm_prompt.as_ref(), |this, prompt| {
                let count = prompt.targets.len();
                let total_mb = prompt.total_size_kb as f64 / 1024.0;
                let title = if prompt.force_uninstall {
                    format!("Force Uninstall ({count} app{})", if count == 1 { "" } else { "s" })
                } else if count == 1 {
                    format!("Uninstall {}", prompt.targets[0].name)
                } else {
                    format!("Deep Uninstall {count} Selected Apps")
                };
                let app_names = prompt
                    .targets
                    .iter()
                    .take(6)
                    .map(|t| t.name.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                let extra_count = prompt.targets.len().saturating_sub(6);
                let shared_warn = (!prompt.shared_runtime_names.is_empty()).then(|| {
                    format!(
                        "Shared system runtime warning: {} — other apps may depend on this package.",
                        prompt.shared_runtime_names.join(", ")
                    )
                });
                let noremove_warn = (!prompt.no_remove_names.is_empty()).then(|| {
                    format!(
                        "Protected (NoRemove=1): {} — registry entry is marked non-removable.",
                        prompt.no_remove_names.join(", ")
                    )
                });
                let v_cancel = view.clone();
                let v_cancel_btn = view.clone();
                let v_confirm = view.clone();
                let v_t1 = view.clone();
                let v_t2 = view.clone();
                let v_t3 = view.clone();
                let v_t4 = view.clone();
                let v_t5 = view.clone();
                let create_rp = prompt.create_restore_point;
                let silent_fb = prompt.silent_with_interactive_fallback;
                let close_proc = prompt.close_running_processes;
                let scan_left = prompt.scan_leftovers;
                let dry_run = prompt.dry_run;
                let force_mode = prompt.force_uninstall;
                let render_opt = |id: &'static str, label: &'static str, checked: bool, v: Entity<AltairApp>, f: fn(&mut crate::state::UninstallConfirmPrompt)| {
                    h_flex()
                        .id(id)
                        .justify_between()
                        .items_center()
                        .px_3()
                        .py_2()
                        .rounded(px(8.0))
                        .bg(cx.theme().secondary.opacity(0.6))
                        .border_1()
                        .border_color(if checked { cx.theme().accent.opacity(0.45) } else { cx.theme().border })
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            v.update(cx, |app, cx| {
                                if let Some(p) = app.state.uninstall_confirm_prompt.as_mut() {
                                    f(p);
                                    cx.notify();
                                }
                            });
                        })
                        .child(div().text_xs().font_medium().text_color(cx.theme().foreground).child(label))
                        .child(Icon::new(if checked { IconName::Check } else { IconName::Square }).small())
                };

                this.child(
                    div()
                        .id("uninstall-confirm-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.state.uninstall_confirm_prompt = None;
                                cx.notify();
                            });
                        })
                        .child(animate_pop_in(
                            "uninstall-confirm-anim",
                            self.state.effective_reduced_motion(),
                            v_flex()
                                .id("uninstall-confirm-card")
                                .w(px(520.0))
                                .max_w_full()
                                .p_5()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().danger.opacity(0.5))
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(Icon::new(IconName::Trash).small())
                                                .child(div().text_base().font_bold().text_color(cx.theme().foreground).child(title)),
                                        )
                                        .when(total_mb > 0.1, |h| {
                                            h.child(crate::components::badge_pill(
                                                &format!("~{total_mb:.1} MB"),
                                                cx.theme().muted_foreground,
                                                cx.theme().secondary,
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if extra_count > 0 {
                                            format!("{app_names} (+{extra_count} more)")
                                        } else {
                                            app_names
                                        }),
                                )
                                .when_some(shared_warn, |this, msg| {
                                    this.child(
                                        div()
                                            .p_2p5()
                                            .rounded(px(8.0))
                                            .bg(cx.theme().warning.opacity(0.14))
                                            .border_1()
                                            .border_color(cx.theme().warning.opacity(0.5))
                                            .text_xs()
                                            .text_color(cx.theme().warning)
                                            .child(msg),
                                    )
                                })
                                .when_some(noremove_warn, |this, msg| {
                                    this.child(
                                        div()
                                            .p_2p5()
                                            .rounded(px(8.0))
                                            .bg(cx.theme().danger.opacity(0.14))
                                            .border_1()
                                            .border_color(cx.theme().danger.opacity(0.5))
                                            .text_xs()
                                            .text_color(cx.theme().danger)
                                            .child(msg),
                                    )
                                })
                                .child(
                                    v_flex()
                                        .gap_1p5()
                                        .child(render_opt("uc-rp", "Create Windows System Restore Point", create_rp, v_t1, |p| p.create_restore_point = !p.create_restore_point))
                                        .when(!force_mode, |v| {
                                            v.child(render_opt("uc-silent", "Uninstall silently (fallback to interactive if needed)", silent_fb, v_t2, |p| p.silent_with_interactive_fallback = !p.silent_with_interactive_fallback))
                                                .child(render_opt("uc-close", "Close running app processes automatically", close_proc, v_t3, |p| p.close_running_processes = !p.close_running_processes))
                                                .child(render_opt("uc-scan", "Scan for leftovers after uninstall", scan_left, v_t4, |p| p.scan_leftovers = !p.scan_leftovers))
                                        })
                                        .child(render_opt("uc-dry", "Simulate / Dry Run only (no files deleted)", dry_run, v_t5, |p| p.dry_run = !p.dry_run)),
                                )
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            Button::new("uc-cancel")
                                                .outline()
                                                .small()
                                                .label("Cancel")
                                                .on_click(move |_, _, cx| {
                                                    v_cancel_btn.update(cx, |app, cx| {
                                                        app.state.uninstall_confirm_prompt = None;
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("uc-confirm")
                                                .when(!dry_run, |b| b.danger())
                                                .when(dry_run, |b| b.primary())
                                                .small()
                                                .icon(if dry_run { IconName::ScanSearch } else { IconName::Trash })
                                                .label(if dry_run {
                                                    "Run Dry-Run Scan"
                                                } else if force_mode {
                                                    "Scan & Force Remove"
                                                } else {
                                                    "Start Uninstall"
                                                })
                                                .on_click(move |_, window, cx| {
                                                    v_confirm.update(cx, |app, cx| {
                                                        app.confirm_uninstall_modal(window, cx);
                                                    });
                                                }),
                                        ),
                                ),
                        )),
                )
            })
            // Running-App Conflict Modal before manual Update/Uninstall
            .when_some(self.state.running_conflict_prompt.as_ref(), |this, prompt| {
                let proc_list = if prompt.process_names.is_empty() {
                    prompt.app_name.clone()
                } else {
                    prompt.process_names.join(", ")
                };
                let app_name = prompt.app_name.clone();
                let verb = prompt.kind.label().to_lowercase();
                let v_cancel = view.clone();
                let v_anyway = view.clone();
                let v_close_go = view.clone();
                this.child(
                    div()
                        .id("running-conflict-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.resolve_running_app_prompt(false, false, cx);
                            });
                        })
                        .child(animate_pop_in(
                            "running-conflict-anim",
                            self.state.effective_reduced_motion(),
                            v_flex()
                                .id("running-conflict-card")
                                .w(px(480.0))
                                .max_w_full()
                                .p_5()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().warning.opacity(0.6))
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(Icon::new(IconName::TriangleAlert).small())
                                        .child(
                                            div()
                                                .text_base()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(format!("{app_name} is Currently Running")),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "Active process detected ({proc_list}). Some installers hang or fail while the app is open. Would you like Altair to close it before continuing the {verb}?"
                                        )),
                                )
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child({
                                            let v = view.clone();
                                            Button::new("rcp-cancel")
                                                .ghost()
                                                .small()
                                                .label("Cancel")
                                                .on_click(move |_, _, cx| {
                                                    v.update(cx, |app, cx| {
                                                        app.resolve_running_app_prompt(
                                                            false, false, cx,
                                                        );
                                                    });
                                                })
                                        })
                                        .child(
                                            Button::new("rcp-anyway")
                                                .outline()
                                                .small()
                                                .label("Continue Anyway")
                                                .on_click(move |_, _, cx| {
                                                    v_anyway.update(cx, |app, cx| {
                                                        app.resolve_running_app_prompt(
                                                            false, true, cx,
                                                        );
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("rcp-close-update")
                                                .primary()
                                                .small()
                                                .label("Close App & Continue")
                                                .on_click(move |_, _, cx| {
                                                    v_close_go.update(cx, |app, cx| {
                                                        app.resolve_running_app_prompt(
                                                            true, true, cx,
                                                        );
                                                    });
                                                }),
                                        ),
                                ),
                        )),
                )
            })
            // Startup Entry Delete Confirmation Modal
            .when_some(self.state.confirm_delete_startup.clone(), |this, entry| {
                let name = entry.name.clone();
                let loc = entry.location.display_label().to_string();
                let cmd = entry.command.clone();
                let needs_uac = entry.requires_admin() && !altair_pm::is_running_elevated();
                let is_folder = matches!(
                    entry.location,
                    altair_pm::StartupLocation::UserStartupFolder
                        | altair_pm::StartupLocation::CommonStartupFolder
                );
                let v_cancel = view.clone();
                let v_cancel_btn = view.clone();
                let v_confirm = view.clone();
                this.child(
                    div()
                        .id("startup-del-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.state.confirm_delete_startup = None;
                                cx.notify();
                            });
                        })
                        .child(animate_pop_in(
                            "startup-del-anim",
                            self.state.effective_reduced_motion(),
                            v_flex()
                                .id("startup-del-card")
                                .w(px(480.0))
                                .max_w_full()
                                .p_5()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().danger.opacity(0.6))
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(Icon::new(IconName::Trash).small())
                                        .child(
                                            div()
                                                .text_base()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(format!("Remove Startup Entry '{name}'?")),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_folder {
                                            format!(
                                                "Moves shortcut from {loc} to the Windows Recycle Bin and clears StartupApproved state."
                                            )
                                        } else {
                                            format!(
                                                "Permanently removes this startup registration from {loc}. This only stops auto-start; the application itself stays installed."
                                            )
                                        }),
                                )
                                .when(needs_uac, |b| {
                                    b.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().warning)
                                            .child("Machine-scope item — Altair will prompt once for Administrator approval (UAC)."),
                                    )
                                })
                                .child(
                                    div()
                                        .p_2()
                                        .rounded(px(8.0))
                                        .bg(cx.theme().secondary)
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(cmd),
                                )
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            Button::new("st-del-cancel")
                                                .ghost()
                                                .small()
                                                .label("Cancel")
                                                .on_click(move |_, _, cx| {
                                                    v_cancel_btn.update(cx, |app, cx| {
                                                        app.state.confirm_delete_startup = None;
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("st-del-confirm")
                                                .danger()
                                                .small()
                                                .icon(IconName::Trash)
                                                .label("Remove Entry")
                                                .on_click(move |_, _, cx| {
                                                    v_confirm.update(cx, |app, cx| {
                                                        app.confirm_delete_startup_entry(cx);
                                                    });
                                                }),
                                        ),
                                ),
                        )),
                )
            })
            // Batch Startup Cleanup Confirmation Modal
            .when_some(self.state.confirm_delete_startup_batch.as_ref(), |this, (title, entries)| {
                let title_str = title.clone();
                let total_cnt = entries.len();
                let uac_cnt = entries
                    .iter()
                    .filter(|e| e.requires_admin() && !altair_pm::is_running_elevated())
                    .count();
                let preview_rows: Vec<(String, String, String)> = entries
                    .iter()
                    .take(8)
                    .map(|e| {
                        (
                            e.name.clone(),
                            e.location.short_badge().to_string(),
                            e.command.clone(),
                        )
                    })
                    .collect();
                let extra_cnt = total_cnt.saturating_sub(preview_rows.len());
                let v_cancel = view.clone();
                let v_cancel_btn = view.clone();
                let v_confirm = view.clone();
                this.child(
                    div()
                        .id("startup-batch-del-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.state.confirm_delete_startup_batch = None;
                                cx.notify();
                            });
                        })
                        .child(animate_pop_in(
                            "startup-batch-del-anim",
                            self.state.effective_reduced_motion(),
                            v_flex()
                                .id("startup-batch-del-card")
                                .w(px(560.0))
                                .max_w_full()
                                .p_5()
                                .gap_3()
                                .rounded(px(14.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().danger.opacity(0.6))
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(Icon::new(IconName::Trash).small())
                                        .child(
                                            div()
                                                .text_base()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(title_str),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Startup folder shortcuts move safely to the Windows Recycle Bin, and orphaned Registry / Task Scheduler registrations plus StartupApproved markers are removed cleanly. Installed apps and Protected OS/MSIX tasks are untouched."),
                                )
                                .when(uac_cnt > 0, |b| {
                                    b.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().warning)
                                            .child(format!(
                                                "{uac_cnt} entry/entries are Machine-scope (HKLM / System Tasks) — Altair will request one batched UAC prompt."
                                            )),
                                    )
                                })
                                .child(
                                    v_flex()
                                        .gap_1p5()
                                        .p_2p5()
                                        .rounded(px(8.0))
                                        .bg(cx.theme().secondary)
                                        .children(preview_rows.into_iter().map(|(nm, loc, cmd)| {
                                            v_flex()
                                                .gap_0p5()
                                                .child(
                                                    h_flex()
                                                        .gap_1p5()
                                                        .items_center()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_semibold()
                                                                .text_color(cx.theme().foreground)
                                                                .child(nm),
                                                        )
                                                        .child(crate::components::badge_pill(
                                                            &loc,
                                                            cx.theme().muted_foreground,
                                                            cx.theme().popover,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .truncate()
                                                        .child(cmd),
                                                )
                                        }))
                                        .when(extra_cnt > 0, |b| {
                                            b.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(format!("...and {extra_cnt} more entry/entries")),
                                            )
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            Button::new("st-batch-del-cancel")
                                                .outline()
                                                .small()
                                                .label("Cancel")
                                                .on_click(move |_, _, cx| {
                                                    v_cancel_btn.update(cx, |app, cx| {
                                                        app.state.confirm_delete_startup_batch = None;
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("st-batch-del-confirm")
                                                .danger()
                                                .small()
                                                .icon(IconName::Trash)
                                                .label(format!("Remove {total_cnt} Entry(s)"))
                                                .on_click(move |_, _, cx| {
                                                    v_confirm.update(cx, |app, cx| {
                                                        app.confirm_delete_startup_batch_entries(cx);
                                                    });
                                                }),
                                        ),
                                ),
                        )),
                )
            })
            // Bulk Update Plan Preview Modal (P1-3.6)
            .when_some(self.state.pending_update_plan.as_ref(), |this, plan| {
                let selected_count = plan.iter().filter(|e| e.selected).count();
                let uac_count = plan.iter().filter(|e| e.selected && e.expects_uac).count();
                let running_count = plan.iter().filter(|e| e.selected && e.is_running).count();
                let host_count = plan
                    .iter()
                    .filter(|e| e.selected && e.host_change.is_some())
                    .count();
                let v_cancel = view.clone();
                let v_all = view.clone();
                let v_skip_run = view.clone();
                let v_close_run = view.clone();
                let v_confirm = view.clone();
                let reduced = self.state.effective_reduced_motion();

                this.child(
                    div()
                        .id("update-plan-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000_00B8))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(move |_, _, cx| {
                            v_cancel.update(cx, |app, cx| {
                                app.state.pending_update_plan = None;
                                cx.notify();
                            });
                        })
                        .child(animate_pop_in(
                            "update-plan-anim",
                            reduced,
                            v_flex()
                                .id("update-plan-card")
                                .w(px(680.0))
                                .max_w_full()
                                .max_h(px(620.0))
                                .p_5()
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
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(Icon::new(IconName::ArrowUp).small())
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(format!(
                                                            "Review Update Plan ({selected_count} of {})",
                                                            plan.len()
                                                        )),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .child(badge_pill(
                                                    &if uac_count > 0 {
                                                        format!("{uac_count} UAC Admin")
                                                    } else {
                                                        "No UAC Required".to_string()
                                                    },
                                                    if uac_count > 0 {
                                                        cx.theme().warning
                                                    } else {
                                                        cx.theme().success
                                                    },
                                                    cx.theme().secondary,
                                                ))
                                                .when(running_count > 0, |b| {
                                                    b.child(badge_pill(
                                                        &format!("{running_count} Running"),
                                                        cx.theme().warning,
                                                        cx.theme().warning.opacity(0.16),
                                                    ))
                                                })
                                                .when(host_count > 0, |b| {
                                                    b.child(badge_pill(
                                                        &format!("{host_count} Host Changed"),
                                                        cx.theme().danger,
                                                        cx.theme().danger.opacity(0.16),
                                                    ))
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Review scopes, UAC expectations, running apps, and installer host changes before queueing. Deselect any app you want to skip."),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_h(px(120.0))
                                        .max_h(px(360.0))
                                        .overflow_y_scrollbar()
                                        .gap_1p5()
                                        .children(plan.iter().enumerate().map(|(idx, entry)| {
                                            let v_chk = view.clone();
                                            let scope_lbl = match entry.scope {
                                                Some(InstallScope::Machine) => "Machine",
                                                Some(InstallScope::User) => "User",
                                                None => "Default",
                                            };
                                            let row_hover_border = cx.theme().primary.opacity(0.45);
                                            div()
                                                .id(SharedString::from(format!("upd-plan-row-{idx}")))
                                                .p_2p5()
                                                .rounded(px(8.0))
                                                .bg(cx.theme().secondary.opacity(if entry.selected { 1.0 } else { 0.45 }))
                                                .border_1()
                                                .border_color(if entry.special_note.is_some() || entry.host_change.is_some() {
                                                    cx.theme().warning.opacity(0.45)
                                                } else {
                                                    cx.theme().border
                                                })
                                                .hover(move |s| s.border_color(row_hover_border))
                                                .child(
                                                    h_flex()
                                                        .gap_2p5()
                                                        .items_start()
                                                        .child(
                                                            Checkbox::new(SharedString::from(format!(
                                                                "upd-plan-chk-{idx}"
                                                            )))
                                                            .checked(entry.selected)
                                                            .on_click(move |val, _, cx| {
                                                                let checked = *val;
                                                                v_chk.update(cx, |app, cx| {
                                                                    if let Some(list) = app.state.pending_update_plan.as_mut()
                                                                        && let Some(row) = list.get_mut(idx)
                                                                    {
                                                                        row.selected = checked;
                                                                    }
                                                                    cx.notify();
                                                                });
                                                            }),
                                                        )
                                                        .child(
                                                            v_flex()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .gap_1()
                                                                .child(
                                                                    h_flex()
                                                                        .gap_1p5()
                                                                        .items_center()
                                                                        .flex_wrap()
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .font_semibold()
                                                                                .text_color(cx.theme().foreground)
                                                                                .child(entry.app_name.clone()),
                                                                        )
                                                                        .child(badge_pill(
                                                                            &format!(
                                                                                "{} -> {}",
                                                                                entry.installed_version,
                                                                                entry.available_version
                                                                            ),
                                                                            cx.theme().primary,
                                                                            cx.theme().primary.opacity(0.14),
                                                                        ))
                                                                        .child(badge_pill(
                                                                            entry.source.display_name(),
                                                                            cx.theme().muted_foreground,
                                                                            cx.theme().popover,
                                                                        ))
                                                                        .when(entry.update_source != entry.source, |b| {
                                                                            b.child(badge_pill(
                                                                                &format!("Update via {}", entry.update_source.display_name()),
                                                                                cx.theme().primary,
                                                                                cx.theme().primary.opacity(0.14),
                                                                            ))
                                                                        })
                                                                        .child(badge_pill(
                                                                            scope_lbl,
                                                                            cx.theme().muted_foreground,
                                                                            cx.theme().popover,
                                                                        ))
                                                                        .when(entry.expects_uac, |b| {
                                                                            b.child(badge_pill(
                                                                                "UAC Admin",
                                                                                cx.theme().warning,
                                                                                cx.theme().warning.opacity(0.16),
                                                                            ))
                                                                        })
                                                                        .when(entry.is_running, |b| {
                                                                            b.child(badge_pill(
                                                                                "Running",
                                                                                cx.theme().warning,
                                                                                cx.theme().warning.opacity(0.16),
                                                                            ))
                                                                        })
                                                                        .when_some(entry.host_change.as_ref(), |b, hc| {
                                                                            b.child(badge_pill(
                                                                                &format!("Host: {} -> {}", hc.old_host, hc.new_host),
                                                                                cx.theme().danger,
                                                                                cx.theme().danger.opacity(0.16),
                                                                            ))
                                                                        })
                                                                        .when(entry.location_locked, |b| {
                                                                            b.child(badge_pill(
                                                                                "Location Locked",
                                                                                cx.theme().success,
                                                                                cx.theme().success.opacity(0.16),
                                                                            ))
                                                                        })
                                                                        .when(entry.location_preserved && !entry.location_locked, |b| {
                                                                            b.child(badge_pill(
                                                                                "Location Preserved",
                                                                                cx.theme().accent,
                                                                                cx.theme().accent.opacity(0.14),
                                                                            ))
                                                                        }),
                                                                )
                                                                .when_some(entry.target_location.as_ref(), |b, loc| {
                                                                    b.child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(cx.theme().muted_foreground)
                                                                            .truncate()
                                                                            .child(format!("Target folder: {loc}")),
                                                                    )
                                                                })
                                                                .when_some(entry.special_note.as_ref(), |b, note| {
                                                                    b.child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(cx.theme().warning)
                                                                            .child(note.clone()),
                                                                    )
                                                                }),
                                                        ),
                                                )
                                        })),
                                )
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_2()
                                        .pt_1()
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .child(
                                                    Button::new("upd-plan-sel-all")
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Select All")
                                                        .on_click(move |_, _, cx| {
                                                            v_all.update(cx, |app, cx| {
                                                                if let Some(list) = app.state.pending_update_plan.as_mut() {
                                                                    for row in list {
                                                                        row.selected = true;
                                                                    }
                                                                }
                                                                cx.notify();
                                                            });
                                                        }),
                                                )
                                                .when(running_count > 0, |b| {
                                                    b.child(
                                                        Button::new("upd-plan-skip-run")
                                                            .ghost()
                                                            .xsmall()
                                                            .label("Skip Running")
                                                            .on_click(move |_, _, cx| {
                                                                v_skip_run.update(cx, |app, cx| {
                                                                    if let Some(list) = app.state.pending_update_plan.as_mut() {
                                                                        for row in list {
                                                                            if row.is_running {
                                                                                row.selected = false;
                                                                            }
                                                                        }
                                                                    }
                                                                    cx.notify();
                                                                });
                                                            }),
                                                    )
                                                }),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .child({
                                                    let v_close = view.clone();
                                                    Button::new("upd-plan-cancel")
                                                        .ghost()
                                                        .small()
                                                        .label("Cancel")
                                                        .on_click(move |_, _, cx| {
                                                            v_close.update(cx, |app, cx| {
                                                                app.state.pending_update_plan = None;
                                                                cx.notify();
                                                            });
                                                        })
                                                })
                                                .when(running_count > 0, |b| {
                                                    b.child(
                                                        Button::new("upd-plan-close-run")
                                                            .danger()
                                                            .small()
                                                            .disabled(selected_count == 0)
                                                            .icon(IconName::Power)
                                                            .label(format!(
                                                                "Close Running & Confirm ({selected_count})"
                                                            ))
                                                            .on_click(move |_, _, cx| {
                                                                v_close_run.update(cx, |app, cx| {
                                                                    app.confirm_update_plan_closing_running(cx);
                                                                });
                                                            }),
                                                    )
                                                })
                                                .child(
                                                    Button::new("upd-plan-confirm")
                                                        .primary()
                                                        .small()
                                                        .disabled(selected_count == 0)
                                                        .icon(IconName::ArrowUp)
                                                        .label(format!("Confirm & Queue ({selected_count})"))
                                                        .on_click(move |_, window, cx| {
                                                            v_confirm.update(cx, |app, cx| {
                                                                app.confirm_update_plan(window, cx);
                                                            });
                                                        }),
                                                ),
                                        ),
                                ),
                        )),
                )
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
                        .child(animate_pop_in(
                            "lightbox-card-anim",
                            self.state.effective_reduced_motion(),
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
                        )),
                )
            })
    }
}
