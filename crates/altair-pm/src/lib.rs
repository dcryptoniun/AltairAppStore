//! Package manager providers (`WinGet`, `Scoop`, `GitHub Releases`), Registry ARP scanner, and cleanup assistant.

pub mod app_paths;
pub mod choco;
pub mod cleaner;
pub mod cleanup;
pub mod cli_path;
pub mod debloat;
pub mod deps;
pub mod drive_scanner;
pub mod duplicates;
pub mod elevated;
pub mod export;
pub mod external_releases;
pub mod footprint;
pub mod github;
pub mod guards;
pub mod location_verify;
pub mod msstore;
pub mod portable_backup;
pub mod powershell;
pub mod process;
pub mod provider;
pub mod providers;
pub mod registry;
pub mod scheduler;
pub mod scoop;
pub mod secrets;
pub mod self_update;
pub mod shortcuts_guard;
pub mod startup;
pub mod tool_paths;
pub mod uninstaller;
pub mod update_merge;
pub mod windows_startup;
pub mod winget;

pub use app_paths::{
    AppPathResolution, KNOWN_CACHE_SUBDIRS, ResolvedAppPath, is_shared_root_name,
    normalize_match_key, resolve_app_paths, subtract_nested_sizes,
};
pub use choco::{ChocoProvider, parse_choco_outdated_output};
pub use cleaner::{
    CleanerEnv, CleanerExecutionOutcome, CleanerTargetRoot, MAX_CLEANER_RECEIPTS,
    cleaner_receipts_dir, clear_cleaner_receipts, execute_cleaner_plan, format_receipt_summary,
    load_cleaner_receipts, scan_all_cleaner_targets, scan_single_category,
};
pub use cleanup::{
    InstalledComponentRef, LeftoverConfidence, LeftoverEntry, LeftoverSafety, LeftoverScanRoot,
    normalize_verbatim_path, revalidate_and_remove_leftover, scan_leftovers,
    scan_leftovers_in_root_specs, scan_leftovers_in_roots, scan_leftovers_with_context,
    validate_candidate_within_roots,
};
pub use cli_path::{
    append_dir_to_path, current_exe_dir, is_cli_in_user_path, path_contains_dir,
    register_cli_in_user_path, remove_dir_from_path, unregister_cli_from_user_path,
};
pub use deps::{
    PackageManagerKind, PackageManagerStatus, check_package_manager_dependencies,
    install_or_update_package_manager, parse_pm_version_output,
};
pub use drive_scanner::{
    DetectedDrive, DriveScanResult, DriveScanSummary, PortableExtractReport, ResolvedScanRoot,
    RootScanReport, RootScanStatus, ScanPolicy, WELL_KNOWN_APP_DIRS,
    backup_portable_dir_before_update, detect_overlapping_custom_root,
    discover_multi_drive_scoop_roots, is_non_default_install_location, list_available_drives,
    match_data_preserve_pattern, read_folder_metadata_hint, resolve_orphan_scan_roots,
    resolve_portable_roots, resolve_scan_roots, scan_custom_and_drive_apps,
    scan_custom_and_drive_apps_with_report, scan_roots_for_apps, scan_roots_for_apps_with_report,
    validate_custom_folder_path,
};
pub use duplicates::{
    DuplicateAppGroup, DuplicateReason, extract_msi_product_guid, find_duplicate_app_groups,
    installed_msi_product_guid,
};
pub use elevated::{
    ElevatedBatchEvent, ElevatedCleanerOp, ElevatedCleanupOp, ElevatedCommandSpec,
    ElevatedDebloatOp, ElevatedStartupOp, ElevatedStartupSpec, find_elevator_executable,
    missing_elevator_message, run_elevated_batch, run_elevated_cleaner_ops,
    run_elevated_debloat_ops, run_elevated_executable, run_elevated_startup_ops,
};
pub use export::{export_powershell_bootstrap, export_winget_import_json};
pub use external_releases::{
    ExternalDownloadMode, ExternalReleaseAsset, ExternalReleaseInfo, ExternalReleaseSource,
    download_external_release_asset, fetch_external_release, is_windows_asset_name,
    parse_dolphin_feed_json, parse_gitea_release_json, parse_gitlab_release_json,
    parse_itchio_page_html, pick_preferred_windows_asset, resolve_dolphin_feed_url,
    resolve_gitea_api_url, resolve_gitlab_api_url, resolve_itchio_page_url,
    sanitize_download_filename, validate_external_https_url,
};
pub use footprint::{
    DirSizeResult, FOOTPRINT_WORKER_THREADS, clean_app_cache_paths, compute_app_footprint,
    measure_dir_logical_size, scan_footprints_batch,
};
pub use github::{
    ExeInstallerFlavor, GitHubAssetKind, GitHubCheckOutcome, GitHubClientConfig,
    GitHubRateLimitStatus, GitHubReleaseAsset, GitHubReleaseInfo, GitHubRepoSearchHit,
    PortableAppReceipt, UploadedBackupGist, apply_github_auth_headers,
    build_exe_installer_arg_candidates, check_github_repo_update,
    check_github_repo_update_with_config, check_github_repo_update_with_options,
    classify_github_asset, clear_github_release_cache, create_start_menu_shortcut,
    default_portable_root, detect_exe_installer_flavor, download_github_release_asset,
    download_github_release_asset_with_progress, evaluate_github_release_for_installed,
    extract_github_portable_zip, extract_github_portable_zip_preserving,
    extract_sha256_from_release_body, fetch_github_releases, fetch_github_releases_with_config,
    fetch_latest_release, fetch_latest_release_with_config, fetch_release_by_tag,
    fetch_release_by_tag_with_config, fetch_trusted_release_bytes, find_checksum_asset,
    find_primary_portable_exe, github_asset_pattern_matches, is_version_newer_loose,
    last_github_rate_limit_status, list_compatible_windows_assets,
    list_compatible_windows_assets_with_hints, parse_winget_installer_sha256, pick_windows_asset,
    pick_windows_asset_with_hints, pick_windows_asset_with_options,
    probe_github_rate_limit_with_config, record_github_headers_from_response,
    reset_github_rate_limit_status, resolve_release_asset_sha256, sanitize_portable_folder_name,
    scan_portable_github_apps, scan_portable_github_apps_in_roots, search_github_repositories,
    search_github_repositories_with_config, uninstall_github_portable_app,
    uninstall_github_portable_app_in_roots, upload_backup_gist, upload_backup_gist_with_config,
    write_portable_receipt,
};
pub use guards::{
    CloseProcessOutcome, ConnectivityState, GuardBlock, GuardStatus, check_internet_connectivity,
    close_processes_gracefully_then_force, evaluate_guards, evaluate_guards_with_connectivity,
    evaluate_guards_with_signals, is_app_running, is_in_quiet_hours, is_internet_available,
    matched_running_processes, running_process_names,
};
pub use location_verify::{
    LocationVerificationOutcome, LocationVerificationStatus, expand_env_vars_with,
    normalize_location_for_compare, verify_post_update_location,
};
pub use msstore::{
    MsStoreProvider, is_msix_package_id, is_msstore_framework_id, parse_msstore_list_table,
    parse_msstore_upgrade_table,
};
pub use portable_backup::{
    BACKUP_MANIFEST_FILENAME, BACKUP_MANIFEST_SCHEMA_VERSION, BackupManifest, BackupPolicy,
    BackupReport, RestoreReport, backup_portable_dir_with_report,
    load_and_validate_backup_manifest, restore_portable_backup_dir,
    validate_manifest_relative_path,
};
pub use powershell::{find_pwsh7_path, is_pwsh7_executable, resolve_powershell_exe};
pub use process::{
    ChildJobGuard, lower_current_thread_priority, spawn_low_priority_blocking, strip_ansi_escapes,
    validate_package_identifier, validate_scoop_target,
};
pub use provider::{
    InstallRequest, InventoryScanReport, PackageProvider, PackageUpdateInfo, ProgressEvent,
    ProviderDiagnosticEntry, ProviderError, ProviderHealthState, concise_error,
};
pub use providers::{
    BunProvider, CargoCrateHit, CargoProvider, DotNetToolHit, DotNetToolProvider, NpmPackageHit,
    NpmProvider, PipProvider, PipxProvider, PowerShellGalleryProvider, PsGalleryModuleHit,
    UvToolProvider, VcpkgPortHit, VcpkgProvider, parse_bun_global_package_json,
    parse_bun_pm_ls_output, parse_cargo_crates2_json, parse_dotnet_tool_list_global,
    parse_npm_ls_json, parse_npm_outdated_json, parse_pip_list_json, parse_pip_outdated_json,
    parse_pipx_list_json, parse_psgallery_installed_json, parse_uv_tool_list,
    parse_vcpkg_list_json, parse_vcpkg_upgrade_plan, search_cargo_crates, search_npm_packages,
    search_psgallery_modules, validate_cargo_crate_id, validate_dotnet_tool_id,
    validate_npm_package_id, validate_psgallery_module_id, validate_python_tool_name,
    validate_vcpkg_port_id,
};
pub use registry::{
    build_quiet_arp_uninstall_command, execute_arp_uninstall, normalize_app_name,
    parse_windows_command_line, scan_registry_github_hints, scan_registry_installed_apps,
    split_cli_args_safe,
};
pub use scheduler::{BACKGROUND_TASK_NAME, os_animations_disabled, sync_background_scheduler};
pub use scoop::ScoopProvider;
pub use secrets::{
    clear_backup_gist_token, clear_github_token, has_backup_gist_token, has_github_token,
    load_backup_gist_token, load_github_token, mask_token_preview, save_backup_gist_token,
    save_github_token,
};
pub use self_update::{
    ALTAIR_GITHUB_REPO, AltairInstallChannel, SelfUpdateRelease, check_for_altair_update,
    cleanup_self_update_leftovers, current_altair_install_channel, current_scoop_altair_package,
    detect_altair_install_channel, detect_scoop_altair_package, download_and_verify_self_update,
    install_downloaded_update_and_relaunch, is_newer_version,
    launch_scoop_altair_update_and_relaunch, parse_semver, parse_semver_tuple,
    parse_sha256sums_for, pick_self_update_asset, validate_release_asset_url, verify_sha256_bytes,
};
pub use shortcuts_guard::{
    ShortcutSnapshot, capture_shortcut_snapshot, diff_new_shortcuts, prune_new_shortcuts,
};
pub use startup::{
    build_run_command, is_launch_at_login_registered, is_running_elevated,
    is_startup_approved_bytes_enabled, launch_installed_app, relaunch_as_admin,
    sync_launch_at_login,
};
pub use tool_paths::{
    ToolId, get_tool_custom_paths, read_fresh_windows_env, resolve_choco_program,
    resolve_elevated_choco_program, resolve_elevated_winget_program, resolve_scoop_roots,
    resolve_tool_candidates, resolve_winget_program, set_tool_custom_paths, system_locale_tag,
};
pub use update_merge::{
    GitHubCheckTarget, MergedInventorySnapshot, ProviderScanPartition,
    apply_github_outcome_to_state, collect_github_check_targets,
    collect_github_check_targets_with_catalog, merge_provider_partitions,
    preserve_last_successful_timestamps,
};
pub use windows_startup::{
    StartupAppEntry, StartupLocation, delete_startup_app_entry, encode_startup_approved_bytes,
    list_startup_apps, set_startup_app_enabled,
};
pub use winget::{
    HookTestResult, WingetPinEntry, WingetProvider, WingetSearchHit, WingetShowMetadata,
    classify_winget_status, dry_run_install_hook, extract_github_owner_repo, extract_mb_downloaded,
    extract_url_host, format_winget_error_message, is_chocolatey_winget_conflict,
    is_clean_upgrade_error, is_winget_package_missing_error, is_winget_scope_mismatch_error,
    parse_winget_installer_url, parse_winget_list_table, parse_winget_pin_table,
    parse_winget_search_table, parse_winget_show_metadata, parse_winget_upgrade_table,
    parse_winget_versions_table, read_msi_failure_detail, run_install_hook,
    run_install_hook_with_context, try_parse_winget_list_table, try_parse_winget_upgrade_table,
    winget_hresult_hint,
};

