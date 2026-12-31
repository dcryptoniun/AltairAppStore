use super::{
    CliExecMode, CliInstallArgs, PackCliAction, RestorePointsCliAction, SettingsCliAction,
    StartupCliAction, canonical_source_slug, collect_unified_local_inventory,
    detect_cli_target_source, exit_code_for_error, parse_cli_target_spec, run_install_cli,
    validate_id_for_source,
};
use altair_core::{
    AltairBundle, AltairSettings, AppPaths, CleanerCategoryId, CleanerItem, FavoriteAppEntry,
    PackageSourceKind, delete_custom_pack, format_bytes, load_custom_packs, save_custom_pack,
};
use altair_pm::uninstaller::{
    RestorePointRequest, create_restore_point, delete_restore_point, list_restore_points,
};
use altair_pm::{
    BunProvider, CargoProvider, ChocoProvider, DotNetToolProvider, MsStoreProvider, NpmProvider,
    PackageProvider, PipProvider, PipxProvider, PowerShellGalleryProvider, ProgressEvent,
    ScoopProvider, StartupAppEntry, UvToolProvider, VcpkgProvider, WingetProvider, concise_error,
    delete_startup_app_entry, execute_cleaner_plan, find_duplicate_app_groups, list_startup_apps,
    set_startup_app_enabled,
};

fn parse_bool_flag(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn opt_string_value(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn startup_entry_json(e: &StartupAppEntry) -> serde_json::Value {
    serde_json::json!({
        "id": e.id,
        "name": e.name,
        "command": e.command,
        "target_path": e.target_path,
        "target_exists": e.target_exists,
        "publisher": e.publisher,
        "location": e.location,
        "location_detail": e.location_detail,
        "enabled": e.enabled,
        "is_protected": e.is_protected,
    })
}

fn find_startup_entry(entries: &[StartupAppEntry], query: &str) -> Result<StartupAppEntry, String> {
    let q = query.trim();
    if let Some(exact) = entries.iter().find(|e| e.id.eq_ignore_ascii_case(q)) {
        return Ok(exact.clone());
    }
    let by_name: Vec<&StartupAppEntry> = entries
        .iter()
        .filter(|e| e.name.eq_ignore_ascii_case(q))
        .collect();
    match by_name.as_slice() {
        [only] => Ok((*only).clone()),
        [] => Err(format!("No startup entry matched `{q}`.")),
        many => Err(format!(
            "Ambiguous startup name `{q}` ({} matches). Pass the exact ID from `altair startup list`.",
            many.len()
        )),
    }
}

pub(super) async fn run_uninstall_cli(
    settings: &AltairSettings,
    raw_id: String,
    explicit_source: Option<PackageSourceKind>,
    yes: bool,
    json: bool,
) -> i32 {
    let (prefix_src, clean_id) = match explicit_source {
        Some(src) => match validate_id_for_source(src, &raw_id) {
            Ok(id) => (Some(src), id),
            Err(err) => {
                eprintln!("altair error: {err}");
                return 2;
            }
        },
        None => match parse_cli_target_spec(&raw_id) {
            Ok(parsed) => parsed,
            Err(err) => {
                eprintln!("altair error: {err}");
                return 2;
            }
        },
    };
    let source = match prefix_src {
        Some(src) => src,
        None => detect_cli_target_source(settings, &clean_id).await,
    };
    if source == PackageSourceKind::Unknown || source == PackageSourceKind::GitHub {
        eprintln!(
            "Headless uninstall is not supported for source `{}` ({clean_id}).",
            canonical_source_slug(source)
        );
        return 3;
    }
    if altair_core::is_altair_target(Some(source), &clean_id) {
        eprintln!("Refusing to uninstall the running Altair CLI executable ({clean_id}).");
        return 1;
    }
    if !yes {
        eprintln!(
            "Refusing to uninstall [{}] {clean_id} without --yes confirmation.",
            source.display_name()
        );
        return 1;
    }

    if !json {
        println!("Uninstalling [{}] {clean_id}...", source.display_name());
    }
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    let quiet = json;
    tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            if !quiet && let ProgressEvent::LogLine(line) = ev {
                println!("  {line}");
            }
        }
    });

    let op_res = match source {
        PackageSourceKind::MsStore => MsStoreProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::Scoop => ScoopProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::Chocolatey => ChocoProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::Npm => NpmProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::Pipx => PipxProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::UvTool => UvToolProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::DotNet => DotNetToolProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::Cargo => CargoProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::PowerShellGallery => {
            PowerShellGalleryProvider::new()
                .uninstall(&clean_id, tx)
                .await
        }
        PackageSourceKind::Bun => BunProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::Pip => PipProvider::new().uninstall(&clean_id, tx).await,
        PackageSourceKind::Vcpkg => VcpkgProvider::new().uninstall(&clean_id, tx).await,
        _ => WingetProvider.uninstall(&clean_id, tx).await,
    };

    match op_res {
        Ok(()) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "status": "ok",
                        "id": clean_id,
                        "source": canonical_source_slug(source),
                    })
                );
            } else {
                println!("Uninstalled [{}] {clean_id}.", source.display_name());
            }
            0
        }
        Err(err) => {
            eprintln!("Failed to uninstall {clean_id}: {}", concise_error(&err));
            exit_code_for_error(&err)
        }
    }
}

