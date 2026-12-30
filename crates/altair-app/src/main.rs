#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![recursion_limit = "256"]

mod app;
mod cli;
mod components;
mod media;
mod notifications;
mod single_instance;
mod state;
mod theme_loader;
mod toasts;
mod tray;
mod views;

use altair_catalog::CatalogDb;
use altair_core::{
    AltairSettings, AppPaths, PackageSourceKind, UpdateMode, WindowModeState, WindowPlacementState,
};
use altair_pm::{
    ChocoProvider, ElevatedBatchEvent, ElevatedCommandSpec, PackageProvider, ScoopProvider,
    WingetProvider, run_elevated_batch,
};
use app::AltairApp;
use gpui_kit::assets::AllAssets;
use gpui_kit::component::TitleBar;
use gpui_kit::*;
use std::borrow::Cow;

pub(crate) const ALTAIR_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/altair.png");
pub(crate) const ALTAIR_DEV_ICON_PNG: &[u8] =
    include_bytes!("../../../assets/icons/altair-dev.png");
const ALTAIR_ICON_SVG: &[u8] = include_bytes!("../../../assets/icons/altair.svg");

/// Asset source combining `gpui_kit::assets::AllAssets` with Altair's brand assets.
struct AltairAssets;

impl AssetSource for AltairAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "icons/altair.png" {
            return Ok(Some(Cow::Borrowed(ALTAIR_ICON_PNG)));
        }
        if path == "icons/altair-dev.png" {
            return Ok(Some(Cow::Borrowed(ALTAIR_DEV_ICON_PNG)));
        }
        if path == "icons/altair.svg" {
            return Ok(Some(Cow::Borrowed(ALTAIR_ICON_SVG)));
        }
        AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = AllAssets.list(path).unwrap_or_default();
        for custom in [
            "icons/altair.png",
            "icons/altair-dev.png",
            "icons/altair.svg",
        ] {
            if custom.starts_with(path) {
                items.push(custom.into());
            }
        }
        Ok(items)
    }
}

/// Resolves initial `WindowBounds` from saved placement if visible on an attached display,
/// or falls back cleanly to a centered default size while preserving `Maximized` / `Fullscreen` mode.
pub(crate) fn resolve_window_bounds_for_displays(
    saved: Option<WindowPlacementState>,
    display_bounds: &[Bounds<Pixels>],
    fallback_bounds: Bounds<Pixels>,
) -> WindowBounds {
    let Some(wp) = saved else {
        return WindowBounds::Windowed(fallback_bounds);
    };
    let width = wp.width.max(900.0);
    let height = wp.height.max(620.0);
    let candidate = Bounds::new(point(px(wp.x), px(wp.y)), size(px(width), px(height)));
    let intersects_any = !display_bounds.is_empty()
        && display_bounds.iter().any(|d| {
            let overlap_x = candidate.origin.x + candidate.size.width > d.origin.x + px(80.0)
                && candidate.origin.x < d.origin.x + d.size.width - px(80.0);
            let overlap_y = candidate.origin.y + candidate.size.height > d.origin.y + px(80.0)
                && candidate.origin.y < d.origin.y + d.size.height - px(40.0);
            overlap_x && overlap_y
        });
    let effective = if intersects_any || display_bounds.is_empty() {
        candidate
    } else {
        Bounds::new(fallback_bounds.origin, size(px(width), px(height)))
    };

    match wp.mode {
        WindowModeState::Windowed => WindowBounds::Windowed(effective),
        WindowModeState::Maximized => WindowBounds::Maximized(effective),
        WindowModeState::Fullscreen => WindowBounds::Fullscreen(effective),
    }
}