use altair_core::{CatalogApp, InstallScope, InstalledApp};
use std::collections::{HashMap, HashSet};

fn strip_trailing_version_norm(name: &str) -> String {
    let mut tokens: Vec<&str> = name.split_whitespace().collect();
    while let Some(last) = tokens.last() {
        let trimmed = last.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | 'v' | 'V'));
        if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit() || c == '.') {
            tokens.pop();
            if tokens
                .last()
                .is_some_and(|w| w.eq_ignore_ascii_case("version") || w.eq_ignore_ascii_case("ver"))
            {
                tokens.pop();
            }
        } else {
            break;
        }
    }
    normalize_app_name(&tokens.join(" "))
}

/// Returns `true` when operating on `package_id` with `source`/`scope` requires UAC elevation.
pub fn source_requires_elevation(
    source: altair_core::PackageSourceKind,
    package_id: &str,
    scope: Option<InstallScope>,
) -> bool {
    match source {
        altair_core::PackageSourceKind::Scoop => {
            ScoopProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::MsStore => {
            MsStoreProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::Chocolatey => {
            ChocoProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::Npm => {
            NpmProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::Pipx => {
            PipxProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::UvTool => {
            UvToolProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::DotNet => {
            DotNetToolProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::Cargo => {
            CargoProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::PowerShellGallery => {
            PowerShellGalleryProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::Bun => {
            BunProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::Pip => {
            PipProvider::new().requires_elevation(package_id, scope)
        }
        altair_core::PackageSourceKind::Vcpkg => {
            VcpkgProvider::new().requires_elevation(package_id, scope)
        }
        _ => WingetProvider::new().requires_elevation(package_id, scope),
    }
}

/// Returns `true` when `package_id` matches a known self-updating desktop app.
pub fn is_known_self_updating_id(package_id: &str) -> bool {
    let lower = package_id.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "discord.discord"
            | "discord.discord.ptb"
            | "discord.discord.canary"
            | "vencord.vesktop"
            | "microsoft.visualstudiocode"
            | "microsoft.visualstudiocode.insiders"
            | "vscodium.vscodium"
            | "anysphere.cursor"
            | "google.chrome"
            | "microsoft.edge"
            | "brave.brave"
            | "mozilla.firefox"
            | "spotify.spotify"
            | "slacktechnologies.slack"
            | "zoom.zoom"
            | "microsoft.teams"
            | "valve.steam"
            | "telegram.telegramdesktop"
            | "obsidian.obsidian"
            | "notion.notion"
            | "figma.figma"
            | "postman.postman"
            | "agilebits.1password"
            | "dropbox.dropbox"
            | "github.githubdesktop"
            | "epicgames.epicgameslauncher"
    ) || altair_core::is_altair_package_id(&lower)
}

/// Returns `true` when `package_id` identifies OS-managed Microsoft Edge (`Microsoft.Edge`),
/// whose WinGet Enterprise MSI package differs in install technology from Windows' inbox EXE build.
pub fn is_os_managed_edge_id(package_id: &str) -> bool {
    package_id.trim().eq_ignore_ascii_case("microsoft.edge")
}

/// Strips pending `Microsoft.Edge` update markers from raw provider scans when `check_edge_updates` is disabled.
pub fn strip_edge_updates(
    installed: &mut [InstalledApp],
    updates: &mut Vec<PackageUpdateInfo>,
    check_edge_updates: bool,
) {
    if check_edge_updates {
        return;
    }
    updates.retain(|u| !is_os_managed_edge_id(&u.package_id));
    for inst in installed {
        if is_os_managed_edge_id(&inst.id)
            || inst.winget_id.as_deref().is_some_and(is_os_managed_edge_id)
        {
            inst.available_version = None;
            inst.update_source = None;
        }
    }
}

/// Strips pending `Microsoft.Edge` update markers from a scanned `ProviderScanPartition` when disabled.
pub fn strip_edge_updates_from_partition(
    part: &mut ProviderScanPartition,
    check_edge_updates: bool,
) {
    if check_edge_updates || part.source != altair_core::PackageSourceKind::Winget {
        return;
    }
    strip_edge_updates(&mut part.installed, &mut part.updates, check_edge_updates);
    part.diagnostic.update_count = part.updates.len();
}

/// Returns `true` when `app` represents Altair App Store itself across WinGet, Scoop, or Registry.
pub fn is_altair_app_record(app: &InstalledApp) -> bool {
    app.is_altair_app()
}

/// Merges Registry ARP entries with `winget list`, `winget upgrade`, and curated catalog adoption matching.
pub fn merge_installed_inventory(
    winget_installed: Vec<InstalledApp>,
    winget_updates: Vec<PackageUpdateInfo>,
    registry_installed: Vec<InstalledApp>,
    curated_apps: &[CatalogApp],
) -> Vec<InstalledApp> {
    let mut updates_by_id: HashMap<String, Vec<&PackageUpdateInfo>> = HashMap::new();
    let mut updates_by_source_id: HashMap<
        (altair_core::PackageSourceKind, String),
        Vec<&PackageUpdateInfo>,
    > = HashMap::new();
    for upd in &winget_updates {
        if upd.source == altair_core::PackageSourceKind::Winget {
            updates_by_id
                .entry(upd.package_id.to_ascii_lowercase())
                .or_default()
                .push(upd);
        }
        updates_by_source_id
            .entry((upd.source, upd.package_id.to_ascii_lowercase()))
            .or_default()
            .push(upd);
    }

    fn pick_matching_update<'a>(
        candidates: &[&'a PackageUpdateInfo],
        installed_version: &str,
    ) -> Option<&'a PackageUpdateInfo> {
        let inst_is_placeholder = altair_core::is_placeholder_version(installed_version);
        if !inst_is_placeholder
            && let Some(exact) = candidates.iter().rev().copied().find(|u| {
                is_valid_upgrade(installed_version, &u.available_version)
                    && !altair_core::is_placeholder_version(&u.current_version)
                    && altair_core::versions_match_clean(installed_version, &u.current_version)
            })
        {
            return Some(exact);
        }
        // Only fall back when either side lacks a concrete version; never attach a 0.21.2 -> 0.21.3
        // update onto a stale 0.13.0 duplicate registration sharing the same package ID.
        candidates.iter().rev().copied().find(|u| {
            is_valid_upgrade(installed_version, &u.available_version)
                && (inst_is_placeholder || altair_core::is_placeholder_version(&u.current_version))
        })
    }

    fn insert_reg_entry<'a>(
        map: &mut HashMap<String, Vec<&'a InstalledApp>>,
        key: String,
        reg: &'a InstalledApp,
    ) {
        map.entry(key).or_default().push(reg);
    }

    fn pick_matching_reg<'a>(
        candidates: &[&'a InstalledApp],
        app: &InstalledApp,
    ) -> Option<&'a InstalledApp> {
        let inst_is_placeholder = altair_core::is_placeholder_version(&app.installed_version);
        if !inst_is_placeholder
            && let Some(exact) = candidates.iter().copied().find(|reg| {
                !altair_core::is_placeholder_version(&reg.installed_version)
                    && altair_core::versions_match_clean(
                        &app.installed_version,
                        &reg.installed_version,
                    )
                    && matches_physical_install(app, reg)
            })
        {
            return Some(exact);
        }
        // Prefer the highest-version matching physical registration only when no exact version
        // match exists (e.g. WinGet omitted version or reports a placeholder).
        candidates
            .iter()
            .copied()
            .filter(|reg| matches_physical_install(app, reg))
            .reduce(|best, reg| {
                let winner = altair_core::prefer_higher_version(
                    &best.installed_version,
                    &reg.installed_version,
                );
                if winner == reg.installed_version.trim()
                    && !altair_core::versions_match_clean(
                        &best.installed_version,
                        &reg.installed_version,
                    )
                {
                    reg
                } else {
                    best
                }
            })
    }

    let mut reg_by_norm_name: HashMap<String, Vec<&InstalledApp>> = HashMap::new();
    let mut reg_by_base_name: HashMap<String, Vec<&InstalledApp>> = HashMap::new();
    for reg in &registry_installed {
        insert_reg_entry(&mut reg_by_norm_name, normalize_app_name(&reg.name), reg);
        let base = strip_trailing_version_norm(&reg.name);
        if base.len() >= 4 {
            insert_reg_entry(&mut reg_by_base_name, base, reg);
        }
    }

    let mut catalog_by_winget: HashMap<String, &CatalogApp> = HashMap::new();
    let mut catalog_by_scoop: HashMap<String, &CatalogApp> = HashMap::new();
    let mut catalog_by_choco: HashMap<String, &CatalogApp> = HashMap::new();
    let mut catalog_by_github: HashMap<String, &CatalogApp> = HashMap::new();
    let mut catalog_by_norm_name: HashMap<String, &CatalogApp> = HashMap::new();
    for app in curated_apps {
        if let Some(wg) = &app.sources.winget {
            catalog_by_winget.insert(wg.to_ascii_lowercase(), app);
        }
        if let Some(sc) = &app.sources.scoop {
            let lower = sc.to_ascii_lowercase();
            catalog_by_scoop.insert(lower.clone(), app);
            if let Some((_, bare)) = lower.split_once('/') {
                catalog_by_scoop.entry(bare.to_string()).or_insert(app);
            }
        }
        if let Some(ch) = &app.sources.choco {
            catalog_by_choco.insert(ch.to_ascii_lowercase(), app);
        }
        if let Some(gh) = &app.sources.github_repo {
            catalog_by_github.insert(gh.to_ascii_lowercase(), app);
        }
        catalog_by_norm_name.insert(normalize_app_name(&app.name), app);
        let clean = duplicates::clean_base_name_for_dup(&app.name);
        if clean.len() >= 4 {
            catalog_by_norm_name.entry(clean).or_insert(app);
        }
    }

    fn is_valid_upgrade(installed_version: &str, available_version: &str) -> bool {
        if altair_core::is_placeholder_version(available_version) {
            return false;
        }
        if altair_core::is_placeholder_version(installed_version) {
            return true;
        }
        !altair_core::versions_match_clean(installed_version, available_version)
            && altair_core::compare_versions_clean(installed_version, available_version)
                != altair_core::VersionComparison::Older
    }

    // If Microsoft Store (`msstore`) resolved a Store app natively, drop duplicate WinGet/MSIX rows
    // sharing the same Product ID so Store apps display cleanly once under Microsoft Store.
    let msstore_ids: HashSet<String> = winget_installed
        .iter()
        .filter(|a| a.source == altair_core::PackageSourceKind::MsStore)
        .map(|a| a.id.to_ascii_lowercase())
        .collect();
    let winget_filtered: Vec<InstalledApp> = winget_installed
        .into_iter()
        .filter(|a| {
            !(a.source != altair_core::PackageSourceKind::MsStore
                && (msstore_ids.contains(&a.id.to_ascii_lowercase())
                    || a.winget_id
                        .as_deref()
                        .is_some_and(|w| msstore_ids.contains(&w.to_ascii_lowercase()))))
        })
        .collect();

    let (managed_installed, winget_arp_installed): (Vec<InstalledApp>, Vec<InstalledApp>) =
        winget_filtered.into_iter().partition(|app| {
            app.source != altair_core::PackageSourceKind::Unknown
                && !msstore::is_msix_package_id(&app.id)
        });

    fn clean_identity_name(name: &str) -> String {
        duplicates::clean_base_name_for_dup(name)
    }

    fn strip_msix_companion_suffix(clean_name: &str) -> Option<&str> {
        for suffix in ["msixhelper", "contextmenu", "sparseapp"] {
            if let Some(base) = clean_name.strip_suffix(suffix)
                && base.len() >= 4
            {
                return Some(base);
            }
        }
        None
    }

    fn is_msix_shell_extension(msix_prefix: &str, clean_name: &str) -> bool {
        msix_prefix.ends_with("contextmenu")
            || msix_prefix.ends_with(".sparseapp")
            || clean_name.ends_with("contextmenu")
    }

    fn msix_family_prefix(id: &str) -> Option<String> {
        let lower = id.trim().to_ascii_lowercase();
        let rest = lower.strip_prefix("msix\\")?;
        let prefix = rest.split('_').next()?.trim();
        (!prefix.is_empty()).then(|| prefix.to_string())
    }

    let mut merged: Vec<InstalledApp> = Vec::new();
    let mut seen_norm_names = HashSet::new();
    let mut seen_managed_clean_names = HashSet::new();
    let mut seen_managed_slugs = HashSet::new();
    let mut seen_managed_winget_ids = HashSet::new();
    let mut merged_by_norm: HashMap<String, Vec<usize>> = HashMap::new();
    let mut merged_by_clean: HashMap<String, Vec<usize>> = HashMap::new();
    let mut merged_by_slug: HashMap<String, Vec<usize>> = HashMap::new();

    fn record_merged_entry(
        merged: &mut Vec<InstalledApp>,
        merged_by_norm: &mut HashMap<String, Vec<usize>>,
        merged_by_clean: &mut HashMap<String, Vec<usize>>,
        merged_by_slug: &mut HashMap<String, Vec<usize>>,
        app: InstalledApp,
    ) {
        let idx = merged.len();
        let norm = normalize_app_name(&app.name);
        let base = strip_trailing_version_norm(&app.name);
        let clean = duplicates::clean_base_name_for_dup(&app.name);
        let slug = app.catalog_slug.as_deref().map(str::to_ascii_lowercase);
        merged.push(app);
        merged_by_norm.entry(norm).or_default().push(idx);
        if base.len() >= 4 {
            merged_by_norm.entry(base).or_default().push(idx);
        }
        if clean.len() >= 4 {
            merged_by_clean.entry(clean).or_default().push(idx);
        }
        if let Some(slug) = slug {
            merged_by_slug.entry(slug).or_default().push(idx);
        }
    }

    fn matches_physical_install(existing: &InstalledApp, reg: &InstalledApp) -> bool {
        let ex_loc =
            duplicates::normalize_install_location_cmp(existing.install_location.as_deref());
        let reg_loc = duplicates::normalize_install_location_cmp(reg.install_location.as_deref());
        // Different non-empty folders on disk are distinct installations.
        if let (Some(a), Some(b)) = (&ex_loc, &reg_loc)
            && a != b
        {
            return false;
        }
        // Different explicit scopes (User vs Machine) are distinct installations.
        if let (Some(a), Some(b)) = (existing.install_scope, reg.install_scope)
            && a != b
        {
            return false;
        }
        true
    }

    for mut app in managed_installed.into_iter().chain(winget_arp_installed) {
        if altair_core::is_placeholder_version(&app.installed_version) {
            app.installed_version.clear();
        }
        let norm = normalize_app_name(&app.name);
        let base_norm = strip_trailing_version_norm(&app.name);
        let clean_name = clean_identity_name(&app.name);
        let is_msix = msstore::is_msix_package_id(&app.id);
        if app.source == altair_core::PackageSourceKind::Unknown || is_msix {
            if msstore::is_msstore_framework_id(&app.id)
                || msstore::is_msstore_framework_id(&app.name)
            {
                continue;
            }
            if seen_norm_names.contains(&norm)
                || (clean_name.len() >= 4 && seen_managed_clean_names.contains(&clean_name))
            {
                continue;
            }
            // Suppress sparse/companion MSIX registrations (e.g. VS Code's Explorer context-menu,
            // PowerToys FileLocksmith/ImageResizer/PowerRename Context Menu, LocalSend MSIX Helper)
            // when a real managed install is already present or for standalone Explorer context-menu stubs.
            if let Some(msix_prefix) = msix_family_prefix(&app.id)
                && app.install_location.is_none()
                && app.uninstall_command.is_none()
            {
                if is_msix_shell_extension(&msix_prefix, &clean_name) {
                    continue;
                }
                let companion_base = strip_msix_companion_suffix(&clean_name);
                let cat_slug = catalog_by_norm_name
                    .get(&norm)
                    .or_else(|| catalog_by_norm_name.get(&clean_name))
                    .map(|c| c.slug.to_ascii_lowercase());
                let matches_managed = seen_managed_winget_ids
                    .iter()
                    .any(|w| msix_prefix == *w || msix_prefix.starts_with(&format!("{w}.")))
                    || seen_managed_clean_names.contains(&clean_name)
                    || companion_base.is_some_and(|base| seen_managed_clean_names.contains(base))
                    || cat_slug
                        .as_deref()
                        .is_some_and(|s| seen_managed_slugs.contains(s));
                if matches_managed {
                    continue;
                }
            }
        }
        seen_norm_names.insert(norm.clone());
        if base_norm.len() >= 4 {
            seen_norm_names.insert(base_norm.clone());
        }

        if let Some(reg) = reg_by_norm_name
            .get(&norm)
            .and_then(|cands| pick_matching_reg(cands, &app))
            .or_else(|| {
                reg_by_base_name
                    .get(&base_norm)
                    .and_then(|cands| pick_matching_reg(cands, &app))
            })
        {
            let should_take_reg_version =
                !altair_core::is_placeholder_version(&reg.installed_version)
                    && (altair_core::is_placeholder_version(&app.installed_version)
                        || (app.source == altair_core::PackageSourceKind::Unknown
                            && altair_core::compare_versions_clean(
                                &app.installed_version,
                                &reg.installed_version,
                            ) == altair_core::VersionComparison::Newer));
            if should_take_reg_version {
                app.installed_version = reg.installed_version.clone();
            }
            if app.install_location.is_none() {
                app.install_location = reg.install_location.clone();
            }
            if app.uninstall_command.is_none() {
                app.uninstall_command = reg.uninstall_command.clone();
            }
            if app.install_scope.is_none() {
                app.install_scope = reg.install_scope;
            }
            if app.estimated_size_kb.is_none() {
                app.estimated_size_kb = reg.estimated_size_kb;
            }
            if app.install_date.is_none() {
                app.install_date = reg.install_date.clone();
            }
            if !reg.publisher.is_empty()
                && (app.publisher.is_empty() || !reg.publisher.contains('.'))
            {
                app.publisher = reg.publisher.clone();
            }
        }

        if app.install_scope.is_none()
            && let Some(loc) = &app.install_location
        {
            let lower = loc.to_ascii_lowercase();
            if lower.contains("\\program files") {
                app.install_scope = Some(InstallScope::Machine);
            } else if lower.contains("\\appdata\\local\\") {
                app.install_scope = Some(InstallScope::User);
            }
        }

        if let Some(avail) = app.available_version.clone() {
            if is_valid_upgrade(&app.installed_version, &avail) {
                if app.update_source.is_none() {
                    app.update_source = Some(app.source);
                }
            } else {
                app.available_version = None;
                app.update_source = None;
            }
        }

        if let Some(upd) = updates_by_source_id
            .get(&(app.source, app.id.to_ascii_lowercase()))
            .and_then(|cands| pick_matching_update(cands, &app.installed_version))
            && is_valid_upgrade(&app.installed_version, &upd.available_version)
        {
            app.available_version = Some(upd.available_version.clone());
            app.update_source = Some(upd.source);
        }
        let is_non_winget_pm = matches!(
            app.source,
            altair_core::PackageSourceKind::Scoop
                | altair_core::PackageSourceKind::Chocolatey
                | altair_core::PackageSourceKind::GitHub
                | altair_core::PackageSourceKind::MsStore
        ) || app.source.is_dev_tool();
        let native_key = app.id.to_ascii_lowercase();
        let matched_cat = match app.source {
            altair_core::PackageSourceKind::Scoop => catalog_by_scoop
                .get(&native_key)
                .copied()
                .or_else(|| catalog_by_norm_name.get(&norm).copied()),
            altair_core::PackageSourceKind::Chocolatey => catalog_by_choco
                .get(&native_key)
                .copied()
                .or_else(|| catalog_by_norm_name.get(&norm).copied()),
            altair_core::PackageSourceKind::GitHub => catalog_by_github
                .get(&native_key)
                .copied()
                .or_else(|| catalog_by_norm_name.get(&norm).copied()),
            _ => app
                .winget_id
                .as_deref()
                .and_then(|wg| catalog_by_winget.get(&wg.to_ascii_lowercase()).copied())
                .or_else(|| catalog_by_norm_name.get(&norm).copied())
                .or_else(|| {
                    (base_norm.len() >= 4)
                        .then(|| catalog_by_norm_name.get(&base_norm).copied())
                        .flatten()
                })
                .or_else(|| {
                    (clean_name.len() >= 4)
                        .then(|| catalog_by_norm_name.get(&clean_name).copied())
                        .flatten()
                }),
        };

        if let Some(cat) = matched_cat {
            app.catalog_slug = Some(cat.slug.clone());
            // Never overwrite Scoop/Chocolatey identifiers with a WinGet ID from the catalog.
            if !is_non_winget_pm && app.winget_id.is_none() {
                app.winget_id = cat.sources.winget.clone();
            }
            if app.source == altair_core::PackageSourceKind::Unknown {
                if cat.sources.winget.is_some() {
                    app.source = altair_core::PackageSourceKind::Winget;
                } else if cat.sources.github_repo.is_some() {
                    app.source = altair_core::PackageSourceKind::GitHub;
                }
            }
            app.is_self_updating = app.is_self_updating
                || cat.self_updating
                || app
                    .winget_id
                    .as_deref()
                    .is_some_and(is_known_self_updating_id);
            if app.publisher.is_empty() {
                app.publisher = cat.publisher.clone();
            }
        }
        if let Some(wg_id) = app
            .winget_id
            .as_ref()
            .filter(|_| !is_non_winget_pm)
            .map(|s| s.to_ascii_lowercase())
        {
            if app.available_version.is_none()
                && let Some(upd) = updates_by_id
                    .get(&wg_id)
                    .and_then(|cands| pick_matching_update(cands, &app.installed_version))
                && is_valid_upgrade(&app.installed_version, &upd.available_version)
            {
                app.available_version = Some(upd.available_version.clone());
                app.update_source = Some(upd.source);
            }
            if is_known_self_updating_id(&wg_id) {
                app.is_self_updating = true;
            }
        }
        if is_altair_app_record(&app) {
            app.is_self_updating = true;
        }
        if app.source != altair_core::PackageSourceKind::Unknown {
            if clean_name.len() >= 4 {
                seen_managed_clean_names.insert(clean_name);
            }
            if app.source == altair_core::PackageSourceKind::MsStore
                && let Some((prefix, _)) = app.name.split_once(" - ")
            {
                let sub_norm = normalize_app_name(prefix);
                let sub_clean = clean_identity_name(prefix);
                if sub_norm.len() >= 4 {
                    seen_norm_names.insert(sub_norm);
                }
                if sub_clean.len() >= 4 {
                    seen_managed_clean_names.insert(sub_clean.clone());
                    merged_by_clean
                        .entry(sub_clean)
                        .or_default()
                        .push(merged.len());
                }
            }
            if let Some(slug) = app.catalog_slug.as_deref() {
                seen_managed_slugs.insert(slug.to_ascii_lowercase());
            }
            if let Some(wg) = app.winget_id.as_deref() {
                seen_managed_winget_ids.insert(wg.to_ascii_lowercase());
            }
            seen_managed_winget_ids.insert(app.id.to_ascii_lowercase());
        }
        record_merged_entry(
            &mut merged,
            &mut merged_by_norm,
            &mut merged_by_clean,
            &mut merged_by_slug,
            app,
        );
    }

    for mut reg in registry_installed {
        let norm = normalize_app_name(&reg.name);
        let base = strip_trailing_version_norm(&reg.name);
        let clean = clean_identity_name(&reg.name);
        let cat_match = catalog_by_norm_name
            .get(&norm)
            .or_else(|| {
                (base.len() >= 4)
                    .then(|| catalog_by_norm_name.get(&base))
                    .flatten()
            })
            .or_else(|| {
                (clean.len() >= 4)
                    .then(|| catalog_by_norm_name.get(&clean))
                    .flatten()
            })
            .copied();
        let cat_slug_lower = cat_match.map(|c| c.slug.to_ascii_lowercase());
        let same_physical_copy = merged_by_norm
            .get(&norm)
            .or_else(|| {
                (base.len() >= 4)
                    .then(|| merged_by_norm.get(&base))
                    .flatten()
            })
            .or_else(|| {
                (clean.len() >= 4)
                    .then(|| merged_by_clean.get(&clean))
                    .flatten()
            })
            .or_else(|| {
                cat_slug_lower
                    .as_deref()
                    .and_then(|slug| merged_by_slug.get(slug))
            })
            .is_some_and(|idxs| {
                idxs.iter()
                    .any(|&idx| matches_physical_install(&merged[idx], &reg))
            });
        if same_physical_copy {
            continue;
        }
        // Adopt unmanaged registry entry if it matches a curated catalog app name
        if let Some(cat) = cat_match {
            reg.catalog_slug = Some(cat.slug.clone());
            reg.winget_id = cat.sources.winget.clone();
            reg.is_self_updating = cat.self_updating
                || cat
                    .sources
                    .winget
                    .as_deref()
                    .is_some_and(is_known_self_updating_id);
            if reg.publisher.trim().is_empty() {
                reg.publisher = cat.publisher.clone();
            }
            if reg.source == altair_core::PackageSourceKind::Unknown {
                if cat.sources.winget.is_some() {
                    reg.source = altair_core::PackageSourceKind::Winget;
                } else if cat.sources.github_repo.is_some() {
                    reg.source = altair_core::PackageSourceKind::GitHub;
                }
            }
            if reg.source == altair_core::PackageSourceKind::Winget
                && reg.available_version.is_none()
                && let Some(wg_id) = reg.winget_id.as_ref().map(|s| s.to_ascii_lowercase())
                && let Some(upd) = updates_by_id
                    .get(&wg_id)
                    .and_then(|cands| pick_matching_update(cands, &reg.installed_version))
                && is_valid_upgrade(&reg.installed_version, &upd.available_version)
            {
                reg.available_version = Some(upd.available_version.clone());
                reg.update_source = Some(upd.source);
            }
        }
        if is_altair_app_record(&reg) {
            reg.source = altair_core::PackageSourceKind::GitHub;
            reg.is_self_updating = true;
            if reg.winget_id.is_none() {
                reg.winget_id = Some("Mayank.Altair".to_string());
            }
            if reg.publisher.trim().is_empty() {
                reg.publisher = "Mayank Meena (@dcryptoniun)".to_string();
            }
        }
        record_merged_entry(
            &mut merged,
            &mut merged_by_norm,
            &mut merged_by_clean,
            &mut merged_by_slug,
            reg,
        );
    }

    merged.sort_by_key(|a| a.name.to_ascii_lowercase());
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use altair_core::PackageSourceKind;

    #[test]
    fn parse_winget_list_and_upgrade_tables() {
        let sample = "\r\nName                                    Id                                Version      Available    Source\r\n-------------------------------------------------------------------------------------------------------------\r\nVLC media player                        VideoLAN.VLC                      3.0.20       3.0.21       winget\r\nGit                                     Git.Git                           2.47.0       2.47.1       winget\r\n";
        let list = parse_winget_list_table(sample);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "VideoLAN.VLC");
        assert_eq!(list[0].installed_version, "3.0.20");
        assert_eq!(list[0].available_version.as_deref(), Some("3.0.21"));
        assert_eq!(list[0].source, PackageSourceKind::Winget);

        let upgrades = parse_winget_upgrade_table(sample);
        assert_eq!(upgrades.len(), 2);
        assert_eq!(upgrades[1].package_id, "Git.Git");
        assert_eq!(upgrades[1].available_version, "2.47.1");
    }

    #[test]
    fn parse_winget_search_with_and_without_match_column() {
        let with_match = "\r\nName          Id                         Version    Match          Source\r\n-------------------------------------------------------------------------\r\nInno Setup 6  JRSoftware.InnoSetup       6.7.3                     winget\r\ninnoextract   dscharrer.innoextract      1.9        Tag: innosetup winget\r\n";
        let hits = parse_winget_search_table(with_match);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].id, "JRSoftware.InnoSetup");
        assert_eq!(hits[0].version, "6.7.3");
        assert_eq!(hits[0].match_hint, "");
        assert_eq!(hits[0].source, "winget");
        assert_eq!(hits[1].match_hint, "Tag: innosetup");

        let exact_id = "\r\nName         Id                     Version Source\r\n---------------------------------------------------\r\nInno Setup 6 JRSoftware.InnoSetup   6.7.3   winget\r\nInno Setup 7 JRSoftware.InnoSetup.7 7.1.1   winget\r\n";
        let hits2 = parse_winget_search_table(exact_id);
        assert_eq!(hits2.len(), 2);
        assert_eq!(hits2[0].name, "Inno Setup 6");
        assert_eq!(hits2[0].id, "JRSoftware.InnoSetup");
        assert_eq!(hits2[1].id, "JRSoftware.InnoSetup.7");
    }

    #[test]
    fn parse_winget_versions_and_mb_downloaded() {
        let versions_raw =
            "Found Git [Git.Git]\r\nVersion\r\n-------\r\n2.47.1\r\n2.47.0.2\r\n2.46.2\r\n";
        let versions = parse_winget_versions_table(versions_raw);
        assert_eq!(versions, vec!["2.47.1", "2.47.0.2", "2.46.2"]);

        let dl = extract_mb_downloaded("   18.5 MB / 64.0 MB").unwrap();
        assert!((dl - 18.5).abs() < 0.01);
        let kb = extract_mb_downloaded("  512 KB / 2048 KB").unwrap();
        assert!((kb - 0.5).abs() < 0.01);
    }

    #[test]
    fn winget_status_classifier_prioritizes_uninstalling() {
        assert_eq!(
            classify_winget_status("Starting package uninstall..."),
            Some("Uninstalling...")
        );
        assert_eq!(
            classify_winget_status("Uninstalling VLC media player..."),
            Some("Uninstalling...")
        );
        assert_eq!(
            classify_winget_status("Starting package install..."),
            Some("Installing...")
        );
        assert_eq!(
            classify_winget_status("Downloading https://example.com/setup.exe"),
            Some("Downloading...")
        );
    }

    #[test]
    fn merge_preserves_registry_location_and_publisher_for_winget_apps() {
        let wg = vec![InstalledApp {
            id: "VideoLAN.VLC".to_string(),
            name: "VLC media player".to_string(),
            publisher: "VideoLAN".to_string(),
            installed_version: "3.0.21".to_string(),
            available_version: None,
            source: PackageSourceKind::Winget,
            update_source: None,
            winget_id: Some("VideoLAN.VLC".to_string()),
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: None,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        }];
        let reg = vec![InstalledApp {
            id: "VLC media player".to_string(),
            name: "VLC media player".to_string(),
            publisher: "VideoLAN Team".to_string(),
            installed_version: "3.0.21".to_string(),
            available_version: None,
            source: PackageSourceKind::Unknown,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: Some(r"C:\Program Files\VideoLAN\VLC".to_string()),
            uninstall_command: Some(r"C:\Program Files\VideoLAN\VLC\uninstall.exe".to_string()),
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::Machine),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: Some(120_000),
            install_date: Some("20261202".to_string()),
        }];

        let merged = merge_installed_inventory(wg, Vec::new(), reg, &[]);
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].install_location.as_deref(),
            Some(r"C:\Program Files\VideoLAN\VLC")
        );
        assert_eq!(merged[0].estimated_size_kb, Some(120_000));
        assert_eq!(merged[0].publisher, "VideoLAN Team");
        assert_eq!(merged[0].install_scope, Some(InstallScope::Machine));
    }

    #[tokio::test]
    async fn dropping_progress_sender_allows_forwarder_to_complete() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<ProgressEvent>();
        let (prog_tx, mut prog_rx) = tokio::sync::mpsc::channel::<ProgressEvent>(8);
        let fwd_tx = tx.clone();
        let fwd = tokio::spawn(async move {
            while let Some(ev) = prog_rx.recv().await {
                let _ = fwd_tx.send(ev);
            }
        });
        drop(tx);

        let worker_tx = prog_tx.clone();
        worker_tx
            .send(ProgressEvent::Progress {
                percent: 100.0,
                speed_mbps: None,
            })
            .await
            .unwrap();
        drop(worker_tx);
        drop(prog_tx);

        tokio::time::timeout(std::time::Duration::from_secs(1), fwd)
            .await
            .expect("forwarder deadlocked waiting on sender drop")
            .unwrap();

        assert!(matches!(
            rx.try_recv(),
            Ok(ProgressEvent::Progress { percent, .. }) if (percent - 100.0).abs() < 0.01
        ));
    }

    #[test]
    fn reads_msi_allusers_failure_detail_and_builds_upgrade_flags() {
        let log_file =
            std::env::temp_dir().join(format!("altair-msi-test-{}.log", std::process::id()));
        std::fs::write(
            &log_file,
            "Action start 12:05:04: LaunchConditions.\r\nMSI (s) (34:28): Product: WordCraft -- This app is already installed for everyone. Choose Everyone to update it, or pass ALLUSERS=1 to msiexec.\r\n",
        )
        .unwrap();
        let detail = read_msi_failure_detail(&log_file.to_string_lossy()).unwrap();
        assert!(detail.contains("already installed for everyone"));
        let _ = std::fs::remove_file(&log_file);

        let args = WingetProvider::build_upgrade_args_with_options(
            "ArtCraft.WordCraft",
            Some(InstallScope::Machine),
            true,
            false,
        );
        assert!(args.windows(2).any(|w| w == ["--scope", "machine"]));
        assert!(args.windows(2).any(|w| w == ["--custom", "ALLUSERS=1"]));

        let tech_args = WingetProvider::build_upgrade_args_with_options(
            "Audacity.Audacity",
            Some(InstallScope::Machine),
            false,
            true,
        );
        assert!(tech_args.iter().any(|a| a == "--uninstall-previous"));
        assert!(!tech_args.iter().any(|a| a == "ALLUSERS=1"));
    }

    #[test]
    fn merge_attaches_scoop_and_chocolatey_updates_by_source_and_id() {
        let scoop_app = InstalledApp {
            id: "ripgrep".into(),
            name: "ripgrep".into(),
            publisher: "Scoop".into(),
            installed_version: "14.1.0".into(),
            available_version: None,
            source: PackageSourceKind::Scoop,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::User),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };
        let choco_app = InstalledApp {
            id: "7zip.install".into(),
            name: "7zip.install".into(),
            publisher: "Chocolatey".into(),
            installed_version: "24.08".into(),
            available_version: None,
            source: PackageSourceKind::Chocolatey,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::Machine),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };
        let updates = vec![
            PackageUpdateInfo {
                package_id: "ripgrep".into(),
                name: "ripgrep".into(),
                current_version: "14.1.0".into(),
                available_version: "14.1.1".into(),
                source: PackageSourceKind::Scoop,
            },
            PackageUpdateInfo {
                package_id: "7zip.install".into(),
                name: "7zip.install".into(),
                current_version: "24.08".into(),
                available_version: "24.09".into(),
                source: PackageSourceKind::Chocolatey,
            },
        ];

        let merged = merge_installed_inventory(vec![scoop_app, choco_app], updates, vec![], &[]);
        assert_eq!(merged.len(), 2);
        let s = merged.iter().find(|a| a.id == "ripgrep").unwrap();
        assert_eq!(s.available_version.as_deref(), Some("14.1.1"));
        let c = merged.iter().find(|a| a.id == "7zip.install").unwrap();
        assert_eq!(c.available_version.as_deref(), Some("24.09"));
        assert!(!source_requires_elevation(
            PackageSourceKind::Scoop,
            "ripgrep",
            Some(InstallScope::Machine)
        ));
        assert!(source_requires_elevation(
            PackageSourceKind::Chocolatey,
            "7zip.install",
            None
        ));
    }

    #[test]
    fn merge_preserves_native_ids_for_scoop_and_chocolatey_catalog_matches() {
        let curated = vec![CatalogApp {
            slug: "git".into(),
            name: "Git".into(),
            publisher: "The Git Development Community".into(),
            summary: String::new(),
            description: String::new(),
            categories: vec![],
            tags: vec![],
            badges: vec![],
            license: String::new(),
            homepage: String::new(),
            repository: None,
            version: "2.48.0".into(),
            size_mb: None,
            installer_type: String::new(),
            self_updating: false,
            no_admin_required: false,
            sources: altair_core::PackageSources {
                winget: Some("Git.Git".into()),
                scoop: Some("main/git".into()),
                choco: Some("git".into()),
                github_repo: None,
                portable_available: true,
                ..Default::default()
            },
            media: altair_core::AppMedia::default(),
            is_curated: true,
            popularity_score: 100,
            updated_at: None,
        }];
        let scoop_git = InstalledApp {
            id: "git".into(),
            name: "git".into(),
            publisher: "Scoop".into(),
            installed_version: "2.47.0".into(),
            available_version: Some("2.48.0".into()),
            source: PackageSourceKind::Scoop,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::User),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };
        let wg_git = InstalledApp {
            id: "Git.Git".into(),
            name: "Git".into(),
            publisher: "Git".into(),
            installed_version: "2.47.0".into(),
            available_version: Some("2.48.0".into()),
            source: PackageSourceKind::Winget,
            update_source: None,
            winget_id: Some("Git.Git".into()),
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::Machine),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };

        let merged = merge_installed_inventory(vec![scoop_git, wg_git], vec![], vec![], &curated);
        assert_eq!(merged.len(), 2);
        let scoop_res = merged
            .iter()
            .find(|a| a.source == PackageSourceKind::Scoop)
            .unwrap();
        assert_eq!(scoop_res.catalog_slug.as_deref(), Some("git"));
        assert_eq!(scoop_res.winget_id, None);
        assert_eq!(scoop_res.effective_package_id(), "git");

        let wg_res = merged
            .iter()
            .find(|a| a.source == PackageSourceKind::Winget)
            .unwrap();
        assert_eq!(wg_res.catalog_slug.as_deref(), Some("git"));
        assert_eq!(wg_res.effective_package_id(), "Git.Git");
    }

    #[test]
    fn is_altair_app_detects_winget_scoop_and_name_without_false_positives() {
        let make = |id: &str, name: &str, source: PackageSourceKind| InstalledApp {
            id: id.into(),
            name: name.into(),
            publisher: String::new(),
            installed_version: "0.5.7".into(),
            available_version: None,
            source,
            update_source: None,
            winget_id: (source == PackageSourceKind::Winget).then(|| id.into()),
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: None,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };

        assert!(is_altair_app_record(&make(
            "Mayank.Altair",
            "Altair App Store",
            PackageSourceKind::Winget
        )));
        assert!(is_altair_app_record(&make(
            "dcryptoniun.AltairAppStore",
            "Altair",
            PackageSourceKind::Winget
        )));
        assert!(is_altair_app_record(&make(
            "altair",
            "altair",
            PackageSourceKind::Scoop
        )));
        assert!(is_altair_app_record(&make(
            "ARP\\Altair",
            "Altair App Store",
            PackageSourceKind::Unknown
        )));
        // Regression guard: Chrome/Discord must not match is_altair_app_record.
        assert!(!is_altair_app_record(&make(
            "Discord.Discord",
            "Discord",
            PackageSourceKind::Winget
        )));
        assert!(!is_altair_app_record(&make(
            "Google.Chrome",
            "Google Chrome",
            PackageSourceKind::Winget
        )));

        let altair_arp = make(
            "arp::altair app store",
            "Altair App Store",
            PackageSourceKind::Unknown,
        );
        let merged = merge_installed_inventory(vec![], vec![], vec![altair_arp], &[]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].source, PackageSourceKind::GitHub);
        assert!(merged[0].is_self_updating);
        assert_eq!(merged[0].winget_id.as_deref(), Some("Mayank.Altair"));
    }

    #[test]
    fn merge_enriches_unknown_version_and_deduplicates_arp_shadow_entries() {
        let make = |id: &str, name: &str, ver: &str, source: PackageSourceKind| InstalledApp {
            id: id.into(),
            name: name.into(),
            publisher: String::new(),
            installed_version: ver.into(),
            available_version: None,
            source,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::User),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };
        let winget_rows = vec![
            make(
                r"ARP\User\X64\Anything",
                "Anything",
                "Unknown",
                PackageSourceKind::Unknown,
            ),
            make(
                "prash-p/Anything",
                "Anything",
                "",
                PackageSourceKind::GitHub,
            ),
        ];
        let registry_rows = vec![make(
            "Anything",
            "Anything",
            "v0.9.0",
            PackageSourceKind::Unknown,
        )];
        let updates = vec![
            PackageUpdateInfo {
                package_id: "prash-p/Anything".into(),
                name: "Anything".into(),
                current_version: "0.9.0".into(),
                available_version: "v0.9.0".into(),
                source: PackageSourceKind::GitHub,
            },
            PackageUpdateInfo {
                package_id: "prash-p/Anything".into(),
                name: "Anything".into(),
                current_version: "0.9.0".into(),
                available_version: "0.9.1".into(),
                source: PackageSourceKind::GitHub,
            },
        ];

        let merged = merge_installed_inventory(winget_rows, updates, registry_rows, &[]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].source, PackageSourceKind::GitHub);
        assert_eq!(merged[0].installed_version, "v0.9.0");
        assert_eq!(merged[0].available_version.as_deref(), Some("0.9.1"));
        assert_eq!(merged[0].update_source, Some(PackageSourceKind::GitHub));
    }

    #[test]
    fn merge_suppresses_vscode_companion_msix_stub_when_winget_present() {
        let winget_out = "\r\nName                                Id                                                               Version   Source\r\n----------------------------------------------------------------------------------------------------------------------\r\nMicrosoft Visual Studio Code (User) Microsoft.VisualStudioCode                                       1.151.0   winget\r\nVisual Studio Code                  MSIX\\Microsoft.VisualStudioCode_1.0.151.0_neutral__8wekyb3d8bbwe 1.0.151.0 \r\n";
        let wg_rows = parse_winget_list_table(winget_out);
        assert_eq!(wg_rows.len(), 2);

        let reg_rows = vec![InstalledApp {
            id: "{771FD6B0-FA20-440A-A002-3B3BAC16DC50}_is1".into(),
            name: "Microsoft Visual Studio Code (User)".into(),
            publisher: "Microsoft Corporation".into(),
            installed_version: "1.151.0".into(),
            available_version: None,
            source: PackageSourceKind::Unknown,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: Some(
                r"C:\Users\0xM\AppData\Local\Programs\Microsoft VS Code\".into(),
            ),
            uninstall_command: Some(
                r#""C:\Users\0xM\AppData\Local\Programs\Microsoft VS Code\unins000.exe""#.into(),
            ),
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::User),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        }];

        let merged = merge_installed_inventory(wg_rows, Vec::new(), reg_rows, &[]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].source, PackageSourceKind::Winget);
        assert_eq!(merged[0].id, "Microsoft.VisualStudioCode");
    }

    #[test]
    fn merge_deduplicates_msstore_msix_shadows_and_filters_msix_frameworks() {
        let winget_out = "\r\nName                            Id                                                Version   Source\r\n-----------------------------------------------------------------------------------------------------\r\nSpotify - Music and Podcasts    9NCBCSZSJRSB                                      1.2.50.0  msstore\r\nSpotify                         MSIX\\SpotifyAB.SpotifyMusic_1.2.50.0_x64__zpdnekdrzrea0 1.2.50.0 \r\nMicrosoft.VCLibs.140.00.UWPDesktop MSIX\\Microsoft.VCLibs.140.00.UWPDesktop_14.0.0_x64__8wekyb3d8bbwe 14.0.0 \r\n";
        let wg_rows = parse_winget_list_table(winget_out);
        assert_eq!(wg_rows.len(), 2);
        assert_eq!(wg_rows[0].source, PackageSourceKind::MsStore);
        assert_eq!(wg_rows[1].source, PackageSourceKind::MsStore);
        assert_eq!(wg_rows[1].publisher, "SpotifyAB");

        let merged = merge_installed_inventory(wg_rows, Vec::new(), Vec::new(), &[]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].source, PackageSourceKind::MsStore);
        assert_eq!(merged[0].id, "9NCBCSZSJRSB");
    }

    #[test]
    fn merge_promotes_standalone_msix_store_apps_and_suppresses_companion_helpers() {
        let winget_out = concat!(
            "\r\nName                                 Id                                                                     Version   Source\r\n",
            "-------------------------------------------------------------------------------------------------------------------------------\r\n",
            "AV1 Video Extension                  MSIX\\Microsoft.AV1VideoExtension_2.0.35.0_x64__8wekyb3d8bbwe           2.0.35.0 \r\n",
            "AVC Encoder Video Extension          MSIX\\Microsoft.AVCEncoderVideoExtension_1.1.47.0_x64__8wekyb3d8bbwe    1.1.47.0 \r\n",
            "LocalSend                            LocalSend.LocalSend                                                    1.19.1    winget\r\n",
            "LocalSend MSIX Helper                MSIX\\LocalSend.App_1.19.1.0_x64__jmy6vbphemg6y                         1.19.1.0 \r\n",
            "PowerToys (Preview)                  Microsoft.PowerToys                                                    0.102.0   winget\r\n",
            "PowerToys FileLocksmith Context Menu MSIX\\Microsoft.PowerToys.FileLocksmithContextMenu_0.102.0_neutral__8we 0.102.0  \r\n",
            "English (UK) Local Experience Pack   MSIX\\Microsoft.LanguageExperiencePacken-GB_26100.1.0_neutral__8we      26100.1  \r\n"
        );
        let wg_rows = parse_winget_list_table(winget_out);
        let merged = merge_installed_inventory(wg_rows, Vec::new(), Vec::new(), &[]);
        let ids: Vec<&str> = merged.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "MSIX\\Microsoft.AV1VideoExtension_2.0.35.0_x64__8wekyb3d8bbwe",
                "MSIX\\Microsoft.AVCEncoderVideoExtension_1.1.47.0_x64__8wekyb3d8bbwe",
                "LocalSend.LocalSend",
                "Microsoft.PowerToys",
            ]
        );
        assert_eq!(merged[0].source, PackageSourceKind::MsStore);
        assert_eq!(merged[0].publisher, "Microsoft");
        assert_eq!(merged[1].source, PackageSourceKind::MsStore);
        assert_eq!(merged[1].publisher, "Microsoft");
    }

    #[test]
    fn merge_adopts_uncorrelated_arp_apps_matching_curated_winget_or_github_catalog() {
        let make_cat = |slug: &str,
                        name: &str,
                        publisher: &str,
                        self_updating: bool,
                        winget: Option<&str>,
                        github_repo: Option<&str>| CatalogApp {
            slug: slug.into(),
            name: name.into(),
            publisher: publisher.into(),
            summary: String::new(),
            description: String::new(),
            categories: vec![],
            tags: vec![],
            badges: vec![],
            license: String::new(),
            homepage: String::new(),
            repository: github_repo.map(|r| format!("https://github.com/{r}")),
            version: "1.0.0".into(),
            size_mb: None,
            installer_type: "exe".into(),
            self_updating,
            no_admin_required: true,
            sources: altair_core::PackageSources {
                winget: winget.map(str::to_string),
                github_repo: github_repo.map(str::to_string),
                ..Default::default()
            },
            media: altair_core::AppMedia::default(),
            is_curated: true,
            popularity_score: 80,
            updated_at: None,
        };
        let discord_cat = make_cat(
            "discord",
            "Discord",
            "Discord Inc.",
            true,
            Some("Discord.Discord"),
            None,
        );
        let stremio_cat = make_cat(
            "stremio",
            "Stremio",
            "Smart Code",
            false,
            Some("Stremio.Stremio"),
            None,
        );
        let gh_only_cat = make_cat(
            "alt-tool",
            "Alt Tool",
            "Author",
            false,
            None,
            Some("org/alt-tool"),
        );
        let winget_out = "\r\nName                   Id                                                 Version   Source\r\n------------------------------------------------------------------------------------------------\r\nDiscord                ARP\\User\\X64\\Discord                               1.0.9274 \r\nStremio version 5.0.26 ARP\\User\\X64\\{DD3870DA}_is1                       5.0.26   \r\n";
        let wg_rows = parse_winget_list_table(winget_out);
        let reg_rows = vec![
            InstalledApp {
                id: "Discord".into(),
                name: "Discord".into(),
                publisher: "Discord Inc.".into(),
                installed_version: "1.0.9274".into(),
                available_version: None,
                source: PackageSourceKind::Unknown,
                update_source: None,
                winget_id: None,
                catalog_slug: None,
                install_location: Some(r"C:\Users\0xM\AppData\Local\Discord".into()),
                uninstall_command: Some(
                    r"C:\Users\0xM\AppData\Local\Discord\Update.exe --uninstall".into(),
                ),
                quiet_uninstall_command: None,
                registry_key_path: None,
                bundle_provider_key: None,
                windows_installer: false,
                no_remove: false,
                is_update: false,
                is_64bit: None,
                install_scope: Some(InstallScope::User),
                is_pinned: false,
                is_ignored: false,
                is_self_updating: false,
                estimated_size_kb: None,
                install_date: None,
            },
            InstalledApp {
                id: "Alt Tool".into(),
                name: "Alt Tool".into(),
                publisher: "Author".into(),
                installed_version: "1.0.0".into(),
                available_version: None,
                source: PackageSourceKind::Unknown,
                update_source: None,
                winget_id: None,
                catalog_slug: None,
                install_location: Some(r"C:\Program Files\Alt Tool".into()),
                uninstall_command: Some(r"C:\Program Files\Alt Tool\uninstall.exe".into()),
                quiet_uninstall_command: None,
                registry_key_path: None,
                bundle_provider_key: None,
                windows_installer: false,
                no_remove: false,
                is_update: false,
                is_64bit: None,
                install_scope: Some(InstallScope::Machine),
                is_pinned: false,
                is_ignored: false,
                is_self_updating: false,
                estimated_size_kb: None,
                install_date: None,
            },
        ];
        let updates = vec![PackageUpdateInfo {
            package_id: "Discord.Discord".into(),
            name: "Discord".into(),
            current_version: "1.0.9274".into(),
            available_version: "1.0.9275".into(),
            source: PackageSourceKind::Winget,
        }];
        let merged = merge_installed_inventory(
            wg_rows,
            updates,
            reg_rows,
            &[discord_cat, stremio_cat, gh_only_cat],
        );
        assert_eq!(merged.len(), 3);

        let discord = merged.iter().find(|a| a.name == "Discord").unwrap();
        assert_eq!(discord.source, PackageSourceKind::Winget);
        assert_eq!(discord.winget_id.as_deref(), Some("Discord.Discord"));
        assert_eq!(discord.effective_package_id(), "Discord.Discord");
        assert!(discord.is_self_updating);
        assert_eq!(discord.available_version.as_deref(), Some("1.0.9275"));

        let stremio = merged
            .iter()
            .find(|a| a.name.starts_with("Stremio"))
            .unwrap();
        assert_eq!(stremio.source, PackageSourceKind::Winget);
        assert_eq!(stremio.winget_id.as_deref(), Some("Stremio.Stremio"));

        let alt = merged.iter().find(|a| a.name == "Alt Tool").unwrap();
        assert_eq!(alt.source, PackageSourceKind::GitHub);
        assert_eq!(alt.catalog_slug.as_deref(), Some("alt-tool"));
    }

    #[test]
    fn merge_scopes_updates_and_msi_guids_to_matching_version_rows() {
        let mk_wg = |ver: &str| InstalledApp {
            id: "ArtCraft.CraftLauncher".into(),
            name: "ArtCraft Launcher".into(),
            publisher: "Learning Machines LLC".into(),
            installed_version: ver.into(),
            available_version: None,
            source: PackageSourceKind::Winget,
            update_source: None,
            winget_id: Some("ArtCraft.CraftLauncher".into()),
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: None,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };
        let mk_reg = |ver: &str, guid: &str| InstalledApp {
            id: guid.into(),
            name: "ArtCraft Launcher".into(),
            publisher: "Learning Machines LLC".into(),
            installed_version: ver.into(),
            available_version: None,
            source: PackageSourceKind::Unknown,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: None,
            uninstall_command: Some(format!("MsiExec.exe /X{guid}")),
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: true,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::Machine),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };

        let updates = vec![PackageUpdateInfo {
            package_id: "ArtCraft.CraftLauncher".into(),
            name: "ArtCraft Launcher".into(),
            current_version: "0.21.2".into(),
            available_version: "0.21.3".into(),
            source: PackageSourceKind::Winget,
        }];
        let merged = merge_installed_inventory(
            vec![mk_wg("0.21.2"), mk_wg("0.13.0")],
            updates,
            vec![
                mk_reg("0.13.0", "{59BD8798-B842-4890-8A6F-CB33CB5A242E}"),
                mk_reg("0.21.2", "{84AB84DB-3FD6-4EFA-A91D-1D8EB9D51495}"),
            ],
            &[],
        );

        assert_eq!(merged.len(), 2);
        let newer = merged
            .iter()
            .find(|a| a.installed_version == "0.21.2")
            .unwrap();
        let older = merged
            .iter()
            .find(|a| a.installed_version == "0.13.0")
            .unwrap();
        assert_eq!(newer.available_version.as_deref(), Some("0.21.3"));
        assert_eq!(older.available_version, None);
        assert_eq!(
            installed_msi_product_guid(newer).as_deref(),
            Some("{84ab84db-3fd6-4efa-a91d-1d8eb9d51495}")
        );
        assert_eq!(
            installed_msi_product_guid(older).as_deref(),
            Some("{59bd8798-b842-4890-8a6f-cb33cb5a242e}")
        );

        let groups = find_duplicate_app_groups(&merged, false);
        assert_eq!(groups.len(), 1);
        assert!(
            groups[0]
                .reasons
                .contains(&DuplicateReason::DifferentVersions)
        );
        let keep_idx = groups[0].member_indices[groups[0].recommended_member_pos];
        assert_eq!(merged[keep_idx].installed_version, "0.21.2");
    }
}