pub(super) fn run_startup_cli(action: StartupCliAction, json: bool) -> i32 {
    let entries = list_startup_apps();
    match action {
        StartupCliAction::List => {
            if json {
                let rows: Vec<serde_json::Value> = entries.iter().map(startup_entry_json).collect();
                match serde_json::to_string_pretty(&rows) {
                    Ok(text) => println!("{text}"),
                    Err(err) => {
                        eprintln!("JSON serialization failed: {err}");
                        return 1;
                    }
                }
            } else if entries.is_empty() {
                println!("No startup entries found.");
            } else {
                println!("{} startup entr(y/ies):", entries.len());
                for e in &entries {
                    let state = if e.enabled { "enabled" } else { "disabled" };
                    let prot = if e.is_protected { " [protected]" } else { "" };
                    println!("  - [{state}]{prot} {} (id: {})", e.name, e.id);
                }
            }
            0
        }
        StartupCliAction::Enable { id } | StartupCliAction::Disable { id } => {
            let enable = matches!(action, StartupCliAction::Enable { .. });
            let entry = match find_startup_entry(&entries, &id) {
                Ok(e) => e,
                Err(msg) => {
                    eprintln!("altair error: {msg}");
                    return 3;
                }
            };
            if entry.is_protected {
                eprintln!(
                    "Refusing to modify protected Windows startup entry: {}",
                    entry.name
                );
                return 1;
            }
            match set_startup_app_enabled(&entry, enable) {
                Ok(()) => {
                    let verb = if enable { "enabled" } else { "disabled" };
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "status": "ok",
                                "id": entry.id,
                                "name": entry.name,
                                "enabled": enable,
                            })
                        );
                    } else {
                        println!("Startup entry `{}` {verb}.", entry.name);
                    }
                    0
                }
                Err(err) => {
                    eprintln!("Failed to update startup entry `{}`: {err}", entry.name);
                    1
                }
            }
        }
        StartupCliAction::Remove { id, yes } => {
            let entry = match find_startup_entry(&entries, &id) {
                Ok(e) => e,
                Err(msg) => {
                    eprintln!("altair error: {msg}");
                    return 3;
                }
            };
            if entry.is_protected {
                eprintln!(
                    "Refusing to remove protected Windows startup entry: {}",
                    entry.name
                );
                return 1;
            }
            if !yes {
                eprintln!(
                    "Refusing to remove startup entry `{}` without --yes confirmation.",
                    entry.name
                );
                return 1;
            }
            match delete_startup_app_entry(&entry) {
                Ok(()) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "status": "ok",
                                "id": entry.id,
                                "name": entry.name,
                                "removed": true,
                            })
                        );
                    } else {
                        println!("Removed startup entry `{}`.", entry.name);
                    }
                    0
                }
                Err(err) => {
                    eprintln!("Failed to remove startup entry `{}`: {err}", entry.name);
                    1
                }
            }
        }
    }
}

