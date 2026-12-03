use crate::components::{altair_logo, animate_enter, animate_fade};
use crate::media::{
    cache_files_need_refresh, dir_size_bytes, extract_screenshot_urls, validate_image_bytes,
};
use crate::state::{
    AltairState, MediaSource, Screen, SelfUpdateStatus, ShortcutAction, winget_hit_to_catalog_app,
};
use crate::theme_loader::{apply_theme, find_theme};
use crate::tray::{TrayController, TrayEvent};
use crate::views;
use altair_core::{
    AltairBundle, AltairThemeDef, BackdropMode, BundleAppEntry, CatalogApp, KeyboardShortcuts,
    PackageSourceKind, QueueTask, QueueTaskKind, QueueTaskStatus, SelfUpdateMode, UpdateMode,
    delete_custom_pack, load_custom_packs, save_custom_pack,
};
use altair_pm::{
    ChocoProvider, ElevatedBatchEvent, ElevatedCommandSpec, InstallRequest, PackageProvider,
    ProgressEvent, ScoopProvider, SelfUpdateRelease, WingetProvider,
};
use chrono::{Local, Utc};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
    SidebarToggleButton,
};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, TitleBar, WindowExt as _, h_flex, v_flex,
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
    queue_paused_flag: Arc<AtomicBool>,
    cancel_flags: HashMap<u64, Arc<AtomicBool>>,
    window_handle: AnyWindowHandle,
    main_hwnd: Option<isize>,
    tray: TrayController,
    quitting: bool,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl AltairApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = AltairState::bootstrap().expect("Failed to initialize Altair state");

        let theme = find_theme(&state.themes, &state.settings.theme_name).clone();
        apply_theme(
            &theme,
            state.settings.backdrop,
            state.settings.sync_windows_accent,
            Some(window),
            cx,
        );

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

        let mut subscriptions = Vec::new();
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

        cx.spawn(async move |this, cx| {
            while let Some(ev) = tray_rx.recv().await {
                let _ = this.update(cx, |app, cx| match ev {
                    TrayEvent::ShowWindow => app.restore_from_tray(cx),
                    TrayEvent::CheckUpdates => {
                        app.restore_from_tray(cx);
                        app.navigate(Screen::Updates, cx);
                        app.refresh_installed_inventory(true, cx);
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
            queue_paused_flag: Arc::new(AtomicBool::new(false)),
            cancel_flags: HashMap::new(),
            window_handle: window.window_handle(),
            main_hwnd,
            tray,
            quitting: false,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };

        // Kick off background WinGet inventory, icon caching & auto-update scheduler
        // (screenshots are fetched lazily on-demand when opening App Detail)
        app.refresh_installed_inventory_with_options(false, true, cx);
        if app.state.settings.auto_fetch_icons {
            app.prefetch_catalog_icons(cx);
        }
        if app.state.settings.self_update_mode != SelfUpdateMode::Manual {
            app.check_for_self_update(false, cx);
        }
        app.start_auto_update_scheduler(cx);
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
            if self.state.settings.auto_fetch_screenshots {
                self.fetch_app_screenshots(&app, false, cx);
            }
        }
        self.navigate(Screen::AppDetail(slug.to_string()), cx);
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        let target = match &self.state.previous_screen {
            Screen::AppDetail(_) => Screen::Discover,
            other => other.clone(),
        };
        self.state.screen = target;
        cx.notify();
    }

    pub fn select_theme(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let def = find_theme(&self.state.themes, name).clone();
        self.state.settings.theme_name = def.name.clone();
        apply_theme(
            &def,
            self.state.settings.backdrop,
            self.state.settings.sync_windows_accent,
            Some(window),
            cx,
        );
        self.state.save_settings();
        cx.notify();
    }

    pub fn set_backdrop(
        &mut self,
        mode: BackdropMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.settings.backdrop = mode;
        let def = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        apply_theme(
            &def,
            mode,
            self.state.settings.sync_windows_accent,
            Some(window),
            cx,
        );
        self.state.save_settings();
        cx.notify();
    }

    pub fn set_sync_windows_accent(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.settings.sync_windows_accent = enabled;
        let def = find_theme(&self.state.themes, &self.state.settings.theme_name).clone();
        apply_theme(
            &def,
            self.state.settings.backdrop,
            enabled,
            Some(window),
            cx,
        );
        self.state.save_settings();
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
                    let _ = this.update_in(window, |_, win, cx| {
                        win.push_notification(format!("Could not read theme file: {err}"), cx);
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
                            win.push_notification(format!("Failed to save theme: {err}"), cx);
                            return;
                        }
                        app.state.themes =
                            crate::theme_loader::load_all_themes(&app.state.paths.themes_dir());
                        app.select_theme(&parsed.name, win, cx);
                        win.push_notification(
                            format!("Imported and activated theme '{}'", parsed.name),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |_, win, cx| {
                        win.push_notification(format!("Invalid .toml theme: {err}"), cx);
                    });
                }
            }
            Some(())
        })
        .detach();
    }

    pub fn toggle_pin(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self
            .state
            .settings
            .pinned_packages
            .iter()
            .position(|p| p.eq_ignore_ascii_case(key))
        {
            self.state.settings.pinned_packages.remove(pos);
        } else {
            self.state.settings.pinned_packages.push(key.to_string());
        }
        self.state.sync_installed_flags();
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
            self.state
                .settings
                .skipped_versions
                .push((pkg_id.to_string(), version.to_string()));
            self.state.save_settings();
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
            self.state
                .settings
                .ignored_packages
                .push(pkg_id.to_string());
            self.state.sync_installed_flags();
            self.state.save_settings();
        }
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
                    match std::fs::remove_dir_all(&entry.path) {
                        Ok(()) => removed += 1,
                        Err(err) => {
                            errors.push(format!("{}: {err}", entry.path.display()));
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

        let win_handle = window.window_handle();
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
                    app.state.status_banner = Some(msg.clone());
                    let _ = win_handle.update(cx, |_, win, cx| {
                        win.push_notification(msg, cx);
                    });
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AltairBundle> {
        let raw_name = self.pack_name_input.read(cx).value().trim().to_string();
        let name = if raw_name.is_empty() {
            "My Custom Pack".to_string()
        } else {
            raw_name
        };
        if self.state.pack_draft_apps.is_empty() {
            window.push_notification("Add at least one app before saving your pack.", cx);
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
                window.push_notification(
                    format!(
                        "Saved custom pack '{}' ({} apps).",
                        pack.meta.name,
                        pack.apps.len()
                    ),
                    cx,
                );
                cx.notify();
                Some(pack)
            }
            Err(err) => {
                window.push_notification(format!("Failed to save custom pack: {err}"), cx);
                None
            }
        }
    }

    pub fn delete_custom_pack_by_id(
        &mut self,
        pack_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = delete_custom_pack(&self.state.paths.packs_dir(), pack_id) {
            window.push_notification(format!("Failed to delete pack: {err}"), cx);
            return;
        }
        self.state.custom_packs = load_custom_packs(&self.state.paths.packs_dir());
        window.push_notification("Removed custom pack.", cx);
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
                    let _ = this.update_in(window, |_, win, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path_str.clone()));
                        win.push_notification(
                            format!(
                                "Saved '{}' ({} apps) to {path_str}",
                                pack.meta.name,
                                pack.apps.len()
                            ),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |_, win, cx| {
                        win.push_notification(format!("Failed to save pack file: {err}"), cx);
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
            prompt: Some("Select Altair Pack or Snapshot (.toml)".into()),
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
                            win.push_notification(
                                format!(
                                    "Imported '{}' ({} apps) — ready to install in one click.",
                                    bundle.meta.name,
                                    bundle.apps.len()
                                ),
                                cx,
                            );
                        }
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |_, win, cx| {
                        win.push_notification(format!("Failed to import pack file: {err}"), cx);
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
        let mut queued = 0usize;
        for entry in &bundle.apps {
            let already_installed = self.state.installed.iter().any(|i| {
                i.winget_id
                    .as_deref()
                    .is_some_and(|id| id.eq_ignore_ascii_case(&entry.package_id))
                    || i.id.eq_ignore_ascii_case(&entry.package_id)
            });
            if include_installed || !already_installed {
                self.enqueue_package_op(
                    entry.slug.clone(),
                    entry.name.clone(),
                    entry.package_id.clone(),
                    entry.source,
                    QueueTaskKind::Install,
                    false,
                    window,
                    cx,
                );
                queued += 1;
            }
        }
        if queued == 0 {
            window.push_notification(
                format!("All apps in '{}' are already installed.", bundle.meta.name),
                cx,
            );
        } else {
            window.push_notification(
                format!("Queued {queued} app(s) from '{}'.", bundle.meta.name),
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
                    let _ = this.update_in(window, |_, win, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path_str.clone()));
                        win.push_notification(
                            format!("Exported {} apps to {path_str}", bundle.apps.len()),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |_, win, cx| {
                        win.push_notification(format!("Bundle export failed: {err}"), cx);
                    });
                }
            }
            Some(())
        })
        .detach();
    }

    pub fn relaunch_elevated(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match altair_pm::relaunch_as_admin() {
            Ok(()) => self.quit_app(cx),
            Err(err) => window.push_notification(format!("Elevation failed: {err}"), cx),
        }
    }

    pub fn launch_app_from_library(
        &mut self,
        install_location: Option<String>,
        app_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = altair_pm::launch_installed_app(install_location.as_deref(), &app_name) {
            window.push_notification(err.to_string(), cx);
        }
    }

    pub fn clear_app_cache(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        window.push_notification(format!("Cleared {freed_mb:.2} MB of cached files."), cx);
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

    pub fn apply_proxy_setting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.proxy_url_input.read(cx).value().trim().to_string();
        self.state.settings.proxy_url = (!raw.is_empty()).then_some(raw.clone());
        self.state.http = crate::state::build_http_client(self.state.settings.proxy_url.as_deref());
        self.state.save_settings();
        window.push_notification(
            if raw.is_empty() {
                "Cleared HTTP proxy setting.".to_string()
            } else {
                format!("Configured HTTP proxy: {raw}")
            },
            cx,
        );
        cx.notify();
    }

    pub fn save_install_hooks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pre = self.pre_hook_input.read(cx).value().trim().to_string();
        let post = self.post_hook_input.read(cx).value().trim().to_string();
        self.state.settings.pre_install_hook = (!pre.is_empty()).then_some(pre);
        self.state.settings.post_install_hook = (!post.is_empty()).then_some(post);
        self.state.save_settings();
        window.push_notification("Saved pre/post-install hooks.", cx);
        cx.notify();
    }

    pub fn set_queue_paused(&mut self, paused: bool, cx: &mut Context<Self>) {
        self.state.queue_paused = paused;
        self.queue_paused_flag.store(paused, Ordering::Relaxed);
        cx.notify();
    }

    pub fn rollback_task(&mut self, task_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.state.queue.iter().find(|q| q.id == task_id).cloned() else {
            return;
        };
        let Some(prev_ver) = task.previous_version.clone() else {
            window.push_notification("No previous version recorded for rollback.", cx);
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
        window.push_notification(
            format!("Queued rollback for {} to v{prev_ver}.", task.app_name),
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
            let res = WingetProvider::new().list_versions(&id_bg).await;
            let _ = tx.send((id_bg, res));
        });
        cx.spawn(async move |this, cx| {
            if let Ok((pkg, res)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_versions = None;
                    if let Ok(versions) = res {
                        app.state.available_versions.insert(pkg, versions);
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
            window.push_notification("Paste a GitHub Gist URL or raw .toml bundle URL.", cx);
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
                        .find(|(name, _)| name.ends_with(".toml"))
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
                AltairBundle::from_toml(&toml_text).map_err(Into::into)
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
                                win.push_notification(
                                    format!(
                                        "Loaded bundle '{}' ({} apps) from Gist/URL.",
                                        bundle.meta.name,
                                        bundle.apps.len()
                                    ),
                                    cx,
                                );
                            }
                        }
                        Err(err) => {
                            win.push_notification(format!("Gist restore failed: {err}"), cx);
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
            for (slug, url) in targets {
                let Ok(resp) = http.get(&url).send().await else {
                    continue;
                };
                if !resp.status().is_success() {
                    continue;
                }
                let Ok(bytes) = resp.bytes().await else {
                    continue;
                };
                // Validate PNG magic header before persisting for safe GPUI rendering.
                if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() <= 512 * 1024 {
                    let dest = icons_dir.join(format!("{slug}.png"));
                    if std::fs::write(&dest, &bytes).is_ok() {
                        let _ = tx.send((slug, dest));
                    }
                }
            }
        });

        cx.spawn(async move |this, cx| {
            while let Some((slug, path)) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    app.state.icon_paths.insert(slug, path);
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

    fn maybe_apply_auto_update_policy(&mut self, cx: &mut Context<Self>) {
        self.state.refresh_guard_status();
        let mode = self.state.settings.update_mode;
        if mode == UpdateMode::Manual {
            return;
        }

        let pending = self.state.actionable_updates();
        if pending.is_empty() {
            return;
        }

        if !self.state.guard_status.is_clear() {
            self.state.status_banner = Some(format!(
                "Auto-updates paused by Smart Guard: {}",
                self.state.guard_status.summary_reasons()
            ));
            return;
        }

        match mode {
            UpdateMode::Manual => {}
            UpdateMode::Notify => {
                let count = pending.len();
                self.notify_user(
                    "Updates Available",
                    &format!("{count} app update(s) ready in Updates."),
                    cx,
                );
            }
            UpdateMode::SilentAuto => {
                let is_elevated = altair_pm::is_running_elevated();
                let mut to_queue = Vec::new();
                let mut skipped_running = 0usize;
                let mut skipped_admin = 0usize;
                for app in pending {
                    if self.state.active_task_for_installed(app).is_some() {
                        continue;
                    }
                    let pkg_id = app.winget_id.clone().unwrap_or_else(|| app.id.clone());
                    let failed_previously = self
                        .state
                        .queue
                        .iter()
                        .find(|t| {
                            t.kind == QueueTaskKind::Update
                                && t.package_id.eq_ignore_ascii_case(&pkg_id)
                        })
                        .is_some_and(|latest| latest.status == QueueTaskStatus::Failed);
                    if failed_previously {
                        continue;
                    }
                    if self.state.is_installed_app_running(app) {
                        skipped_running += 1;
                        continue;
                    }
                    if !is_elevated && app.requires_admin_msi_upgrade() {
                        skipped_admin += 1;
                        continue;
                    }
                    let prev_ver =
                        (!app.installed_version.is_empty()).then(|| app.installed_version.clone());
                    to_queue.push((
                        app.catalog_slug.clone(),
                        app.name.clone(),
                        pkg_id,
                        app.source,
                        prev_ver,
                        app.install_scope,
                    ));
                }
                let queued = to_queue.len();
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
                if queued > 0 || skipped_running > 0 || skipped_admin > 0 {
                    let mut parts = Vec::new();
                    if queued > 0 {
                        parts.push(format!("queued {queued} app(s)"));
                    }
                    if skipped_running > 0 {
                        parts.push(format!("skipped {skipped_running} running"));
                    }
                    if skipped_admin > 0 {
                        parts.push(format!(
                            "skipped {skipped_admin} All-Users MSI needing Admin UAC"
                        ));
                    }
                    let msg = format!("Auto-update {}.", parts.join("; "));
                    self.state.status_banner = Some(msg.clone());
                    self.notify_user("Auto-Update", &msg, cx);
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
                            app.state.status_banner = Some(format!(
                                "Altair v{} is up to date.",
                                env!("CARGO_PKG_VERSION")
                            ));
                        }
                    }
                    Err(err) => {
                        app.state.self_update = if manual {
                            SelfUpdateStatus::Failed(err.clone())
                        } else {
                            SelfUpdateStatus::Idle
                        };
                        if manual {
                            app.state.status_banner =
                                Some(format!("Self-update check failed: {err}"));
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
                        app.state.status_banner =
                            Some(format!("Self-update download failed: {err}"));
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Launches the downloaded self-update helper and quits Altair so the replacement succeeds.
    pub fn apply_self_update_and_restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                window.push_notification(msg, cx);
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

    /// Shows an in-app toast when Altair is open in the foreground, or a Windows notification when in the background.
    pub fn notify_user(&self, title: &str, message: &str, cx: &mut App) {
        if !self.state.settings.toast_notifications {
            return;
        }
        let in_foreground = self
            .main_hwnd
            .map(crate::tray::is_window_open_and_foreground)
            .unwrap_or(false);
        if in_foreground {
            let msg_owned = message.to_string();
            let _ = self.window_handle.update(cx, |_, window, cx| {
                window.push_notification(msg_owned, cx);
            });
        } else if !crate::notifications::show_windows_toast(title, message) {
            self.tray.show_notification(title, message);
        }
    }

    /// Sends a sample notification immediately when testing notification settings.
    pub fn send_test_notification(&self, cx: &mut App) {
        let msg = "Notifications are active in Windows Notification Center.";
        if !crate::notifications::show_windows_toast("Altair App Store", msg) {
            self.tray.show_notification("Altair App Store", msg);
        }
        let _ = self.window_handle.update(cx, |_, window, cx| {
            window.push_notification(msg, cx);
        });
    }

    /// Hides the main window silently into the Windows System Tray.
    pub fn hide_to_tray(&mut self, window: &mut Window) {
        if let Some(hwnd) = self.main_hwnd {
            crate::tray::hide_main_window(hwnd);
        } else {
            window.minimize_window();
        }
    }

    /// Restores and activates the main window from the Windows System Tray.
    pub fn restore_from_tray(&mut self, cx: &mut Context<Self>) {
        if let Some(hwnd) = self.main_hwnd {
            crate::tray::restore_main_window(hwnd);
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
            self.state.status_banner =
                Some(format!("Failed to update Windows startup entry: {err}"));
        } else {
            self.state.status_banner = Some(if enabled {
                "Enabled auto-start when signing in to Windows.".to_string()
            } else {
                "Disabled auto-start at Windows sign-in.".to_string()
            });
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
                QueueTaskKind::Update,
                false,
                window,
                cx,
            );
        }
        if count > 0 {
            window.push_notification(format!("Queued updates for {count} selected app(s)."), cx);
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
            window.push_notification(format!("Queued uninstall for {count} selected app(s)."), cx);
        }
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
            let mut wg_upds = Vec::new();

            if use_winget {
                let wg = WingetProvider::new();
                if wg.is_available().await {
                    extra_installed.extend(wg.list_installed().await.unwrap_or_default());
                    wg_upds = wg.list_updates().await.unwrap_or_default();
                }
            }
            if use_scoop {
                let scoop = ScoopProvider::new();
                if scoop.is_available().await {
                    extra_installed.extend(scoop.list_installed().await.unwrap_or_default());
                }
            }
            if use_choco {
                let choco = ChocoProvider::new();
                if choco.is_available().await {
                    extra_installed.extend(choco.list_installed().await.unwrap_or_default());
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
                wg_upds.clone(),
                reg,
                &curated,
            );
            let _ = tx.send((merged, wg_upds, guards, procs));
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
                    let tip = if upd_count > 0 {
                        format!("Altair App Store — {upd_count} update(s) ready")
                    } else {
                        "Altair App Store — Up to date".to_string()
                    };
                    app.tray.set_tooltip(&tip);
                    if manual {
                        app.state.status_banner = Some(format!(
                            "Refreshed inventory: {} installed apps, {} pending update(s).",
                            app.state.installed.len(),
                            upd_count
                        ));
                    } else if allow_auto_policy {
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
                            app.state.status_banner = Some(format!(
                                "Imported {count} packages from WinGet source2.msix"
                            ));
                        }
                        Err(err) => {
                            app.state.status_banner =
                                Some(format!("WinGet index sync failed: {err}"));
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
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_release = None;
                    if let Ok(info) = res {
                        app.state.release_notes.insert(slug_owned, info);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn install_pack(&mut self, slugs: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let mut count = 0usize;
        for slug in slugs {
            if let Some(app) = self.resolve_catalog_app(slug)
                && self.state.find_installed_for_app(&app).is_none()
            {
                self.enqueue_install_app(&app, false, false, window, cx);
                count += 1;
            }
        }
        if count == 0 {
            window.push_notification("All apps in this Starter Pack are already installed.", cx);
        } else {
            window.push_notification(format!("Queued {count} app(s) from Starter Pack"), cx);
        }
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
        self.enqueue_package_op(
            Some(app.slug.clone()),
            app.name.clone(),
            package_id,
            source,
            QueueTaskKind::Install,
            false,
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
            window.push_notification(format!("No supported package source for {}", app.name), cx);
            return;
        };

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
            window.push_notification(format!("No supported package source for {}", app.name), cx);
            return;
        };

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

    pub fn enqueue_update_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        self.enqueue_detected_upgrades(pending, window, cx);
    }

    /// Enqueues updates using auto-detected install scope (`All Users` vs `Per-User`).
    /// All-Users MSI updates batch automatically into a single UAC prompt when not elevated
    /// instead of hitting predictable MSI exit code `1603`.
    fn enqueue_detected_upgrades(
        &mut self,
        items: Vec<PendingUpgradeItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_elevated = altair_pm::is_running_elevated();
        let mut elevated_batch: Vec<QueueTask> = Vec::new();
        for item in items {
            let inst = self.state.find_installed_by_package_id(&item.package_id);
            let detected_scope = inst.and_then(|a| a.install_scope);
            let needs_admin_msi =
                !is_elevated && inst.is_some_and(|a| a.requires_admin_msi_upgrade());
            if needs_admin_msi && !matches!(item.source, PackageSourceKind::Scoop) {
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
            self.enqueue_tasks_elevated(elevated_batch, window, cx);
        }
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
            && (inst.is_some_and(|a| a.requires_admin_msi_upgrade())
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
        self.enqueue_tasks_elevated(vec![task], window, cx);
    }

    /// Retries all unique failed tasks sequentially under a single UAC elevation prompt.
    pub fn retry_all_failed_as_admin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let failed: Vec<QueueTask> = self.state.failed_tasks().into_iter().cloned().collect();
        if failed.is_empty() {
            window.push_notification("No failed tasks in the Queue to retry.", cx);
            return;
        }
        self.enqueue_tasks_elevated(failed, window, cx);
    }

    fn enqueue_tasks_elevated(
        &mut self,
        source_tasks: Vec<QueueTask>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scope = self.state.settings.install_scope;
        let arch = self.state.settings.target_arch;
        let custom_dir = self.state.settings.custom_install_dir.clone();

        let mut queued_tasks: Vec<(u64, String, QueueTaskKind, ElevatedCommandSpec)> = Vec::new();
        for task in source_tasks {
            if self.state.queue.iter().any(|q| {
                q.status.is_active()
                    && q.kind == task.kind
                    && q.package_id.eq_ignore_ascii_case(&task.package_id)
            }) {
                continue;
            }
            let inst = self.state.find_installed_by_package_id(&task.package_id);
            let detected_scope = inst.and_then(|a| a.install_scope);
            let detected_msi = inst.is_some_and(|a| a.is_msi());
            let spec = build_elevated_command_spec(
                &task,
                scope,
                detected_scope,
                detected_msi,
                arch,
                custom_dir.clone(),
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
            window.push_notification("Selected tasks are already running in Queue.", cx);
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
        let (tx, mut rx) = mpsc::unbounded_channel::<ElevatedBatchEvent>();
        rt.spawn(async move {
            altair_pm::run_elevated_batch(specs, tx).await;
        });

        cx.spawn(async move |this, cx| {
            let mut succeeded = 0usize;
            let mut failed = 0usize;
            let mut last_error: Option<String> = None;

            while let Some(ev) = rx.recv().await {
                match ev {
                    ElevatedBatchEvent::Started(idx) => {
                        if let Some((tid, _, _)) = meta.get(idx) {
                            let tid = *tid;
                            let _ = this.update(cx, |app, cx| {
                                if let Some(t) = app.state.queue.iter_mut().find(|q| q.id == tid) {
                                    t.status = QueueTaskStatus::Installing;
                                    t.logs.push(
                                        "[admin] Running with Administrator privileges..."
                                            .to_string(),
                                    );
                                }
                                cx.notify();
                            });
                        }
                    }
                    ElevatedBatchEvent::Output(idx, pev) => {
                        if let Some((tid, _, _)) = meta.get(idx) {
                            let tid = *tid;
                            let _ = this.update(cx, |app, cx| {
                                if let Some(t) = app.state.queue.iter_mut().find(|q| q.id == tid) {
                                    apply_progress_event_to_task(t, pev);
                                }
                                cx.notify();
                            });
                        }
                    }
                    ElevatedBatchEvent::Finished { index, result } => {
                        if let Some((tid, name, kind)) = meta.get(index).cloned() {
                            match &result {
                                Ok(()) => succeeded += 1,
                                Err(e) => {
                                    failed += 1;
                                    last_error =
                                        Some(format!("{} failed for {name}: {e}", kind.label()));
                                }
                            }
                            let _ = this.update(cx, |app, cx| {
                                if let Some(t) = app.state.queue.iter_mut().find(|q| q.id == tid) {
                                    t.finished_at = Some(Utc::now());
                                    t.speed_mbps = None;
                                    match &result {
                                        Ok(()) => {
                                            t.status = QueueTaskStatus::Completed;
                                            t.progress = 100.0;
                                        }
                                        Err(e) => {
                                            t.status = QueueTaskStatus::Failed;
                                            t.error = Some(e.to_string());
                                        }
                                    }
                                }
                                cx.notify();
                            });
                        }
                    }
                }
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
                app.state.status_banner = Some(summary.clone());
                app.refresh_installed_inventory(false, cx);
                app.notify_user("Altair Admin Retry", &summary, cx);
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
            self.state.status_banner = Some(format!(
                "{} is already queued or running for {app_name}.",
                kind.label()
            ));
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
        let scope = self.state.settings.install_scope;
        let arch = self.state.settings.target_arch;
        let clean_scan = self.state.settings.clean_uninstall_scan;
        let custom_location =
            override_location.or_else(|| self.state.settings.custom_install_dir.clone());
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
                        interactive,
                        custom_location,
                        custom_args,
                        version,
                    };

                    let op_fut = async {
                        if let Some(script) = pre_hook.as_deref() {
                            altair_pm::run_install_hook(
                                script,
                                &app_name_bg,
                                &package_id,
                                "pre",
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
                                                scope_override.unwrap_or(scope),
                                                prog_tx.clone(),
                                            )
                                            .await?
                                        } else {
                                            p.upgrade_with_options(
                                                &package_id,
                                                scope_override,
                                                force_allusers,
                                                false,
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
                        if let Some(script) = post_hook.as_deref() {
                            altair_pm::run_install_hook(
                                script,
                                &app_name_bg,
                                &package_id,
                                "post",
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
                while let Ok(ev) = rx.try_recv() {
                    let _ = this.update(cx, |app, cx| {
                        if let Some(t) = app.state.queue.iter_mut().find(|q| q.id == task_id) {
                            apply_progress_event_to_task(t, ev);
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
                                            app.state.status_banner = Some(msg.clone());
                                            toast_msg = Some(msg);
                                            app.refresh_installed_inventory(false, cx);
                                        }
                                        Err(e) => {
                                            let msg = format!(
                                                "{} failed for {app_name}: {e}",
                                                kind.label()
                                            );
                                            app.state.status_banner = Some(msg.clone());
                                            toast_msg = Some(msg);
                                        }
                                    }
                                }
                                cx.notify();
                            });
                            if let Some(msg) = toast_msg {
                                let _ = this.update(cx, |app, cx| {
                                    app.notify_user("Altair App Store", &msg, cx);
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

    fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let collapsed = self.state.sidebar_collapsed;
        let view = cx.entity();
        let update_count = self.state.actionable_updates().len();
        let active_queue = self
            .state
            .queue
            .iter()
            .filter(|t| t.status.is_active())
            .count();

        let nav_item =
            |label: &'static str, icon: IconName, target: Screen, badge: Option<usize>| {
                let active = self.state.screen == target;
                let is_updates = target == Screen::Updates;
                let v = view.clone();
                let item = SidebarMenuItem::new(label)
                    .icon(icon)
                    .active(active)
                    .on_click(move |_, _, cx| {
                        let scr = target.clone();
                        v.update(cx, |app, cx| app.navigate(scr, cx));
                    });
                if let Some(count) = badge
                    && count > 0
                {
                    item.suffix(move |_, cx| {
                        let text = if count > 99 {
                            "99+".to_string()
                        } else {
                            count.to_string()
                        };
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .h(px(20.0))
                            .min_w(px(20.0))
                            .px_1p5()
                            .mr_0p5()
                            .rounded_full()
                            .border_1()
                            .border_color(rgba(0xFF_FF_FF_2A))
                            .bg(if is_updates {
                                rgb(0xDC_26_26).into()
                            } else {
                                cx.theme().primary
                            })
                            .child(
                                div()
                                    .text_color(rgb(0xFF_FF_FF))
                                    .text_xs()
                                    .font_bold()
                                    .line_height(relative(1.0))
                                    .child(text),
                            )
                    })
                } else {
                    item
                }
            };

        Sidebar::new("altair-sidebar")
            .w(px(220.0))
            .collapsed(collapsed)
            .collapsible(true)
            .header(SidebarHeader::new().child(if collapsed {
                h_flex()
                    .w_full()
                    .justify_center()
                    .items_center()
                    .child(
                        SidebarToggleButton::new()
                            .collapsed(true)
                            .accessibility_label("Expand sidebar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_sidebar(cx);
                            })),
                    )
                    .into_any_element()
            } else {
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(altair_logo(22.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(cx.theme().foreground)
                                    .child("Altair"),
                            ),
                    )
                    .child(
                        SidebarToggleButton::new()
                            .collapsed(false)
                            .accessibility_label("Collapse sidebar")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_sidebar(cx);
                            })),
                    )
                    .into_any_element()
            }))
            .child(
                SidebarGroup::new("Storefront").child(
                    SidebarMenu::new()
                        .child(nav_item(
                            "Discover",
                            IconName::LayoutDashboard,
                            Screen::Discover,
                            None,
                        ))
                        .child(nav_item("Browse", IconName::Folder, Screen::Browse, None))
                        .child(nav_item(
                            "Starter Packs",
                            IconName::Star,
                            Screen::Packs,
                            None,
                        )),
                ),
            )
            .child(
                SidebarGroup::new("System").child(
                    SidebarMenu::new()
                        .child(nav_item(
                            "Library",
                            IconName::FolderOpen,
                            Screen::Library,
                            None,
                        ))
                        .child(nav_item(
                            "Updates",
                            IconName::ArrowDown,
                            Screen::Updates,
                            Some(update_count),
                        ))
                        .child(nav_item(
                            "Queue",
                            IconName::Inbox,
                            Screen::Queue,
                            Some(active_queue),
                        )),
                ),
            )
            .child(
                SidebarGroup::new("Altair").child(
                    SidebarMenu::new()
                        .child(nav_item(
                            "Changelog",
                            IconName::ScrollText,
                            Screen::Changelog,
                            self.state.has_ready_self_update_badge(),
                        ))
                        .child(nav_item(
                            "Settings",
                            IconName::Settings,
                            Screen::Settings,
                            None,
                        ))
                        .child(nav_item(
                            "Support",
                            IconName::HandHelping,
                            Screen::Support,
                            None,
                        ))
                        .child(nav_item("Sponsor", IconName::Heart, Screen::Sponsor, None)),
                ),
            )
            .footer(
                SidebarFooter::new().child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .when(!collapsed, |this| {
                                    this.child(concat!("Altair v", env!("CARGO_PKG_VERSION")))
                                }),
                        )
                        .child(
                            Button::new("sb-github-repo")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Github)
                                .on_click(|_, _, cx| {
                                    cx.open_url("https://github.com/dcryptoniun/AltairAppStore")
                                }),
                        ),
                ),
            )
            .into_any_element()
    }

    fn render_titlebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let v_pal = cx.entity();
        let v_ref = cx.entity();
        let v_sup = cx.entity();
        let palette_label = format!(
            "Commands ({})",
            KeyboardShortcuts::format_display(&self.state.settings.shortcuts.command_palette)
        );
        let refresh_label = if self.state.scanning_inventory {
            "Refreshing...".to_string()
        } else {
            format!(
                "Refresh ({})",
                KeyboardShortcuts::format_display(&self.state.settings.shortcuts.refresh)
            )
        };

        TitleBar::new()
            .h(px(44.0))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_3()
                    // Left wing: logo + app name + Sponsor button (left of centered search)
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2p5()
                            .items_center()
                            .child(altair_logo(22.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child("Altair App Store"),
                            )
                            .child(
                                div().occlude().child(
                                    Button::new("tb-sponsor")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Heart)
                                        .label("Sponsor")
                                        .on_click(move |_, _, cx| {
                                            v_sup.update(cx, |app, cx| {
                                                app.navigate(Screen::Sponsor, cx);
                                            });
                                        }),
                                ),
                            ),
                    )
                    // Center: centered search input
                    .child(
                        div()
                            .w(px(360.0))
                            .max_w(px(440.0))
                            .flex_shrink_0()
                            .occlude()
                            .child(
                                Input::new(&self.search_input)
                                    .cleanable(true)
                                    .prefix(Icon::new(IconName::Search).small()),
                            ),
                    )
                    // Right wing: Self-Update CTA (when available/ready) + Commands + Refresh
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .justify_end()
                            .gap_1p5()
                            .items_center()
                            .occlude()
                            .when_some(
                                match &self.state.self_update {
                                    SelfUpdateStatus::ReadyToInstall { release, .. } => {
                                        Some((true, release.tag_name.clone()))
                                    }
                                    SelfUpdateStatus::Available(release) => {
                                        Some((false, release.tag_name.clone()))
                                    }
                                    _ => None,
                                },
                                |this, (ready, tag)| {
                                    let v_su = cx.entity();
                                    this.child(
                                        Button::new("tb-self-update")
                                            .primary()
                                            .xsmall()
                                            .icon(if ready {
                                                IconName::Rocket
                                            } else {
                                                IconName::CircleArrowUp
                                            })
                                            .label(if ready {
                                                format!("Restart {tag}")
                                            } else {
                                                format!("Update {tag}")
                                            })
                                            .on_click(move |_, _, cx| {
                                                v_su.update(cx, |app, cx| {
                                                    app.navigate(Screen::Changelog, cx);
                                                });
                                            }),
                                    )
                                },
                            )
                            .child(
                                Button::new("tb-palette")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Terminal)
                                    .label(palette_label)
                                    .on_click(move |_, window, cx| {
                                        v_pal.update(cx, |app, cx| {
                                            app.state.command_palette_open =
                                                !app.state.command_palette_open;
                                            if app.state.command_palette_open {
                                                app.palette_input
                                                    .focus_handle(cx)
                                                    .focus(window, cx);
                                            }
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("tb-refresh")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::RefreshCw)
                                    .loading(self.state.scanning_inventory)
                                    .label(refresh_label)
                                    .on_click(move |_, _, cx| {
                                        v_ref.update(cx, |app, cx| {
                                            app.refresh_installed_inventory(true, cx)
                                        });
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_self_update_banner(&self, view: &Entity<Self>, cx: &App) -> Option<AnyElement> {
        if self.state.screen == Screen::Changelog {
            return None;
        }
        let SelfUpdateStatus::ReadyToInstall { release, .. } = &self.state.self_update else {
            return None;
        };
        let v_inst = view.clone();
        let v_chg = view.clone();
        Some(
            h_flex()
                .justify_between()
                .items_center()
                .px_4()
                .py_2p5()
                .rounded(px(10.0))
                .bg(cx.theme().success.opacity(0.14))
                .border_1()
                .border_color(cx.theme().success.opacity(0.4))
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(format!(
                            "Altair {} is downloaded & SHA-256 verified. Restart now to apply the update.",
                            release.tag_name
                        )),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("su-banner-notes")
                                .outline()
                                .xsmall()
                                .label("Changelog")
                                .on_click(move |_, _, cx| {
                                    v_chg.update(cx, |app, cx| {
                                        app.navigate(Screen::Changelog, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("su-banner-restart")
                                .primary()
                                .xsmall()
                                .icon(IconName::Rocket)
                                .label(format!("Install {} & Restart", release.tag_name))
                                .on_click(move |_, window, cx| {
                                    v_inst.update(cx, |app, cx| {
                                        app.apply_self_update_and_restart(window, cx);
                                    });
                                }),
                        ),
                )
                .into_any_element(),
        )
    }

    fn render_cleanup_banner(&self, view: &Entity<Self>, cx: &App) -> Option<AnyElement> {
        if self.state.screen == Screen::Library {
            return None;
        }
        let (app_name, entries) = self.state.cleanup_preview.as_ref()?;
        if entries.is_empty() {
            return None;
        }
        let total_mb = entries.iter().map(|e| e.size_bytes).sum::<u64>() as f64 / (1024.0 * 1024.0);
        let v_del = view.clone();
        let v_lib = view.clone();
        let v_dis = view.clone();
        Some(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .px_4()
                .py_2p5()
                .rounded(px(10.0))
                .bg(cx.theme().warning.opacity(0.14))
                .border_1()
                .border_color(cx.theme().warning.opacity(0.45))
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(format!(
                            "Clean Uninstall: {} leftover folder(s) found for {app_name} ({total_mb:.2} MB).",
                            entries.len()
                        )),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("gl-clean-dismiss")
                                .ghost()
                                .xsmall()
                                .label("Dismiss")
                                .on_click(move |_, _, cx| {
                                    v_dis.update(cx, |app, cx| {
                                        app.state.cleanup_preview = None;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("gl-clean-library")
                                .outline()
                                .xsmall()
                                .label("Review in Library")
                                .on_click(move |_, _, cx| {
                                    v_lib.update(cx, |app, cx| {
                                        app.navigate(Screen::Library, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("gl-clean-delete")
                                .danger()
                                .xsmall()
                                .icon(IconName::Trash)
                                .label("Delete Leftovers")
                                .on_click(move |_, window, cx| {
                                    v_del.update(cx, |app, cx| {
                                        app.delete_previewed_leftovers(window, cx);
                                    });
                                }),
                        ),
                )
                .into_any_element(),
        )
    }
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
) -> ElevatedCommandSpec {
    let effective_scope = detected_scope.unwrap_or(settings_scope);
    let req = InstallRequest {
        package_id: task.package_id.clone(),
        source: task.source,
        scope: effective_scope,
        arch,
        interactive: false,
        custom_location,
        custom_args: None,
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
                program: "choco".to_string(),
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
                    program: "winget".to_string(),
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
                program: "winget".to_string(),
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
                } else if key.eq_ignore_ascii_case("escape") && this.state.command_palette_open {
                    this.state.command_palette_open = false;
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
                                    .overflow_y_scrollbar()
                                    .p_6()
                                    .gap_4()
                                    .when_some(self_update_banner, |this, el| this.child(el))
                                    .when_some(cleanup_banner, |this, el| this.child(el))
                                    .when_some(banner, |this, msg| {
                                        let v_dismiss = view.clone();
                                        let v_admin = view.clone();
                                        let failed_n = self.state.failed_tasks().len();
                                        let show_admin_retry = failed_n > 0
                                            && !altair_pm::is_running_elevated()
                                            && (msg.contains("failed")
                                                || msg.contains("1603")
                                                || msg.contains("Admin"));
                                        this.child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_2()
                                                .px_4()
                                                .py_2p5()
                                                .rounded(px(10.0))
                                                .bg(cx.theme().primary.opacity(0.14))
                                                .border_1()
                                                .border_color(cx.theme().primary.opacity(0.35))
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
                                                                Button::new("banner-retry-admin")
                                                                    .outline()
                                                                    .xsmall()
                                                                    .icon(IconName::ShieldCheck)
                                                                    .label(format!(
                                                                        "Retry Failed as Admin ({failed_n})"
                                                                    ))
                                                                    .on_click(move |_, window, cx| {
                                                                        v_admin.update(
                                                                            cx,
                                                                            |app, cx| {
                                                                                app.retry_all_failed_as_admin(
                                                                                    window, cx,
                                                                                );
                                                                            },
                                                                        );
                                                                    }),
                                                            )
                                                        })
                                                        .child(
                                                            Button::new("dismiss-banner")
                                                                .ghost()
                                                                .xsmall()
                                                                .icon(IconName::X)
                                                                .on_click(move |_, _, cx| {
                                                                    v_dismiss.update(
                                                                        cx,
                                                                        |app, cx| {
                                                                            app.state.status_banner =
                                                                                None;
                                                                            cx.notify();
                                                                        },
                                                                    );
                                                                }),
                                                        ),
                                                ),
                                        )
                                    })
                                    .child({
                                        let reduced = self.state.settings.reduced_motion;
                                        let (anim_id, content) = match &self.state.screen {
                                            Screen::Discover => (
                                                "scr-discover".to_string(),
                                                views::discover::render_discover(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Browse => (
                                                "scr-browse".to_string(),
                                                views::browse::render_browse(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Packs => (
                                                "scr-packs".to_string(),
                                                views::packs::render_packs(self, view.clone(), cx)
                                                    .into_any_element(),
                                            ),
                                            Screen::AppDetail(slug) => (
                                                format!("scr-detail-{slug}"),
                                                views::detail::render_app_detail(
                                                    self,
                                                    slug,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Library => (
                                                "scr-library".to_string(),
                                                views::library::render_library(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Updates => (
                                                "scr-updates".to_string(),
                                                views::updates::render_updates(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Queue => (
                                                "scr-queue".to_string(),
                                                views::queue::render_queue(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Changelog => (
                                                "scr-changelog".to_string(),
                                                views::changelog::render_changelog(
                                                    &self.state,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Settings => (
                                                "scr-settings".to_string(),
                                                views::settings::render_settings(
                                                    self,
                                                    view.clone(),
                                                    cx,
                                                )
                                                .into_any_element(),
                                            ),
                                            Screen::Support => (
                                                "scr-support".to_string(),
                                                views::support::render_support(&self.state, cx)
                                                    .into_any_element(),
                                            ),
                                            Screen::Sponsor => (
                                                "scr-sponsor".to_string(),
                                                views::sponsor::render_sponsor(cx)
                                                    .into_any_element(),
                                            ),
                                        };
                                        animate_enter(
                                            anim_id,
                                            reduced,
                                            div().w_full().child(content),
                                        )
                                    }),
                            )
                            // Floating Queue Pill
                            .when_some(floating, |this, (active_n, total_n, avg_pct)| {
                                let v_q = view.clone();
                                let reduced = self.state.settings.reduced_motion;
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
                            }),
                    ),
            )
            // Global Ctrl+K Command Palette overlay
            .when(self.state.command_palette_open, |this| {
                let reduced = self.state.settings.reduced_motion;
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
