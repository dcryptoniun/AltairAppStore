use crate::components::altair_logo;
use crate::state::{AltairState, Screen};
use crate::theme_loader::{apply_theme, find_theme};
use crate::views;
use altair_core::{
    AltairBundle, BackdropMode, CatalogApp, PackageSourceKind, QueueTaskKind, QueueTaskStatus,
};
use altair_pm::{InstallRequest, PackageProvider, ProgressEvent, ScoopProvider, WingetProvider};
use chrono::Utc;
use gpui_kit::assets::IconName;
use gpui_kit::component::badge::Badge;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
    SidebarToggleButton,
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, TitleBar, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;
use tokio::sync::mpsc;

/// Root GPUI view for Altair App Store.
pub struct AltairApp {
    pub state: AltairState,
    pub search_input: Entity<InputState>,
    pub palette_input: Entity<InputState>,
    pub palette_query: String,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl AltairApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = AltairState::bootstrap().expect("Failed to initialize Altair state");

        let theme = find_theme(&state.themes, &state.settings.theme_name).clone();
        apply_theme(&theme, state.settings.backdrop, Some(window), cx);

        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Search apps, WinGet IDs, or press Ctrl+K...")
        });
        let palette_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Jump to any app, screen, or action...")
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
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.state.refresh_browse_results();
                    if this.state.screen != Screen::Library {
                        this.navigate(Screen::Browse, cx);
                    }
                    cx.notify();
                }
                _ => {}
            },
        ));

        subscriptions.push(cx.subscribe_in(
            &palette_input,
            window,
            |this, state_entity, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.palette_query = state_entity.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));

        let mut app = Self {
            state,
            search_input,
            palette_input,
            palette_query: String::new(),
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };

        // Kick off background WinGet inventory & update scan on startup
        app.refresh_installed_inventory(window, cx);
        app
    }

    pub fn navigate(&mut self, next: Screen, cx: &mut Context<Self>) {
        if self.state.screen != next {
            self.state.previous_screen = self.state.screen.clone();
            self.state.screen = next;
            cx.notify();
        }
    }

    pub fn open_app_detail(&mut self, slug: &str, cx: &mut Context<Self>) {
        self.state.detail_tab = crate::state::AppDetailTab::Overview;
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
        apply_theme(&def, self.state.settings.backdrop, Some(window), cx);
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
        apply_theme(&def, mode, Some(window), cx);
        self.state.save_settings();
        cx.notify();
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
        let entries = altair_pm::scan_leftovers(app_name, publisher);
        self.state.cleanup_preview = Some((app_name.to_string(), entries));
        cx.notify();
    }

    pub fn delete_previewed_leftovers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((app_name, entries)) = self.state.cleanup_preview.take() else {
            return;
        };
        let mut removed = 0usize;
        for entry in entries {
            if std::fs::remove_dir_all(&entry.path).is_ok() {
                removed += 1;
            }
        }
        window.push_notification(
            format!("Removed {removed} leftover folder(s) for {app_name}"),
            cx,
        );
        cx.notify();
    }

    pub fn export_pc_bundle(
        &self,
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
        let export_path = self.state.paths.data_dir.join("altair-snapshot.toml");
        match bundle.save_to_file(&export_path) {
            Ok(()) => {
                let path_str = export_path.display().to_string();
                cx.write_to_clipboard(ClipboardItem::new_string(path_str.clone()));
                window.push_notification(
                    format!(
                        "Exported {} apps to {path_str} (path copied)",
                        bundle.apps.len()
                    ),
                    cx,
                );
            }
            Err(err) => {
                window.push_notification(format!("Bundle export failed: {err}"), cx);
            }
        }
    }

    pub fn import_pc_bundle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let import_path = self.state.paths.data_dir.join("altair-snapshot.toml");
        if !import_path.exists() {
            window.push_notification(
                format!("Place a bundle file at {}", import_path.display()),
                cx,
            );
            return;
        }
        match AltairBundle::load_from_file(&import_path) {
            Ok(bundle) => {
                let mut queued = 0usize;
                for entry in bundle.apps {
                    if !self
                        .state
                        .installed
                        .iter()
                        .any(|i| i.winget_id.as_deref() == Some(entry.package_id.as_str()))
                    {
                        self.enqueue_package_op(
                            entry.slug,
                            entry.name,
                            entry.package_id,
                            entry.source,
                            QueueTaskKind::Install,
                            false,
                            window,
                            cx,
                        );
                        queued += 1;
                    }
                }
                window
                    .push_notification(format!("Queued {queued} missing app(s) from snapshot"), cx);
            }
            Err(err) => {
                window.push_notification(format!("Failed to parse snapshot: {err}"), cx);
            }
        }
    }

    pub fn refresh_installed_inventory(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.scanning_inventory {
            return;
        }
        self.state.scanning_inventory = true;
        cx.notify();

        let rt = self.state.runtime.clone();
        let curated = self.state.curated_apps.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let wg = WingetProvider::new();
            let (wg_list, wg_upds) = if wg.is_available().await {
                let l = wg.list_installed().await.unwrap_or_default();
                let u = wg.list_updates().await.unwrap_or_default();
                (l, u)
            } else {
                (Vec::new(), Vec::new())
            };
            let reg = tokio::task::spawn_blocking(altair_pm::scan_registry_installed_apps)
                .await
                .unwrap_or_default();
            let merged =
                altair_pm::merge_installed_inventory(wg_list, wg_upds.clone(), reg, &curated);
            let _ = tx.send((merged, wg_upds));
        });

        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok((merged, wg_upds)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.installed = merged;
                    app.state.updates = wg_upds;
                    app.state.sync_installed_flags();
                    app.state.scanning_inventory = false;
                    cx.notify();
                });
                let _ = window_handle;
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
                let packages = altair_catalog::parse_winget_sqlite(&extracted, Some(4000))?;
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
            if let Some(app) = self
                .state
                .curated_apps
                .iter()
                .find(|a| &a.slug == slug)
                .cloned()
                && self.state.find_installed_for_app(&app).is_none()
            {
                self.enqueue_install_app(&app, false, false, window, cx);
                count += 1;
            }
        }
        window.push_notification(format!("Queued {count} app(s) from Starter Pack"), cx);
    }

    pub fn enqueue_install_by_slug(
        &mut self,
        slug: &str,
        prefer_scoop: bool,
        interactive: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self
            .state
            .curated_apps
            .iter()
            .find(|a| a.slug == slug)
            .cloned()
            .or_else(|| {
                self.state
                    .browse_results
                    .iter()
                    .find(|a| a.slug == slug)
                    .cloned()
            });
        if let Some(app) = found {
            self.enqueue_install_app(&app, prefer_scoop, interactive, window, cx);
        }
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
        if let Some(app) = self
            .state
            .curated_apps
            .iter()
            .find(|a| a.slug == slug)
            .cloned()
            && let Some(wg_id) = app.sources.winget
        {
            self.enqueue_package_op(
                Some(app.slug),
                app.name,
                wg_id,
                PackageSourceKind::Winget,
                QueueTaskKind::Update,
                false,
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
        self.enqueue_package_op(
            None,
            name.to_string(),
            package_id.to_string(),
            source,
            QueueTaskKind::Update,
            false,
            window,
            cx,
        );
    }

    pub fn enqueue_update_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pending: Vec<_> = self
            .state
            .actionable_updates()
            .into_iter()
            .map(|a| {
                (
                    a.catalog_slug.clone(),
                    a.name.clone(),
                    a.winget_id.clone().unwrap_or_else(|| a.id.clone()),
                    a.source,
                )
            })
            .collect();
        for (slug, name, pkg_id, src) in pending {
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

    #[allow(clippy::too_many_arguments)]
    fn enqueue_package_op(
        &mut self,
        app_slug: Option<String>,
        app_name: String,
        package_id: String,
        source: PackageSourceKind,
        kind: QueueTaskKind,
        interactive: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let task_id =
            self.state
                .push_task(app_slug, app_name.clone(), package_id.clone(), source, kind);
        cx.notify();

        let (tx, mut rx) = mpsc::unbounded_channel::<ProgressEvent>();
        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<anyhow::Result<()>>();
        let rt = self.state.runtime.clone();
        let scope = self.state.settings.install_scope;
        let arch = self.state.settings.target_arch;
        let custom_location = self.state.settings.custom_install_dir.clone();

        rt.spawn(async move {
            let (prog_tx, mut prog_rx) = mpsc::channel::<ProgressEvent>(64);
            let fwd_tx = tx.clone();
            let fwd = tokio::spawn(async move {
                while let Some(ev) = prog_rx.recv().await {
                    let _ = fwd_tx.send(ev);
                }
            });

            let req = InstallRequest {
                package_id: package_id.clone(),
                source,
                scope,
                arch,
                interactive,
                custom_location,
                custom_args: None,
                version: None,
            };

            let res = match source {
                PackageSourceKind::Scoop => {
                    let p = ScoopProvider::new();
                    match kind {
                        QueueTaskKind::Install | QueueTaskKind::Adopt => {
                            p.install(&req, prog_tx).await
                        }
                        QueueTaskKind::Update => p.upgrade(&package_id, prog_tx).await,
                        QueueTaskKind::Uninstall => p.uninstall(&package_id, prog_tx).await,
                    }
                }
                _ => {
                    let p = WingetProvider::new();
                    match kind {
                        QueueTaskKind::Install | QueueTaskKind::Adopt => {
                            p.install(&req, prog_tx).await
                        }
                        QueueTaskKind::Update => p.upgrade(&package_id, prog_tx).await,
                        QueueTaskKind::Uninstall => p.uninstall(&package_id, prog_tx).await,
                    }
                }
            };
            let _ = fwd.await;
            let _ = done_tx.send(res);
        });

        let window_handle = window.window_handle();
        let clean_scan = self.state.settings.clean_uninstall_scan;
        cx.spawn(async move |this, cx| {
            let mut done_rx = Some(done_rx);
            loop {
                while let Ok(ev) = rx.try_recv() {
                    let _ = this.update(cx, |app, cx| {
                        if let Some(t) = app.state.queue.iter_mut().find(|q| q.id == task_id) {
                            match ev {
                                ProgressEvent::Status(_) => {
                                    t.status = QueueTaskStatus::Installing;
                                }
                                ProgressEvent::Progress {
                                    percent,
                                    speed_mbps,
                                } => {
                                    t.status = if percent < 60.0 {
                                        QueueTaskStatus::Downloading
                                    } else {
                                        QueueTaskStatus::Installing
                                    };
                                    t.progress = percent;
                                    t.speed_mbps = speed_mbps;
                                }
                                ProgressEvent::LogLine(line) => {
                                    if t.status == QueueTaskStatus::Queued {
                                        t.status = QueueTaskStatus::Downloading;
                                    }
                                    t.logs.push(line);
                                }
                            }
                            cx.notify();
                        }
                    });
                }

                if let Some(mut drx) = done_rx.take() {
                    match drx.try_recv() {
                        Ok(result) => {
                            let _ = this.update(cx, |app, cx| {
                                if let Some(t) =
                                    app.state.queue.iter_mut().find(|q| q.id == task_id)
                                {
                                    t.finished_at = Some(Utc::now());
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
                                if result.is_ok() && kind == QueueTaskKind::Uninstall && clean_scan
                                {
                                    let leftovers = altair_pm::scan_leftovers(&app_name, "");
                                    if !leftovers.is_empty() {
                                        app.state.cleanup_preview =
                                            Some((app_name.clone(), leftovers));
                                    }
                                }
                                cx.notify();
                            });
                            let _ = window_handle;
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

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
                    item.suffix(move |_, _| Badge::new().count(count))
                } else {
                    item
                }
            };

        Sidebar::new("altair-sidebar")
            .w(px(220.0))
            .collapsed(collapsed)
            .collapsible(true)
            .header(
                SidebarHeader::new().child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(altair_logo(24.0))
                                .when(!collapsed, |this| {
                                    this.child(
                                        div()
                                            .text_sm()
                                            .font_bold()
                                            .text_color(cx.theme().foreground)
                                            .child("Altair"),
                                    )
                                }),
                        )
                        .child(SidebarToggleButton::new().collapsed(collapsed).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.state.sidebar_collapsed = !this.state.sidebar_collapsed;
                                this.state.settings.sidebar_collapsed =
                                    this.state.sidebar_collapsed;
                                this.state.save_settings();
                                cx.notify();
                            }),
                        )),
                ),
            )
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
                            "Settings",
                            IconName::Settings,
                            Screen::Settings,
                            None,
                        ))
                        .child(nav_item("Support", IconName::Heart, Screen::Support, None)),
                ),
            )
            .footer(
                SidebarFooter::new().child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .when(!collapsed, |this| this.child("Altair v0.1.0 • Pure Rust")),
                ),
            )
    }

    fn render_titlebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let v_pal = cx.entity();
        let v_ref = cx.entity();

        TitleBar::new().h(px(44.0)).child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(altair_logo(22.0))
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child("Altair App Store"),
                        ),
                )
                .child(
                    div().w(px(380.0)).max_w(px(460.0)).child(
                        Input::new(&self.search_input)
                            .cleanable(true)
                            .prefix(Icon::new(IconName::Search).small()),
                    ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("tb-palette")
                                .ghost()
                                .xsmall()
                                .label("Ctrl+K")
                                .on_click(move |_, _, cx| {
                                    v_pal.update(cx, |app, cx| {
                                        app.state.command_palette_open =
                                            !app.state.command_palette_open;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("tb-refresh")
                                .ghost()
                                .xsmall()
                                .icon(IconName::LoaderCircle)
                                .loading(self.state.scanning_inventory)
                                .on_click(move |_, window, cx| {
                                    v_ref.update(cx, |app, cx| {
                                        app.refresh_installed_inventory(window, cx)
                                    });
                                }),
                        ),
                ),
        )
    }
}

impl Render for AltairApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let floating = self.state.floating_queue_summary();
        let banner = self.state.status_banner.clone();

        div()
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.modifiers.control && ev.keystroke.key == "k" {
                    this.state.command_palette_open = !this.state.command_palette_open;
                    cx.notify();
                } else if ev.keystroke.key == "escape" && this.state.command_palette_open {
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
                                    .when_some(banner, |this, msg| {
                                        let v_dismiss = view.clone();
                                        this.child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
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
                                                    Button::new("dismiss-banner")
                                                        .ghost()
                                                        .xsmall()
                                                        .icon(IconName::X)
                                                        .on_click(move |_, _, cx| {
                                                            v_dismiss.update(cx, |app, cx| {
                                                                app.state.status_banner = None;
                                                                cx.notify();
                                                            });
                                                        }),
                                                ),
                                        )
                                    })
                                    .child(match &self.state.screen {
                                        Screen::Discover => {
                                            views::discover::render_discover(&self.state, view.clone(), cx)
                                                .into_any_element()
                                        }
                                        Screen::Browse => {
                                            views::browse::render_browse(&self.state, view.clone(), cx)
                                                .into_any_element()
                                        }
                                        Screen::Packs => {
                                            views::packs::render_packs(&self.state, view.clone(), cx)
                                                .into_any_element()
                                        }
                                        Screen::AppDetail(slug) => views::detail::render_app_detail(
                                            &self.state,
                                            slug,
                                            view.clone(),
                                            cx,
                                        )
                                        .into_any_element(),
                                        Screen::Library => {
                                            views::library::render_library(&self.state, view.clone(), cx)
                                                .into_any_element()
                                        }
                                        Screen::Updates => {
                                            views::updates::render_updates(&self.state, view.clone(), cx)
                                                .into_any_element()
                                        }
                                        Screen::Queue => {
                                            views::queue::render_queue(&self.state, view.clone(), cx)
                                                .into_any_element()
                                        }
                                        Screen::Settings => {
                                            views::settings::render_settings(&self.state, view.clone(), cx)
                                                .into_any_element()
                                        }
                                        Screen::Support => {
                                            views::support::render_support(cx).into_any_element()
                                        }
                                    }),
                            )
                            // Floating Queue Pill
                            .when_some(floating, |this, (active_n, total_n, avg_pct)| {
                                let v_q = view.clone();
                                this.child(
                                    div()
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
                                                .child(Icon::new(IconName::ArrowDown).small())
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .child(format!(
                                                            "Installing {active_n}/{total_n} ({avg_pct:.0}%)"
                                                        )),
                                                ),
                                        ),
                                )
                            }),
                    ),
            )
            // Global Ctrl+K Command Palette overlay
            .when(self.state.command_palette_open, |this| {
                this.child(views::palette::render_command_palette(
                    &self.state,
                    &self.palette_input,
                    &self.palette_query,
                    view,
                    cx,
                ))
            })
    }
}