pub(super) async fn run_pack_cli(
    action: PackCliAction,
    paths: &AppPaths,
    settings: &AltairSettings,
    json: bool,
) -> i32 {
    let packs_dir = paths.packs_dir();
    match action {
        PackCliAction::List => {
            let packs = load_custom_packs(&packs_dir);
            if json {
                let rows: Vec<serde_json::Value> = packs
                    .iter()
                    .map(|p| {
                        serde_json::json!({
                            "name": p.meta.name,
                            "slug": p.file_slug(),
                            "apps": p.apps.len(),
                            "dev_tools": p.dev_tools.len(),
                        })
                    })
                    .collect();
                match serde_json::to_string_pretty(&rows) {
                    Ok(text) => println!("{text}"),
                    Err(err) => {
                        eprintln!("JSON serialization failed: {err}");
                        return 1;
                    }
                }
            } else if packs.is_empty() {
                println!("No saved custom packs found.");
            } else {
                println!("{} saved pack(s):", packs.len());
                for p in &packs {
                    println!(
                        "  - {} (slug: {}, {} app(s), {} dev tool(s))",
                        p.meta.name,
                        p.file_slug(),
                        p.apps.len(),
                        p.dev_tools.len()
                    );
                }
            }
            0
        }
        PackCliAction::Create {
            name,
            from_installed,
            out_path,
        } => {
            let bundle = if from_installed {
                match collect_unified_local_inventory(settings).await {
                    Ok(scan) => AltairBundle::from_installed(&name, &scan.apps),
                    Err(err) => {
                        eprintln!("Failed to scan installed apps: {}", concise_error(&err));
                        return 1;
                    }
                }
            } else {
                AltairBundle::from_favorites(&name, &settings.favorite_apps)
            };
            let saved = match out_path {
                Some(path) => bundle.save_to_file(&path).map(|()| path),
                None => save_custom_pack(&packs_dir, &bundle),
            };
            match saved {
                Ok(path) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "status": "ok",
                                "name": bundle.meta.name,
                                "slug": bundle.file_slug(),
                                "apps": bundle.apps.len(),
                                "path": path.display().to_string(),
                            })
                        );
                    } else {
                        println!(
                            "Saved pack `{}` ({} app(s)) to {}.",
                            bundle.meta.name,
                            bundle.apps.len(),
                            path.display()
                        );
                    }
                    0
                }
                Err(err) => {
                    eprintln!("Failed to save pack: {err}");
                    1
                }
            }
        }
        PackCliAction::Import { path, install, yes } => {
            let bundle = match AltairBundle::load_from_file(&path) {
                Ok(b) => b,
                Err(err) => {
                    eprintln!("Failed to load pack `{}`: {err}", path.display());
                    return 1;
                }
            };
            let saved_path = match save_custom_pack(&packs_dir, &bundle) {
                Ok(p) => p,
                Err(err) => {
                    eprintln!("Failed to save imported pack: {err}");
                    return 1;
                }
            };
            if !install {
                if json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "status": "ok",
                            "name": bundle.meta.name,
                            "slug": bundle.file_slug(),
                            "apps": bundle.apps.len(),
                            "path": saved_path.display().to_string(),
                            "installed": false,
                        })
                    );
                } else {
                    println!(
                        "Imported pack `{}` ({} app(s)) to {}.",
                        bundle.meta.name,
                        bundle.apps.len(),
                        saved_path.display()
                    );
                }
                return 0;
            }
            install_bundle_apps(paths, settings, &bundle, yes, json).await
        }
        PackCliAction::Install { name, yes } => {
            let packs = load_custom_packs(&packs_dir);
            let Some(bundle) = packs.into_iter().find(|p| {
                p.meta.name.eq_ignore_ascii_case(&name) || p.file_slug().eq_ignore_ascii_case(&name)
            }) else {
                eprintln!("No saved pack found matching `{name}`.");
                return 3;
            };
            install_bundle_apps(paths, settings, &bundle, yes, json).await
        }
        PackCliAction::Delete { name, yes } => {
            if !yes {
                eprintln!("Refusing to delete pack `{name}` without --yes confirmation.");
                return 1;
            }
            match delete_custom_pack(&packs_dir, &name) {
                Ok(()) => {
                    if json {
                        println!("{}", serde_json::json!({ "status": "ok", "deleted": name }));
                    } else {
                        println!("Deleted pack `{name}`.");
                    }
                    0
                }
                Err(err) => {
                    eprintln!("Failed to delete pack `{name}`: {err}");
                    1
                }
            }
        }
    }
}