/// Executes a headless Windows Task Scheduler background check (`--background-check`) without
/// opening or flashing any GUI window.
fn run_background_scheduler_pass(paths: &AppPaths, settings: &AltairSettings) {
    let backup_due = altair_core::is_backup_due(settings, chrono::Utc::now(), true);
    if settings.update_mode == UpdateMode::Manual && !backup_due {
        return;
    }
    let guards = altair_pm::evaluate_guards(settings);
    if !guards.is_clear() {
        tracing::info!(
            "Skipping scheduled check due to active Smart Guards: {}",
            guards.summary_reasons()
        );
        return;
    }

    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };

    rt.block_on(async {
        let mut pm_installed = Vec::new();
        let mut dev_installed = Vec::new();
        let mut pm_updates = Vec::new();
        let winget = WingetProvider::new();
        if settings.enable_winget && winget.is_available().await {
            if let Ok(list) = winget.list_installed().await {
                pm_installed.extend(list);
            }
            if let Ok(upd) = winget.list_updates().await {
                pm_updates.extend(upd);
            }
        }
        if settings.enable_msstore && winget.is_available().await {
            let store = altair_pm::MsStoreProvider::new();
            if let Ok(list) = store.list_installed().await {
                pm_installed.extend(list);
            }
            if let Ok(upd) = store.list_updates().await {
                pm_updates.extend(upd);
            }
        }
        if settings.enable_scoop {
            let scoop = ScoopProvider::new();
            if scoop.is_available().await {
                if let Ok(list) = scoop.list_installed().await {
                    pm_installed.extend(list);
                }
                if let Ok(upd) = scoop.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_chocolatey {
            let choco = ChocoProvider::new();
            if choco.is_available().await {
                if let Ok(list) = choco.list_installed().await {
                    pm_installed.extend(list);
                }
                if let Ok(upd) = choco.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_npm {
            let npm = altair_pm::NpmProvider::new();
            if npm.is_available().await {
                if let Ok(list) = npm.list_installed().await {
                    dev_installed.extend(list);
                }
                if let Ok(upd) = npm.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_pipx {
            let pipx = altair_pm::PipxProvider::new();
            if pipx.is_available().await {
                if let Ok(list) = pipx.list_installed().await {
                    dev_installed.extend(list);
                }
                if let Ok(upd) = pipx.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_uv_tool {
            let uv = altair_pm::UvToolProvider::new();
            if uv.is_available().await {
                if let Ok(list) = uv.list_installed().await {
                    dev_installed.extend(list);
                }
                if let Ok(upd) = uv.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_dotnet_tools {
            let dotnet = altair_pm::DotNetToolProvider::new();
            if dotnet.is_available().await {
                if let Ok(list) = dotnet.list_installed().await {
                    dev_installed.extend(list);
                }
                if let Ok(upd) = dotnet.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_cargo {
            let cargo = altair_pm::CargoProvider::new();
            if cargo.is_available().await {
                if let Ok(list) = cargo.list_installed().await {
                    dev_installed.extend(list);
                }
                if let Ok(upd) = cargo.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_psgallery {
            let psg = altair_pm::PowerShellGalleryProvider::new();
            if psg.is_available().await {
                if let Ok(list) = psg.list_installed().await {
                    dev_installed.extend(list);
                }
                if let Ok(upd) = psg.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_bun {
            let bun = altair_pm::BunProvider::new();
            if bun.is_available().await {
                if let Ok(list) = bun.list_installed().await {
                    dev_installed.extend(list);
                }
                if let Ok(upd) = bun.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_pip {
            let pip = altair_pm::PipProvider::new();
            if pip.is_available().await {
                if let Ok(list) = pip.list_installed().await {
                    dev_installed.extend(list);
                }
                if let Ok(upd) = pip.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        if settings.enable_vcpkg {
            let vcpkg = altair_pm::VcpkgProvider::new();
            if vcpkg.is_available().await {
                if let Ok(list) = vcpkg.list_installed().await {
                    dev_installed.extend(list);
                }
                if let Ok(upd) = vcpkg.list_updates().await {
                    pm_updates.extend(upd);
                }
            }
        }
        let curated = CatalogDb::open(&paths.catalog_db_path())
            .ok()
            .and_then(|db| {
                db.query(&altair_core::CatalogQuery {
                    limit: 500,
                    ..Default::default()
                })
                .ok()
            })
            .unwrap_or_default();
        let reg_apps = altair_pm::scan_registry_installed_apps();
        pm_installed.extend(altair_pm::scan_portable_github_apps());
        altair_pm::strip_edge_updates(
            &mut pm_installed,
            &mut pm_updates,
            settings.check_edge_updates,
        );
        let mut merged = altair_pm::merge_installed_inventory(
            pm_installed,
            pm_updates.clone(),
            reg_apps,
            &curated,
        );
        for mut tool in dev_installed {
            if let Some(upd) = pm_updates
                .iter()
                .find(|u| u.source == tool.source && u.package_id.eq_ignore_ascii_case(&tool.id))
            {
                tool.available_version = Some(upd.available_version.clone());
                tool.update_source = Some(tool.source);
            }
            merged.push(tool);
        }

        if settings.enable_github_releases {
            let targets = altair_pm::collect_github_check_targets(&merged, settings);
            if !targets.is_empty() {
                let mut builder = reqwest::Client::builder()
                    .user_agent(concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")));
                if let Some(raw) = settings
                    .proxy_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    && let Ok(proxy) = reqwest::Proxy::all(raw)
                {
                    builder = builder.proxy(proxy);
                }
                let http = builder.build().unwrap_or_else(|_| reqwest::Client::new());
                let cfg = altair_pm::GitHubClientConfig::from_saved_credentials();
                let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
                let mut set = tokio::task::JoinSet::new();
                for t in targets {
                    let http_c = http.clone();
                    let cfg_c = cfg.clone();
                    let sem_c = sem.clone();
                    set.spawn(async move {
                        let _permit = sem_c.acquire().await.ok();
                        let res = altair_pm::check_github_repo_update_with_config(
                            &http_c,
                            &t.repo,
                            &t.installed_version,
                            &cfg_c,
                        )
                        .await;
                        (t.pkg_key, res)
                    });
                }
                while let Some(joined) = set.join_next().await {
                    if let Ok((pkg_key, res)) = joined {
                        let _ = altair_pm::apply_github_outcome_to_state(
                            &mut merged,
                            &mut pm_updates,
                            settings,
                            &pkg_key,
                            &res,
                        );
                    }
                }
            }
        }

        for app in &mut merged {
            let key = app.effective_package_id().to_string();
            app.is_pinned = settings
                .pinned_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&key));
            app.is_ignored = settings
                .ignored_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&key));
        }

        if backup_due {
            match altair_core::execute_local_backup(settings, &paths.data_dir, &merged) {
                Ok(outcome) => {
                    let mut updated_settings = settings.clone();
                    updated_settings.backup_last_run_utc = Some(chrono::Utc::now().to_rfc3339());
                    if settings.backup_gist_enabled && !outcome.written_files.is_empty() {
                        let files: Vec<(String, String)> = outcome
                            .written_files
                            .iter()
                            .filter_map(|p| {
                                let name = p.file_name()?.to_str()?.to_string();
                                let body = std::fs::read_to_string(p).ok()?;
                                Some((name, body))
                            })
                            .collect();
                        if !files.is_empty() {
                            let http =
                                crate::state::build_http_client(settings.proxy_url.as_deref());
                            if let Ok(gist) = altair_pm::upload_backup_gist(
                                &http,
                                settings.backup_gist_id.as_deref(),
                                "Altair App Store — Installed Packages Backup",
                                files,
                            )
                            .await
                            {
                                updated_settings.backup_gist_id = Some(gist.id);
                            }
                        }
                    }
                    let _ = updated_settings.save(&paths.config_path());
                }
                Err(err) => {
                    tracing::warn!(error = %err, "scheduled installed package backup failed");
                }
            }
        }

        if settings.update_mode == UpdateMode::Manual {
            return;
        }

        let actionable: Vec<_> = merged
            .iter()
            .filter(|a| {
                if a.is_pinned || a.is_ignored {
                    return false;
                }
                if settings.auto_ignore_self_updaters && a.is_self_updating {
                    return false;
                }
                let Some(avail) = &a.available_version else {
                    return false;
                };
                let pkg_id = a.effective_package_id();
                !settings
                    .skipped_versions
                    .iter()
                    .any(|(p, v)| p.eq_ignore_ascii_case(pkg_id) && v == avail)
            })
            .collect();

        if actionable.is_empty() {
            return;
        }

        if settings.update_mode == UpdateMode::Notify {
            if settings.desktop_notifications {
                let _ = notifications::show_windows_toast_for(
                    "Altair Updates Available",
                    &format!(
                        "{} app update(s) ready in Altair App Store.",
                        actionable.len()
                    ),
                    notifications::NotificationTarget::Updates,
                );
            }
            return;
        }

        // `UpdateMode::SilentAuto`: run non-running upgrades, batching admin packages via UAC when enabled.
        let running = altair_pm::running_process_names();
        let elevated = altair_pm::is_running_elevated();
        let mut updated = 0usize;
        let mut skipped_admin = 0usize;
        let mut saw_altair = false;
        let mut elevated_specs: Vec<ElevatedCommandSpec> = Vec::new();

        for app in actionable {
            if app.is_altair_app() {
                saw_altair = true;
                continue;
            }
            if altair_pm::is_app_running(app, &running) {
                continue;
            }
            let pkg_id = app.effective_package_id();
            let eff_opts = settings.effective_package_options(pkg_id);
            let effective_src = app.effective_update_source();
            if effective_src == PackageSourceKind::GitHub {
                // Background silent updater only runs native CLI / dev-tool upgrades in headless mode;
                // GitHub installer/portable upgrades stay queued for interactive GUI handling.
                continue;
            }
            let needs_admin = !elevated
                && (app.likely_requires_admin()
                    || matches!(effective_src, PackageSourceKind::Chocolatey))
                && !effective_src.is_dev_tool()
                && !matches!(
                    effective_src,
                    PackageSourceKind::Scoop | PackageSourceKind::MsStore
                );
            if needs_admin {
                if settings.auto_elevate_admin_packages {
                    let resolved = match effective_src {
                        PackageSourceKind::Chocolatey => {
                            altair_pm::resolve_elevated_choco_program().map(|p| {
                                let a = vec!["upgrade".into(), pkg_id.into(), "-y".into()];
                                let disp = format!("choco {}", a.join(" "));
                                (p.to_string_lossy().into_owned(), a, disp)
                            })
                        }
                        _ => altair_pm::resolve_elevated_winget_program().map(|p| {
                            let a = WingetProvider::build_upgrade_args_with_options(
                                pkg_id,
                                app.install_scope,
                                false,
                                false,
                            );
                            let disp = format!("winget {}", a.join(" "));
                            (p.to_string_lossy().into_owned(), a, disp)
                        }),
                    };
                    let Some((program, args, display_cmd)) = resolved else {
                        skipped_admin += 1;
                        continue;
                    };
                    elevated_specs.push(ElevatedCommandSpec {
                        display_cmd,
                        program,
                        args,
                        machine_fallback_args: None,
                        follow_up_args: None,
                        note: Some(format!("[background-auto-update] Updating {}", app.name)),
                        skip_desktop_shortcut: eff_opts.no_desktop_shortcut,
                        skip_start_menu_shortcuts: eff_opts.no_start_menu_shortcuts,
                    });
                } else {
                    skipped_admin += 1;
                }
                continue;
            }
            let shortcut_snap = (eff_opts.no_desktop_shortcut || eff_opts.no_start_menu_shortcuts)
                .then(altair_pm::capture_shortcut_snapshot);
            let (tx, _rx) = tokio::sync::mpsc::channel(16);
            let res = match effective_src {
                PackageSourceKind::MsStore => {
                    altair_pm::MsStoreProvider::new().upgrade(pkg_id, tx).await
                }
                PackageSourceKind::Scoop => ScoopProvider::new().upgrade(pkg_id, tx).await,
                PackageSourceKind::Chocolatey => ChocoProvider::new().upgrade(pkg_id, tx).await,
                PackageSourceKind::Npm => altair_pm::NpmProvider::new().upgrade(pkg_id, tx).await,
                PackageSourceKind::Pipx => altair_pm::PipxProvider::new().upgrade(pkg_id, tx).await,
                PackageSourceKind::UvTool => {
                    altair_pm::UvToolProvider::new().upgrade(pkg_id, tx).await
                }
                PackageSourceKind::DotNet => {
                    altair_pm::DotNetToolProvider::new()
                        .upgrade(pkg_id, tx)
                        .await
                }
                PackageSourceKind::Cargo => {
                    altair_pm::CargoProvider::new().upgrade(pkg_id, tx).await
                }
                PackageSourceKind::PowerShellGallery => {
                    altair_pm::PowerShellGalleryProvider::new()
                        .upgrade(pkg_id, tx)
                        .await
                }
                PackageSourceKind::Bun => altair_pm::BunProvider::new().upgrade(pkg_id, tx).await,
                PackageSourceKind::Pip => altair_pm::PipProvider::new().upgrade(pkg_id, tx).await,
                PackageSourceKind::Vcpkg => {
                    altair_pm::VcpkgProvider::new().upgrade(pkg_id, tx).await
                }
                _ => {
                    winget
                        .upgrade_with_options(pkg_id, app.install_scope, false, false, tx)
                        .await
                }
            };
            if res.is_ok() {
                if let Some(snap) = &shortcut_snap {
                    let _ = altair_pm::prune_new_shortcuts(
                        snap,
                        eff_opts.no_desktop_shortcut,
                        eff_opts.no_start_menu_shortcuts,
                    );
                }
                updated += 1;
            }
        }
        if saw_altair && settings.desktop_notifications {
            let _ = notifications::show_windows_toast_for(
                "Altair App Store Update Available",
                "Open Altair App Store to apply its self-update safely.",
                notifications::NotificationTarget::Updates,
            );
        }

        if !elevated_specs.is_empty() {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let runner = tokio::spawn(run_elevated_batch(
                elevated_specs,
                settings.prefer_pwsh7,
                tx,
            ));
            while let Some(ev) = rx.recv().await {
                if let ElevatedBatchEvent::Finished { result: Ok(()), .. } = ev {
                    updated += 1;
                }
            }
            let _ = runner.await;
        }

        if (updated > 0 || skipped_admin > 0) && settings.desktop_notifications {
            let msg = if updated > 0 && skipped_admin > 0 {
                format!(
                    "Updated {updated} app(s); {skipped_admin} admin update(s) ready in Updates."
                )
            } else if updated > 0 {
                format!("Updated {updated} app(s) silently in the background.")
            } else {
                format!("{skipped_admin} admin app update(s) waiting in Altair Updates.")
            };
            let _ = notifications::show_windows_toast_for(
                "Altair Auto-Update",
                &msg,
                notifications::NotificationTarget::Updates,
            );
        }
    });
}

fn parse_open_uri_target() -> Option<(String, notifications::NotificationTarget)> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for (idx, arg) in args.iter().enumerate() {
        if arg.eq_ignore_ascii_case("--open-uri")
            && let Some(uri) = args.get(idx + 1)
            && let Some(target) = notifications::NotificationTarget::from_uri(uri)
        {
            return Some((uri.clone(), target));
        }
        if let Some(target) = notifications::NotificationTarget::from_uri(arg) {
            return Some((arg.clone(), target));
        }
    }
    None
}

struct DailyDiagnosticWriter {
    logs_dir: Option<std::path::PathBuf>,
    file_state: std::sync::Arc<std::sync::Mutex<(String, Option<std::fs::File>)>>,
}

struct DiagnosticLineWriter {
    logs_dir: Option<std::path::PathBuf>,
    file_state: std::sync::Arc<std::sync::Mutex<(String, Option<std::fs::File>)>>,
}

impl std::io::Write for DiagnosticLineWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buf);
        if let Some(dir) = &self.logs_dir
            && let Ok(mut guard) = self.file_state.lock()
        {
            let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
            if guard.0 != today || guard.1.is_none() {
                let _ = std::fs::create_dir_all(dir);
                let path = dir.join(format!("altair-diag-{today}.log"));
                guard.1 = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .ok();
                guard.0 = today;
            }
            if let Some(file) = guard.1.as_mut() {
                let _ = file.write_all(buf);
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let _ = std::io::stderr().flush();
        if let Ok(mut guard) = self.file_state.lock()
            && let Some(file) = guard.1.as_mut()
        {
            let _ = file.flush();
        }
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for DailyDiagnosticWriter {
    type Writer = DiagnosticLineWriter;

    fn make_writer(&'a self) -> Self::Writer {
        DiagnosticLineWriter {
            logs_dir: self.logs_dir.clone(),
            file_state: self.file_state.clone(),
        }
    }
}

fn main() {
    if let Some(exit_code) = cli::run_cli_with_args(std::env::args(), true) {
        std::process::exit(exit_code);
    }

    let resolved_paths = AppPaths::resolve().ok();
    let diag_writer = DailyDiagnosticWriter {
        logs_dir: resolved_paths.as_ref().map(AppPaths::logs_dir),
        file_state: std::sync::Arc::new(std::sync::Mutex::new((String::new(), None))),
    };

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "altair=info".into()),
        )
        .with_ansi(false)
        .with_writer(diag_writer)
        .init();

    let background_check = std::env::args().any(|a| a.eq_ignore_ascii_case("--background-check"));
    let open_uri_pair = parse_open_uri_target();
    let open_uri_target = open_uri_pair.as_ref().map(|(_, t)| t.clone());
    let force_open = open_uri_target.is_some()
        || std::env::args().any(|a| {
            a.eq_ignore_ascii_case("--open-window") || a.eq_ignore_ascii_case("--show-window")
        });
    let force_minimized = std::env::args().any(|a| a.eq_ignore_ascii_case("--minimized"));
    let is_relaunch = std::env::args().any(|a| a.eq_ignore_ascii_case("--relaunch"));

    if background_check && single_instance::is_gui_instance_running() {
        return;
    }

    let _instance_guard = if !background_check {
        match single_instance::acquire_single_instance(is_relaunch) {
            single_instance::AcquireOutcome::Primary(guard) => Some(guard),
            single_instance::AcquireOutcome::DuplicateRunning => {
                if !force_minimized {
                    if let Some((raw_uri, target)) = &open_uri_pair
                        && target.to_wparam() == notifications::PENDING_URI_WPARAM
                    {
                        let _ = single_instance::signal_existing_instance_with_uri(raw_uri);
                    } else {
                        let target_code = open_uri_target.as_ref().map_or(0, |t| t.to_wparam());
                        let _ = single_instance::signal_existing_instance_with_target(target_code);
                    }
                }
                return;
            }
        }
    } else {
        None
    };

    // When launched at Windows sign-in or Task Scheduler, Explorer may set cwd to System32.
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        let _ = std::env::set_current_dir(exe_dir);
    }

    if let Some(paths) = &resolved_paths {
        altair_pm::cleanup_self_update_leftovers(&paths.self_update_dir());
        let toast_icon = if altair_core::is_debug_build() {
            ALTAIR_DEV_ICON_PNG
        } else {
            ALTAIR_ICON_PNG
        };
        notifications::init_windows_notifications(&paths.cache_dir, toast_icon);
    }

    let loaded_settings = resolved_paths
        .as_ref()
        .and_then(|p| AltairSettings::load(&p.config_path()).ok());
    if let (Some(paths), Some(settings)) = (&resolved_paths, &loaded_settings) {
        let _ = altair_core::prune_diagnostic_logs_by_age(
            &paths.logs_dir(),
            settings.diagnostic_log_retention_days,
        );
    } else if let Some(paths) = &resolved_paths {
        let _ = altair_core::prune_diagnostic_logs_by_age(&paths.logs_dir(), 14);
    }

    if background_check {
        if let (Some(paths), Some(settings)) = (&resolved_paths, &loaded_settings) {
            run_background_scheduler_pass(paths, settings);
        }
        return;
    }

    let start_minimized = if force_open {
        false
    } else if force_minimized {
        true
    } else {
        loaded_settings
            .as_ref()
            .is_some_and(|s| s.start_minimized_to_tray)
    };
    let saved_placement = loaded_settings.as_ref().and_then(|s| s.window_placement);

    gpui_kit::application()
        .with_assets(AltairAssets)
        .run(move |cx| {
            gpui_kit::init(cx);

            let fallback = Bounds::centered(None, size(px(1240.0), px(820.0)), cx);
            let display_rects: Vec<Bounds<Pixels>> =
                cx.displays().into_iter().map(|d| d.bounds()).collect();
            let initial_bounds =
                resolve_window_bounds_for_displays(saved_placement, &display_rects, fallback);

            let options = WindowOptions {
                window_bounds: Some(initial_bounds),
                window_min_size: Some(size(px(900.0), px(620.0))),
                titlebar: Some(TitleBar::title_bar_options()),
                window_background: WindowBackgroundAppearance::Blurred,
                show: !start_minimized,
                app_id: Some(notifications::ALTAIR_AUMID.to_string()),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                let target = open_uri_target.clone();
                cx.new(|cx| AltairApp::new(window, start_minimized, target, cx))
            })
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
mod tests {
    use super::resolve_window_bounds_for_displays;
    use altair_core::{WindowModeState, WindowPlacementState};
    use gpui_kit::{Bounds, WindowBounds, point, px, size};

    #[test]
    fn saved_window_bounds_preserve_mode_and_clamp_disconnected_monitors() {
        let displays = vec![Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(1920.0), px(1080.0)),
        )];
        let fallback = Bounds::new(point(px(340.0), px(130.0)), size(px(1240.0), px(820.0)));

        let valid_max = WindowPlacementState {
            mode: WindowModeState::Maximized,
            x: 120.0,
            y: 80.0,
            width: 1400.0,
            height: 900.0,
        };
        assert!(matches!(
            resolve_window_bounds_for_displays(Some(valid_max), &displays, fallback),
            WindowBounds::Maximized(b) if b.origin.x == px(120.0) && b.size.width == px(1400.0)
        ));

        let disconnected_monitor = WindowPlacementState {
            mode: WindowModeState::Windowed,
            x: 3200.0,
            y: 400.0,
            width: 1100.0,
            height: 760.0,
        };
        assert!(matches!(
            resolve_window_bounds_for_displays(Some(disconnected_monitor), &displays, fallback),
            WindowBounds::Windowed(b) if b.origin == fallback.origin && b.size.width == px(1100.0)
        ));
    }
}