async fn install_bundle_apps(
    paths: &AppPaths,
    settings: &AltairSettings,
    bundle: &AltairBundle,
    yes: bool,
    json: bool,
) -> i32 {
    if !yes {
        eprintln!(
            "Refusing to install {} app(s) from pack `{}` without --yes confirmation.",
            bundle.apps.len(),
            bundle.meta.name
        );
        return 1;
    }
    let mut succeeded = 0usize;
    let mut failed = 0usize;
    for app in &bundle.apps {
        let code = run_install_cli(
            paths,
            settings,
            CliInstallArgs {
                id: app.package_id.clone(),
                source: Some(app.source),
                version: app.version.clone(),
                mode: CliExecMode::Headless,
                focus: false,
                json,
            },
        )
        .await;
        if code == 0 {
            succeeded += 1;
        } else {
            failed += 1;
        }
    }
    if failed == 0 {
        0
    } else if succeeded > 0 {
        4
    } else {
        1
    }
}

pub(super) fn run_favorites_add_cli(
    paths: &AppPaths,
    settings: &AltairSettings,
    id: String,
    source: Option<PackageSourceKind>,
    name: Option<String>,
    json: bool,
) -> i32 {
    let canonical_key = id.trim().to_ascii_lowercase();
    if canonical_key.is_empty() {
        eprintln!("altair error: favorite ID cannot be empty");
        return 2;
    }
    let mut updated = settings.clone();
    if updated
        .favorite_apps
        .iter()
        .any(|f| f.canonical_key.eq_ignore_ascii_case(&canonical_key))
    {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "status": "ok",
                    "already_favorited": true,
                    "canonical_key": canonical_key,
                })
            );
        } else {
            println!("`{id}` is already in Favorites.");
        }
        return 0;
    }
    let display_name = name.unwrap_or_else(|| id.clone());
    updated.favorite_apps.push(FavoriteAppEntry {
        canonical_key: canonical_key.clone(),
        display_name: display_name.clone(),
        catalog_slug: None,
        preferred_source: source,
        package_id: Some(id.clone()),
        added_at_utc: chrono::Utc::now().to_rfc3339(),
    });
    if let Err(err) = updated.save(&paths.config_path()) {
        eprintln!("Failed to save settings: {err}");
        return 1;
    }
    if json {
        println!(
            "{}",
            serde_json::json!({
                "status": "ok",
                "added": true,
                "canonical_key": canonical_key,
                "name": display_name,
            })
        );
    } else {
        println!("Added `{display_name}` ({id}) to Favorites.");
    }
    0
}

pub(super) fn run_favorites_remove_cli(
    paths: &AppPaths,
    settings: &AltairSettings,
    id: String,
    json: bool,
) -> i32 {
    let needle = id.trim();
    let mut updated = settings.clone();
    let before = updated.favorite_apps.len();
    updated.favorite_apps.retain(|f| {
        !f.canonical_key.eq_ignore_ascii_case(needle)
            && f.package_id
                .as_deref()
                .is_none_or(|p| !p.eq_ignore_ascii_case(needle))
            && f.catalog_slug
                .as_deref()
                .is_none_or(|s| !s.eq_ignore_ascii_case(needle))
    });
    let removed = before - updated.favorite_apps.len();
    if removed == 0 {
        eprintln!("No favorite entry matched `{needle}`.");
        return 3;
    }
    if let Err(err) = updated.save(&paths.config_path()) {
        eprintln!("Failed to save settings: {err}");
        return 1;
    }
    if json {
        println!(
            "{}",
            serde_json::json!({ "status": "ok", "removed": removed, "target": needle })
        );
    } else {
        println!("Removed {removed} favorite(s) matching `{needle}`.");
    }
    0
}

pub(super) async fn run_duplicates_cli(settings: &AltairSettings, json: bool) -> i32 {
    let scan = match collect_unified_local_inventory(settings).await {
        Ok(res) => res,
        Err(err) => {
            eprintln!("Installed inventory scan failed: {}", concise_error(&err));
            return 1;
        }
    };
    let groups = find_duplicate_app_groups(&scan.apps, false);
    if json {
        let rows: Vec<serde_json::Value> = groups
            .iter()
            .map(|g| {
                let members: Vec<serde_json::Value> = g
                    .member_indices
                    .iter()
                    .enumerate()
                    .filter_map(|(pos, &idx)| {
                        scan.apps.get(idx).map(|app| {
                            serde_json::json!({
                                "name": app.name,
                                "id": app.effective_package_id(),
                                "source": canonical_source_slug(app.source),
                                "version": app.installed_version,
                                "recommended_keep": pos == g.recommended_member_pos,
                            })
                        })
                    })
                    .collect();
                let reasons: Vec<&str> = g.reasons.iter().map(|r| r.label()).collect();
                serde_json::json!({
                    "group_key": g.group_key,
                    "display_name": g.display_name,
                    "reasons": reasons,
                    "members": members,
                })
            })
            .collect();
        match serde_json::to_string_pretty(&rows) {
            Ok(text) => println!("{text}"),
            Err(err) => {
                eprintln!("JSON serialization failed: {err}");
                return 1;
            }
        }
    } else if groups.is_empty() {
        println!("No duplicate installed applications detected.");
    } else {
        println!("{} duplicate app group(s) detected:", groups.len());
        for g in &groups {
            let reasons: Vec<&str> = g.reasons.iter().map(|r| r.label()).collect();
            println!("  - {} ({})", g.display_name, reasons.join(", "));
            for (pos, &idx) in g.member_indices.iter().enumerate() {
                if let Some(app) = scan.apps.get(idx) {
                    let keep = if pos == g.recommended_member_pos {
                        " [keep]"
                    } else {
                        ""
                    };
                    println!(
                        "      [{}] {} ({}) v{}{keep}",
                        app.source.display_name(),
                        app.name,
                        app.effective_package_id(),
                        app.installed_version
                    );
                }
            }
        }
    }
    0
}

pub(super) fn run_restore_points_cli(action: RestorePointsCliAction, json: bool) -> i32 {
    match action {
        RestorePointsCliAction::List => {
            let status = list_restore_points();
            if json {
                match serde_json::to_string_pretty(&status) {
                    Ok(text) => println!("{text}"),
                    Err(err) => {
                        eprintln!("JSON serialization failed: {err}");
                        return 1;
                    }
                }
            } else {
                println!(
                    "System Restore enabled: {} (requires admin: {})",
                    status.enabled, status.requires_admin
                );
                if let Some(err) = &status.error {
                    eprintln!("Warning: {err}");
                }
                if status.points.is_empty() {
                    println!("No restore points found.");
                } else {
                    for p in &status.points {
                        println!(
                            "  - #{} {} ({}) [{}]",
                            p.sequence_number,
                            p.description,
                            p.type_label(),
                            p.creation_time
                        );
                    }
                }
            }
            0
        }
        RestorePointsCliAction::Create { description } => {
            let outcome = create_restore_point(&RestorePointRequest { description });
            if json {
                match serde_json::to_string_pretty(&outcome) {
                    Ok(text) => println!("{text}"),
                    Err(err) => {
                        eprintln!("JSON serialization failed: {err}");
                        return 1;
                    }
                }
            } else {
                println!("{}", outcome.message);
            }
            if outcome.created || outcome.skipped_throttled {
                0
            } else {
                1
            }
        }
        RestorePointsCliAction::Delete {
            sequence_number,
            yes,
        } => {
            if !yes {
                eprintln!(
                    "Refusing to delete restore point #{sequence_number} without --yes confirmation."
                );
                return 1;
            }
            match delete_restore_point(sequence_number) {
                Ok(()) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "status": "ok",
                                "deleted_sequence_number": sequence_number,
                            })
                        );
                    } else {
                        println!("Deleted restore point #{sequence_number}.");
                    }
                    0
                }
                Err(err) => {
                    eprintln!("Failed to delete restore point #{sequence_number}: {err}");
                    1
                }
            }
        }
    }
}

fn read_setting_value(s: &AltairSettings, key: &str) -> Option<String> {
    let val = match key {
        "language" => s.language.clone().unwrap_or_else(|| "auto".to_string()),
        "use_official_catalog" => s.use_official_catalog.to_string(),
        "catalog_manifest_url" => s.catalog_manifest_url.clone().unwrap_or_default(),
        "proxy_url" => s.proxy_url.clone().unwrap_or_default(),
        "launch_at_login" => s.launch_at_login.to_string(),
        "start_minimized_to_tray" => s.start_minimized_to_tray.to_string(),
        "minimize_to_tray_on_close" => s.minimize_to_tray_on_close.to_string(),
        "auto_elevate_admin_packages" => s.auto_elevate_admin_packages.to_string(),
        "cleaner_use_recycle_bin" => s.cleaner_use_recycle_bin.to_string(),
        "enable_winget" => s.enable_winget.to_string(),
        "enable_msstore" => s.enable_msstore.to_string(),
        "enable_scoop" => s.enable_scoop.to_string(),
        "enable_chocolatey" => s.enable_chocolatey.to_string(),
        "enable_npm" => s.enable_npm.to_string(),
        "enable_pipx" => s.enable_pipx.to_string(),
        "enable_uv_tool" => s.enable_uv_tool.to_string(),
        "enable_dotnet_tools" => s.enable_dotnet_tools.to_string(),
        "enable_cargo" => s.enable_cargo.to_string(),
        "enable_psgallery" => s.enable_psgallery.to_string(),
        "enable_bun" => s.enable_bun.to_string(),
        "enable_pip" => s.enable_pip.to_string(),
        "enable_vcpkg" => s.enable_vcpkg.to_string(),
        _ => return None,
    };
    Some(val)
}

const CLI_SETTING_KEYS: &[&str] = &[
    "language",
    "use_official_catalog",
    "catalog_manifest_url",
    "proxy_url",
    "launch_at_login",
    "start_minimized_to_tray",
    "minimize_to_tray_on_close",
    "auto_elevate_admin_packages",
    "cleaner_use_recycle_bin",
    "enable_winget",
    "enable_msstore",
    "enable_scoop",
    "enable_chocolatey",
    "enable_npm",
    "enable_pipx",
    "enable_uv_tool",
    "enable_dotnet_tools",
    "enable_cargo",
    "enable_psgallery",
    "enable_bun",
    "enable_pip",
    "enable_vcpkg",
];

pub(super) fn run_settings_cli(
    action: SettingsCliAction,
    paths: &AppPaths,
    settings: &AltairSettings,
    json: bool,
) -> i32 {
    match action {
        SettingsCliAction::List => {
            if json {
                let mut map = serde_json::Map::new();
                for &k in CLI_SETTING_KEYS {
                    if let Some(v) = read_setting_value(settings, k) {
                        map.insert(k.to_string(), serde_json::Value::String(v));
                    }
                }
                println!("{}", serde_json::Value::Object(map));
            } else {
                for &k in CLI_SETTING_KEYS {
                    if let Some(v) = read_setting_value(settings, k) {
                        println!("{k} = {v}");
                    }
                }
            }
            0
        }
        SettingsCliAction::Get { key } => {
            let norm = key.to_ascii_lowercase();
            let Some(val) = read_setting_value(settings, &norm) else {
                eprintln!(
                    "Unknown or restricted setting key `{key}` (run `altair settings list` for supported keys)."
                );
                return 2;
            };
            if json {
                println!("{}", serde_json::json!({ "key": norm, "value": val }));
            } else {
                println!("{val}");
            }
            0
        }
        SettingsCliAction::Set { key, value } => {
            let norm = key.to_ascii_lowercase();
            let mut updated = settings.clone();
            match norm.as_str() {
                "language" => {
                    updated.language = match value.trim() {
                        "" | "auto" | "none" => None,
                        other => Some(other.to_string()),
                    };
                }
                "catalog_manifest_url" => {
                    updated.catalog_manifest_url = opt_string_value(&value);
                }
                "proxy_url" => {
                    updated.proxy_url = opt_string_value(&value);
                }
                bool_key => {
                    let Some(parsed) = parse_bool_flag(&value) else {
                        eprintln!("Invalid boolean value `{value}` (expected: true/false).");
                        return 2;
                    };
                    match bool_key {
                        "use_official_catalog" => updated.use_official_catalog = parsed,
                        "launch_at_login" => updated.launch_at_login = parsed,
                        "start_minimized_to_tray" => updated.start_minimized_to_tray = parsed,
                        "minimize_to_tray_on_close" => updated.minimize_to_tray_on_close = parsed,
                        "auto_elevate_admin_packages" => {
                            updated.auto_elevate_admin_packages = parsed
                        }
                        "cleaner_use_recycle_bin" => updated.cleaner_use_recycle_bin = parsed,
                        "enable_winget" => updated.enable_winget = parsed,
                        "enable_msstore" => updated.enable_msstore = parsed,
                        "enable_scoop" => updated.enable_scoop = parsed,
                        "enable_chocolatey" => updated.enable_chocolatey = parsed,
                        "enable_npm" => updated.enable_npm = parsed,
                        "enable_pipx" => updated.enable_pipx = parsed,
                        "enable_uv_tool" => updated.enable_uv_tool = parsed,
                        "enable_dotnet_tools" => updated.enable_dotnet_tools = parsed,
                        "enable_cargo" => updated.enable_cargo = parsed,
                        "enable_psgallery" => updated.enable_psgallery = parsed,
                        "enable_bun" => updated.enable_bun = parsed,
                        "enable_pip" => updated.enable_pip = parsed,
                        "enable_vcpkg" => updated.enable_vcpkg = parsed,
                        _ => {
                            eprintln!("Unknown or restricted setting key `{key}`.");
                            return 2;
                        }
                    }
                }
            }
            if let Err(err) = updated.save(&paths.config_path()) {
                eprintln!("Failed to save settings: {err}");
                return 1;
            }
            let stored = read_setting_value(&updated, &norm).unwrap_or_default();
            if json {
                println!(
                    "{}",
                    serde_json::json!({ "status": "ok", "key": norm, "value": stored })
                );
            } else {
                println!("{norm} = {stored}");
            }
            0
        }
    }
}

pub(super) struct CleanApplyArgs {
    pub(super) age_hours: u64,
    pub(super) category: Option<String>,
    pub(super) nobin: bool,
    pub(super) yes: bool,
    pub(super) json: bool,
}

pub(super) async fn run_clean_apply_cli(
    args: CleanApplyArgs,
    paths: &AppPaths,
    settings: &AltairSettings,
) -> i32 {
    let CleanApplyArgs {
        age_hours,
        category,
        nobin,
        yes,
        json,
    } = args;

    let filter_cat = match category.as_deref() {
        Some(raw) => match CleanerCategoryId::parse(raw) {
            Some(id) => Some(id),
            None => {
                eprintln!("Unknown cleaner category `{raw}`.");
                return 2;
            }
        },
        None => None,
    };

    let installed_refs: Vec<altair_pm::InstalledComponentRef> =
        match collect_unified_local_inventory(settings).await {
            Ok(res) => res
                .apps
                .into_iter()
                .map(|inst| altair_pm::InstalledComponentRef {
                    name: inst.name,
                    publisher: inst.publisher,
                    install_location: inst.install_location,
                })
                .collect(),
            Err(_) => Vec::new(),
        };

    let paths_bg = paths.clone();
    let report = match tokio::task::spawn_blocking(move || {
        altair_pm::scan_all_cleaner_targets(&paths_bg, &installed_refs, age_hours)
    })
    .await
    {
        Ok(r) => r,
        Err(err) => {
            eprintln!("Cleaner scan failed: {err}");
            return 1;
        }
    };

    let selected: Vec<CleanerItem> = report
        .categories
        .into_iter()
        .filter(|c| filter_cat.is_none_or(|want| c.id == want))
        .flat_map(|c| c.items.into_iter())
        .filter(|item| !item.is_running_skipped && (filter_cat.is_some() || item.selected))
        .collect();

    if selected.is_empty() {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "status": "ok",
                    "deleted_items": 0,
                    "reclaimed_bytes": 0,
                    "used_recycle_bin": !nobin,
                })
            );
        } else {
            println!("Nothing eligible to clean.");
        }
        return 0;
    }

    let est_bytes: u64 = selected.iter().map(|i| i.size_bytes).sum();
    let use_recycle_bin = !nobin;

    if !yes {
        let mode_label = if use_recycle_bin {
            "Recycle Bin (safe default)"
        } else {
            "PERMANENT deletion (--nobin)"
        };
        eprintln!(
            "Dry run: {} item(s) (~{}) eligible for {mode_label}. Re-run with --yes to apply.",
            selected.len(),
            format_bytes(est_bytes)
        );
        return 1;
    }

    if nobin {
        eprintln!(
            "[altair warn] --nobin enabled: eligible files will be PERMANENTLY deleted (bypassing the Recycle Bin)."
        );
    }

    let outcome = execute_cleaner_plan(selected, paths, age_hours, use_recycle_bin).await;
    if json {
        match serde_json::to_string_pretty(&outcome.receipt) {
            Ok(text) => println!("{text}"),
            Err(err) => {
                eprintln!("JSON serialization failed: {err}");
                return 1;
            }
        }
    } else {
        let r = &outcome.receipt;
        let mode = if r.used_recycle_bin {
            "moved to Recycle Bin"
        } else {
            "permanently deleted (--nobin)"
        };
        println!(
            "Cleaner complete ({mode}): reclaimed {} across {} file(s) ({} item(s)).",
            format_bytes(r.reclaimed_bytes),
            r.deleted_files,
            r.deleted_items
        );
        if r.skipped_locked > 0
            || r.skipped_recent > 0
            || r.skipped_missing > 0
            || r.blocked_safety > 0
            || r.failed_count > 0
        {
            println!(
                "  Skipped/blocked: locked={}, recent={}, missing={}, safety_blocked={}, failed={}",
                r.skipped_locked,
                r.skipped_recent,
                r.skipped_missing,
                r.blocked_safety,
                r.failed_count
            );
        }
        if let Some(p) = &outcome.receipt_path {
            println!("  Receipt: {}", p.display());
        }
    }
    if outcome.receipt.failed_count == 0 {
        0
    } else {
        1
    }
}
