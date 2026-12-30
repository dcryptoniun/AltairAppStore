use crate::github::GitHubCheckOutcome;
use crate::merge_installed_inventory;
use crate::provider::{PackageUpdateInfo, ProviderDiagnosticEntry, ProviderHealthState};
use altair_core::{
    AltairSettings, CatalogApp, InstalledApp, PackageSourceKind, installed_aliases,
    versions_match_clean,
};
use std::collections::{HashMap, HashSet};

/// Self-contained scan result for a single provider, enabling partitioned retries and
/// preserving previously valid updates when a scan fails, hits a rate limit, or is offline.
#[derive(Debug, Clone)]
pub struct ProviderScanPartition {
    pub source: PackageSourceKind,
    pub diagnostic: ProviderDiagnosticEntry,
    pub installed: Vec<InstalledApp>,
    pub updates: Vec<PackageUpdateInfo>,
}

/// Result of merging partitioned provider scans + Registry ARP + curated catalog adoption.
#[derive(Debug, Clone)]
pub struct MergedInventorySnapshot {
    pub installed: Vec<InstalledApp>,
    pub updates: Vec<PackageUpdateInfo>,
    pub diagnostics: Vec<ProviderDiagnosticEntry>,
}

/// Merges partitioned desktop + developer-tool scans while preserving prior valid updates for
/// providers whose latest scan failed, was offline, or was unavailable.
pub fn merge_provider_partitions(
    partitions: &[ProviderScanPartition],
    registry_installed: Vec<InstalledApp>,
    curated_apps: &[CatalogApp],
    previous_installed: &[InstalledApp],
    previous_updates: &[PackageUpdateInfo],
) -> MergedInventorySnapshot {
    let mut desktop_installed = Vec::new();
    let mut dev_tool_installed = Vec::new();
    let mut all_updates = Vec::new();
    let mut diagnostics = Vec::with_capacity(partitions.len());
    let mut failed_or_skipped_sources = HashSet::new();
    let mut ready_update_sources = HashSet::new();

    for part in partitions {
        diagnostics.push(part.diagnostic.clone());
        let inv_ok = part.diagnostic.inventory_state == ProviderHealthState::Ready;
        let upd_ok = part.diagnostic.update_state == ProviderHealthState::Ready;

        if inv_ok {
            if part.source.is_dev_tool() {
                dev_tool_installed.extend(part.installed.iter().cloned());
            } else {
                desktop_installed.extend(part.installed.iter().cloned());
            }
        } else if part.diagnostic.inventory_state != ProviderHealthState::Disabled {
            for prev in previous_installed
                .iter()
                .filter(|a| a.source == part.source)
            {
                if part.source.is_dev_tool() {
                    dev_tool_installed.push(prev.clone());
                } else {
                    desktop_installed.push(prev.clone());
                }
            }
        }

        if upd_ok {
            ready_update_sources.insert(part.source);
            all_updates.extend(part.updates.iter().cloned());
        } else if part.diagnostic.update_state != ProviderHealthState::Disabled {
            failed_or_skipped_sources.insert(part.source);
            all_updates.extend(
                previous_updates
                    .iter()
                    .filter(|u| u.source == part.source)
                    .cloned(),
            );
        }
    }

    // Preserve previously discovered GitHub updates across inventory refresh until GitHub check runs.
    for prev_upd in previous_updates {
        if prev_upd.source == PackageSourceKind::GitHub
            && !ready_update_sources.contains(&PackageSourceKind::GitHub)
            && !all_updates.iter().any(|u| {
                u.source == PackageSourceKind::GitHub
                    && u.package_id.eq_ignore_ascii_case(&prev_upd.package_id)
            })
        {
            all_updates.push(prev_upd.clone());
        }
    }

    let mut merged = merge_installed_inventory(
        desktop_installed,
        all_updates.clone(),
        registry_installed,
        curated_apps,
    );

    // Suppress redundant Unmanaged (`Unknown`) Registry/ARP shadows whose normalized or cleaned
    // name matches a managed global dev-tool installation (while preserving distinct WinGet/Scoop/Choco apps).
    let dev_names: HashSet<String> = dev_tool_installed
        .iter()
        .flat_map(|d| {
            [
                crate::normalize_app_name(&d.name),
                crate::duplicates::clean_base_name_for_dup(&d.name),
                crate::normalize_app_name(&d.id),
            ]
        })
        .filter(|n| n.len() >= 4)
        .collect();
    merged.retain(|app| {
        !(app.source == PackageSourceKind::Unknown
            && (dev_names.contains(&crate::normalize_app_name(&app.name))
                || dev_names.contains(&crate::duplicates::clean_base_name_for_dup(&app.name))))
    });

    // Attach dev-tool entries isolated by ecosystem so they never collide with Registry ARP names.
    let mut dev_updates_by_key: HashMap<(PackageSourceKind, String), &PackageUpdateInfo> =
        HashMap::new();
    for u in &all_updates {
        if u.source.is_dev_tool() {
            dev_updates_by_key.insert((u.source, u.package_id.to_ascii_lowercase()), u);
        }
    }
    for mut tool in dev_tool_installed {
        if let Some(upd) = dev_updates_by_key.get(&(tool.source, tool.id.to_ascii_lowercase()))
            && !altair_core::is_placeholder_version(&upd.available_version)
            && (altair_core::is_placeholder_version(&tool.installed_version)
                || (!versions_match_clean(&tool.installed_version, &upd.available_version)
                    && altair_core::compare_versions_clean(
                        &tool.installed_version,
                        &upd.available_version,
                    ) != altair_core::VersionComparison::Older))
        {
            tool.available_version = Some(upd.available_version.clone());
            tool.update_source = Some(tool.source);
        } else if failed_or_skipped_sources.contains(&tool.source)
            && let Some(prev) = previous_installed
                .iter()
                .find(|p| p.source == tool.source && p.id.eq_ignore_ascii_case(&tool.id))
            && prev.available_version.as_deref().is_some_and(|av| {
                !altair_core::is_placeholder_version(av)
                    && !versions_match_clean(&tool.installed_version, av)
            })
        {
            tool.available_version = prev.available_version.clone();
            tool.update_source = prev.update_source;
        }
        merged.push(tool);
    }

    // Restore prior GitHub fallback metadata on surviving rows until background GitHub check completes.
    for inst in &mut merged {
        if inst.available_version.is_none()
            && let Some(prev) = previous_installed.iter().find(|p| {
                p.source == inst.source
                    && p.effective_package_id()
                        .eq_ignore_ascii_case(inst.effective_package_id())
            })
            && prev.effective_update_source() == PackageSourceKind::GitHub
            && prev.available_version.as_deref().is_some_and(|av| {
                !altair_core::is_placeholder_version(av)
                    && !versions_match_clean(&inst.installed_version, av)
            })
        {
            inst.available_version = prev.available_version.clone();
            inst.update_source = Some(PackageSourceKind::GitHub);
        }
    }

    merged.sort_by_key(|a| a.name.to_ascii_lowercase());

    MergedInventorySnapshot {
        installed: merged,
        updates: all_updates,
        diagnostics,
    }
}

/// Carries forward `last_successful_scan_at` from `previous` diagnostics for any provider
/// whose latest scan was failed, offline, or unavailable (never for `Disabled` providers).
pub fn preserve_last_successful_timestamps(
    diagnostics: &mut [ProviderDiagnosticEntry],
    previous: &[ProviderDiagnosticEntry],
) {
    for entry in diagnostics.iter_mut() {
        if entry.inventory_state == ProviderHealthState::Disabled {
            entry.last_successful_scan_at = None;
            continue;
        }
        let ok = entry.inventory_state == ProviderHealthState::Ready
            && entry.update_state == ProviderHealthState::Ready;
        if ok {
            if entry.last_successful_scan_at.is_none() {
                entry.last_successful_scan_at = entry.last_checked_hms.clone();
            }
        } else if entry.last_successful_scan_at.is_none()
            && let Some(prev_ok) = previous
                .iter()
                .find(|p| p.source == entry.source)
                .and_then(|p| p.last_successful_scan_at.clone())
        {
            entry.last_successful_scan_at = Some(prev_ok);
        }
    }
}

/// Target descriptor for checking an installed app against a linked or native GitHub repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubCheckTarget {
    pub pkg_key: String,
    pub repo: String,
    pub installed_version: String,
    pub catalog_slug: String,
    pub asset_hints: Option<altair_core::GitHubAssetHints>,
}

/// Discovers installed apps eligible for background GitHub update checks:
/// - Apps installed directly via `PackageSourceKind::GitHub` (portable/tracked)
/// - Apps matched via `settings.custom_github_repos` across any alias (`effective_package_id`,
///   `id`, `winget_id`, `catalog_slug`)
pub fn collect_github_check_targets(
    installed: &[InstalledApp],
    settings: &AltairSettings,
) -> Vec<GitHubCheckTarget> {
    collect_github_check_targets_with_catalog(installed, settings, &[])
}

/// Discovers installed apps eligible for background GitHub update checks, also resolving
/// curated catalog `sources.github_repo` & `GitHubAssetHints` for GitHub-installed,
/// unmanaged ARP-adopted, GitHub-only catalog apps, or user-preferred GitHub apps.
pub fn collect_github_check_targets_with_catalog(
    installed: &[InstalledApp],
    settings: &AltairSettings,
    curated_apps: &[CatalogApp],
) -> Vec<GitHubCheckTarget> {
    let mut targets = Vec::new();
    let mut seen_keys = HashSet::new();
    let mut cat_by_slug: HashMap<String, &CatalogApp> = HashMap::with_capacity(curated_apps.len());
    for app in curated_apps {
        cat_by_slug.insert(app.slug.to_ascii_lowercase(), app);
    }

    for inst in installed {
        if inst.is_altair_app() || inst.source.is_dev_tool() {
            continue;
        }
        let aliases = installed_aliases(inst);
        let matched_cat = inst
            .catalog_slug
            .as_deref()
            .and_then(|slug| cat_by_slug.get(&slug.to_ascii_lowercase()).copied());
        let prefers_github = aliases.iter().any(|a| {
            settings
                .package_options_for(a)
                .and_then(|o| o.preferred_source)
                == Some(PackageSourceKind::GitHub)
        });
        let allow_curated_github = matched_cat.is_some_and(|cat| {
            inst.source == PackageSourceKind::GitHub
                || inst.source == PackageSourceKind::Unknown
                || prefers_github
                || (cat.sources.winget.is_none()
                    && cat.sources.scoop.is_none()
                    && cat.sources.choco.is_none())
        });

        let repo_opt = settings
            .custom_github_repo_for_aliases(&aliases)
            .map(str::to_string)
            .or_else(|| {
                (inst.source == PackageSourceKind::GitHub
                    && !inst.id.starts_with("arp::")
                    && inst.id.contains('/'))
                .then(|| inst.id.clone())
            })
            .or_else(|| {
                if allow_curated_github {
                    matched_cat.and_then(|cat| cat.sources.github_repo.clone())
                } else {
                    None
                }
            });
        let Some(repo) = repo_opt else {
            continue;
        };
        let pkg_key = inst.effective_package_id().to_string();
        if !seen_keys.insert(pkg_key.to_ascii_lowercase()) {
            continue;
        }
        let slug = inst
            .catalog_slug
            .clone()
            .unwrap_or_else(|| format!("inst-{}", pkg_key.to_ascii_lowercase()));
        let asset_hints = matched_cat.and_then(|cat| cat.sources.github_asset_hints());
        targets.push(GitHubCheckTarget {
            pkg_key,
            repo,
            installed_version: inst.installed_version.clone(),
            catalog_slug: slug,
            asset_hints,
        });
    }

    targets
}

/// Applies a single GitHub repository check result to normalized `installed` and `updates` state
/// using native-first / GitHub-fallback precedence.
///
/// Returns a concise human-readable status message for `github_repo_statuses`.
pub fn apply_github_outcome_to_state(
    installed: &mut [InstalledApp],
    updates: &mut Vec<PackageUpdateInfo>,
    settings: &AltairSettings,
    pkg_key: &str,
    outcome: &anyhow::Result<GitHubCheckOutcome>,
) -> String {
    let matches_pkg = |inst: &InstalledApp| -> bool {
        installed_aliases(inst)
            .iter()
            .any(|a| a.eq_ignore_ascii_case(pkg_key))
    };

    match outcome {
        Ok(GitHubCheckOutcome::UpdateAvailable { latest_version, .. }) => {
            for inst in installed.iter_mut().filter(|i| matches_pkg(i)) {
                let aliases = installed_aliases(inst);
                let prefers_github = aliases.iter().any(|a| {
                    settings
                        .package_options_for(a)
                        .and_then(|o| o.preferred_source)
                        == Some(PackageSourceKind::GitHub)
                });
                let native_has_update = matches!(
                    inst.source,
                    PackageSourceKind::Winget
                        | PackageSourceKind::Scoop
                        | PackageSourceKind::Chocolatey
                ) && inst.available_version.as_deref().is_some_and(|av| {
                    !av.trim().is_empty()
                        && !versions_match_clean(&inst.installed_version, av)
                        && inst.update_source != Some(PackageSourceKind::GitHub)
                });

                // Native package manager takes precedence unless user explicitly prefers GitHub
                // or the native package manager reported no update.
                if native_has_update && !prefers_github {
                    continue;
                }

                inst.available_version = Some(latest_version.clone());
                inst.update_source = Some(PackageSourceKind::GitHub);

                // Replace or insert normalized GitHub update record.
                let canonical_id = inst.effective_package_id().to_string();
                updates.retain(|u| {
                    !(u.source == PackageSourceKind::GitHub
                        && (u.package_id.eq_ignore_ascii_case(pkg_key)
                            || u.package_id.eq_ignore_ascii_case(&canonical_id)))
                });
                if prefers_github {
                    updates.retain(|u| {
                        !(u.source == inst.source
                            && (u.package_id.eq_ignore_ascii_case(pkg_key)
                                || u.package_id.eq_ignore_ascii_case(&canonical_id)))
                    });
                }
                updates.push(PackageUpdateInfo {
                    package_id: canonical_id,
                    name: inst.name.clone(),
                    current_version: inst.installed_version.clone(),
                    available_version: latest_version.clone(),
                    source: PackageSourceKind::GitHub,
                });
            }
            format!("Update available: v{latest_version}")
        }
        Ok(GitHubCheckOutcome::UpToDate {
            current_version,
            latest_version,
            ..
        }) => {
            clear_stale_github_update(installed, updates, pkg_key);
            format!("Up to date (local v{current_version} vs latest v{latest_version})")
        }
        Ok(GitHubCheckOutcome::UnknownInstalledVersion {
            latest_version,
            asset,
            ..
        }) => {
            let asset_note = asset
                .as_ref()
                .map(|a| format!(" • Asset: {}", a.name))
                .unwrap_or_else(|| " • No Windows asset".to_string());
            format!("Latest release v{latest_version} (local version unknown){asset_note}")
        }
        Ok(GitHubCheckOutcome::PrereleaseOnly { latest_tag, .. }) => {
            clear_stale_github_update(installed, updates, pkg_key);
            format!("Only pre-releases published (latest tag {latest_tag})")
        }
        Ok(GitHubCheckOutcome::NoReleasesPublished) => {
            clear_stale_github_update(installed, updates, pkg_key);
            "Repository has no published GitHub Releases yet".to_string()
        }
        Ok(GitHubCheckOutcome::RepoNotFound) => {
            clear_stale_github_update(installed, updates, pkg_key);
            "Repository not found or private (HTTP 404)".to_string()
        }
        Ok(GitHubCheckOutcome::RateLimited { reset_hint }) => {
            // Preserve previously valid updates when rate-limited.
            let hint = reset_hint
                .clone()
                .unwrap_or_else(|| "try again later".to_string());
            format!("GitHub API rate limit reached ({hint}) — cached status retained")
        }
        Ok(GitHubCheckOutcome::NoCompatibleWindowsAsset { latest_version, .. }) => {
            clear_stale_github_update(installed, updates, pkg_key);
            format!("Release v{latest_version} has no compatible Windows asset")
        }
        Err(err) => {
            // Preserve previously valid updates on transient network/timeout errors.
            format!("Check failed: {err} — cached status retained")
        }
    }
}

fn clear_stale_github_update(
    installed: &mut [InstalledApp],
    updates: &mut Vec<PackageUpdateInfo>,
    pkg_key: &str,
) {
    let mut aliases_to_clear = vec![pkg_key.to_ascii_lowercase()];
    for inst in installed.iter_mut() {
        let aliases = installed_aliases(inst);
        if aliases.iter().any(|a| a.eq_ignore_ascii_case(pkg_key)) {
            aliases_to_clear.extend(aliases);
            if inst.update_source == Some(PackageSourceKind::GitHub)
                || matches!(
                    inst.source,
                    PackageSourceKind::GitHub | PackageSourceKind::Unknown
                )
            {
                inst.available_version = None;
                inst.update_source = None;
            }
        }
    }
    updates.retain(|u| {
        !(u.source == PackageSourceKind::GitHub
            && aliases_to_clear
                .iter()
                .any(|a| u.package_id.eq_ignore_ascii_case(a)))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::{GitHubReleaseAsset, GitHubReleaseInfo};
    use altair_core::PackageInstallOptions;

    fn sample_release(tag: &str) -> GitHubReleaseInfo {
        GitHubReleaseInfo {
            tag_name: tag.to_string(),
            name: Some(tag.to_string()),
            body: None,
            html_url: format!("https://github.com/org/app/releases/tag/{tag}"),
            published_at: None,
            prerelease: false,
            draft: false,
            assets: vec![GitHubReleaseAsset {
                name: "app-windows-x64-setup.exe".into(),
                size: 1024,
                browser_download_url: format!(
                    "https://github.com/org/app/releases/download/{tag}/app-windows-x64-setup.exe"
                ),
            }],
        }
    }

    fn sample_winget_app(
        id: &str,
        slug: &str,
        inst_ver: &str,
        avail: Option<&str>,
    ) -> InstalledApp {
        InstalledApp {
            id: id.into(),
            name: id.into(),
            publisher: "Org".into(),
            installed_version: inst_ver.into(),
            available_version: avail.map(str::to_string),
            source: PackageSourceKind::Winget,
            update_source: None,
            winget_id: Some(id.into()),
            catalog_slug: Some(slug.into()),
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
        }
    }

    #[test]
    fn linked_github_fallback_surfaces_on_winget_app_and_clears_when_up_to_date() {
        let mut installed = vec![sample_winget_app("Org.App", "org-app", "1.0.0", None)];
        let mut updates = Vec::new();
        let mut settings = AltairSettings::default();
        settings
            .set_custom_github_repo("org-app", Some("org/app"))
            .unwrap();

        let targets = collect_github_check_targets(&installed, &settings);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].pkg_key, "Org.App");

        let outcome_upd = Ok(GitHubCheckOutcome::UpdateAvailable {
            latest_version: "1.2.0".into(),
            release: sample_release("v1.2.0"),
            asset: None,
            sha256: None,
        });
        apply_github_outcome_to_state(
            &mut installed,
            &mut updates,
            &settings,
            &targets[0].pkg_key,
            &outcome_upd,
        );

        assert_eq!(installed[0].available_version.as_deref(), Some("1.2.0"));
        assert_eq!(installed[0].update_source, Some(PackageSourceKind::GitHub));
        assert_eq!(installed[0].source, PackageSourceKind::Winget);
        assert!(installed[0].has_pending_update());
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].source, PackageSourceKind::GitHub);

        // Transient rate limit must NOT erase the discovered update.
        let outcome_rl = Ok(GitHubCheckOutcome::RateLimited {
            reset_hint: Some("Resets around 12:30".into()),
        });
        apply_github_outcome_to_state(
            &mut installed,
            &mut updates,
            &settings,
            &targets[0].pkg_key,
            &outcome_rl,
        );
        assert_eq!(installed[0].available_version.as_deref(), Some("1.2.0"));
        assert_eq!(updates.len(), 1);

        // Subsequent UpToDate clears the stale GitHub update cleanly.
        let outcome_ok = Ok(GitHubCheckOutcome::UpToDate {
            current_version: "1.2.0".into(),
            latest_version: "1.2.0".into(),
            release: sample_release("v1.2.0"),
        });
        apply_github_outcome_to_state(
            &mut installed,
            &mut updates,
            &settings,
            &targets[0].pkg_key,
            &outcome_ok,
        );
        assert_eq!(installed[0].available_version, None);
        assert_eq!(installed[0].update_source, None);
        assert!(updates.is_empty());
    }

    #[test]
    fn native_winget_update_wins_unless_user_prefers_github() {
        let mut installed = vec![sample_winget_app(
            "Org.App",
            "org-app",
            "1.0.0",
            Some("1.1.0"),
        )];
        let mut updates = vec![PackageUpdateInfo {
            package_id: "Org.App".into(),
            name: "Org.App".into(),
            current_version: "1.0.0".into(),
            available_version: "1.1.0".into(),
            source: PackageSourceKind::Winget,
        }];
        let mut settings = AltairSettings::default();

        let outcome_gh = Ok(GitHubCheckOutcome::UpdateAvailable {
            latest_version: "1.2.0".into(),
            release: sample_release("v1.2.0"),
            asset: None,
            sha256: None,
        });
        apply_github_outcome_to_state(
            &mut installed,
            &mut updates,
            &settings,
            "Org.App",
            &outcome_gh,
        );
        // Native WinGet takes precedence over GitHub by default.
        assert_eq!(installed[0].available_version.as_deref(), Some("1.1.0"));
        assert_eq!(
            installed[0].effective_update_source(),
            PackageSourceKind::Winget
        );
        assert_eq!(updates.len(), 1);

        // User explicitly chooses GitHub as preferred source.
        settings.set_package_options(
            "Org.App",
            PackageInstallOptions {
                preferred_source: Some(PackageSourceKind::GitHub),
                ..Default::default()
            },
        );
        apply_github_outcome_to_state(
            &mut installed,
            &mut updates,
            &settings,
            "Org.App",
            &outcome_gh,
        );
        assert_eq!(installed[0].available_version.as_deref(), Some("1.2.0"));
        assert_eq!(installed[0].update_source, Some(PackageSourceKind::GitHub));
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].source, PackageSourceKind::GitHub);
    }

    #[test]
    fn failed_provider_partition_retains_prior_updates_and_dev_tools_never_collide() {
        let prev_updates = vec![PackageUpdateInfo {
            package_id: "Git.Git".into(),
            name: "Git".into(),
            current_version: "2.47.0".into(),
            available_version: "2.47.1".into(),
            source: PackageSourceKind::Winget,
        }];
        let prev_installed = vec![sample_winget_app(
            "Git.Git",
            "git",
            "2.47.0",
            Some("2.47.1"),
        )];

        let partitions = vec![
            ProviderScanPartition {
                source: PackageSourceKind::Winget,
                diagnostic: ProviderDiagnosticEntry {
                    source: PackageSourceKind::Winget,
                    label: "WinGet".into(),
                    inventory_state: ProviderHealthState::Ready,
                    update_state: ProviderHealthState::ScanFailed,
                    inventory_count: 1,
                    update_count: 0,
                    error_summary: Some("timeout".into()),
                    last_checked_hms: None,
                    last_successful_scan_at: None,
                },
                installed: vec![sample_winget_app("Git.Git", "git", "2.47.0", None)],
                updates: vec![],
            },
            ProviderScanPartition {
                source: PackageSourceKind::Pipx,
                diagnostic: ProviderDiagnosticEntry {
                    source: PackageSourceKind::Pipx,
                    label: "pipx".into(),
                    inventory_state: ProviderHealthState::Ready,
                    update_state: ProviderHealthState::Ready,
                    inventory_count: 1,
                    update_count: 0,
                    error_summary: None,
                    last_checked_hms: None,
                    last_successful_scan_at: None,
                },
                installed: vec![InstalledApp {
                    id: "ruff".into(),
                    name: "ruff".into(),
                    publisher: "pipx".into(),
                    installed_version: "0.9.0".into(),
                    available_version: None,
                    source: PackageSourceKind::Pipx,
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
                    install_scope: Some(altair_core::InstallScope::User),
                    is_pinned: false,
                    is_ignored: false,
                    is_self_updating: false,
                    estimated_size_kb: None,
                    install_date: None,
                }],
                updates: vec![],
            },
            ProviderScanPartition {
                source: PackageSourceKind::UvTool,
                diagnostic: ProviderDiagnosticEntry {
                    source: PackageSourceKind::UvTool,
                    label: "uv tool".into(),
                    inventory_state: ProviderHealthState::Ready,
                    update_state: ProviderHealthState::Ready,
                    inventory_count: 1,
                    update_count: 1,
                    error_summary: None,
                    last_checked_hms: None,
                    last_successful_scan_at: None,
                },
                installed: vec![InstalledApp {
                    id: "ruff".into(),
                    name: "ruff".into(),
                    publisher: "uv tool".into(),
                    installed_version: "0.8.0".into(),
                    available_version: None,
                    source: PackageSourceKind::UvTool,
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
                    install_scope: Some(altair_core::InstallScope::User),
                    is_pinned: false,
                    is_ignored: false,
                    is_self_updating: false,
                    estimated_size_kb: None,
                    install_date: None,
                }],
                updates: vec![PackageUpdateInfo {
                    package_id: "ruff".into(),
                    name: "ruff".into(),
                    current_version: "0.8.0".into(),
                    available_version: "0.9.1".into(),
                    source: PackageSourceKind::UvTool,
                }],
            },
        ];

        let snap =
            merge_provider_partitions(&partitions, vec![], &[], &prev_installed, &prev_updates);
        assert_eq!(snap.installed.len(), 3);
        let git = snap.installed.iter().find(|a| a.id == "Git.Git").unwrap();
        assert_eq!(git.available_version.as_deref(), Some("2.47.1"));
        assert!(
            snap.installed
                .iter()
                .any(|a| a.source == PackageSourceKind::Pipx && a.id == "ruff")
        );
        assert!(
            snap.installed
                .iter()
                .any(|a| a.source == PackageSourceKind::UvTool
                    && a.id == "ruff"
                    && a.available_version.as_deref() == Some("0.9.1"))
        );
    }

    #[test]
    fn collect_targets_includes_catalog_github_apps_for_arp_and_github_only() {
        let cat = CatalogApp {
            slug: "anything".into(),
            name: "Anything".into(),
            publisher: "prash-p".into(),
            summary: String::new(),
            description: String::new(),
            categories: vec!["utilities".into()],
            tags: vec![],
            badges: vec![],
            license: "MIT".into(),
            homepage: "https://github.com/prash-p/anything".into(),
            repository: None,
            version: "0.8.2".into(),
            size_mb: None,
            installer_type: "exe".into(),
            self_updating: true,
            no_admin_required: true,
            sources: altair_core::PackageSources {
                winget: None,
                scoop: None,
                choco: None,
                github_repo: Some("prash-p/anything".into()),
                portable_available: true,
                github_setup_asset: Some("Anything-*setup.exe".into()),
                ..Default::default()
            },
            media: altair_core::AppMedia::default(),
            is_curated: true,
            popularity_score: 70,
            updated_at: None,
        };
        let mut arp_installed = sample_winget_app("arp::anything", "anything", "0.9.0", None);
        arp_installed.source = PackageSourceKind::Unknown;
        arp_installed.winget_id = None;
        arp_installed.catalog_slug = Some("anything".into());

        let targets = collect_github_check_targets_with_catalog(
            &[arp_installed],
            &AltairSettings::default(),
            &[cat],
        );
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].repo, "prash-p/anything");
        assert_eq!(
            targets[0]
                .asset_hints
                .as_ref()
                .and_then(|h| h.setup_asset.as_deref()),
            Some("Anything-*setup.exe")
        );
    }

    #[test]
    fn merge_partitions_suppresses_unknown_arp_shadow_when_dev_tool_present() {
        let cargo_part = ProviderScanPartition {
            source: PackageSourceKind::Cargo,
            diagnostic: ProviderDiagnosticEntry {
                source: PackageSourceKind::Cargo,
                label: "Cargo".into(),
                inventory_state: ProviderHealthState::Ready,
                update_state: ProviderHealthState::Ready,
                inventory_count: 1,
                update_count: 0,
                error_summary: None,
                last_checked_hms: None,
                last_successful_scan_at: None,
            },
            installed: vec![InstalledApp {
                id: "ripgrep".into(),
                name: "ripgrep".into(),
                publisher: "Cargo (crates.io)".into(),
                installed_version: "14.1.0".into(),
                available_version: None,
                source: PackageSourceKind::Cargo,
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
                install_scope: None,
                is_pinned: false,
                is_ignored: false,
                is_self_updating: false,
                estimated_size_kb: None,
                install_date: None,
            }],
            updates: Vec::new(),
        };
        let mut arp_shadow = sample_winget_app("arp::ripgrep", "ripgrep", "14.1.0", None);
        arp_shadow.name = "ripgrep".into();
        arp_shadow.source = PackageSourceKind::Unknown;
        arp_shadow.winget_id = None;
        arp_shadow.catalog_slug = None;

        let snap = merge_provider_partitions(&[cargo_part], vec![arp_shadow], &[], &[], &[]);
        assert_eq!(snap.installed.len(), 1);
        assert_eq!(snap.installed[0].source, PackageSourceKind::Cargo);
    }

    fn diag(
        source: PackageSourceKind,
        inv: ProviderHealthState,
        upd: ProviderHealthState,
        checked: Option<&str>,
        last_ok: Option<&str>,
    ) -> ProviderDiagnosticEntry {
        ProviderDiagnosticEntry {
            source,
            label: source.display_name().to_string(),
            inventory_state: inv,
            update_state: upd,
            inventory_count: 0,
            update_count: 0,
            error_summary: None,
            last_checked_hms: checked.map(str::to_string),
            last_successful_scan_at: last_ok.map(str::to_string),
        }
    }

    #[test]
    fn state_matrix_empty_clears_stale_failure_retains_disabled_clears_and_retry_replaces() {
        let winget_app = sample_winget_app("Org.Alpha", "alpha", "1.0.0", Some("2.0.0"));
        let winget_upd = PackageUpdateInfo {
            package_id: "Org.Alpha".into(),
            name: "Alpha".into(),
            current_version: "1.0.0".into(),
            available_version: "2.0.0".into(),
            source: PackageSourceKind::Winget,
        };
        let scoop_upd = PackageUpdateInfo {
            package_id: "ripgrep".into(),
            name: "ripgrep".into(),
            current_version: "14.0.0".into(),
            available_version: "14.1.0".into(),
            source: PackageSourceKind::Scoop,
        };

        // 1. First scan (no prior data) -> clean empty snapshot.
        let first = merge_provider_partitions(
            &[ProviderScanPartition {
                source: PackageSourceKind::Winget,
                diagnostic: diag(
                    PackageSourceKind::Winget,
                    ProviderHealthState::Ready,
                    ProviderHealthState::Ready,
                    Some("10:00:00"),
                    None,
                ),
                installed: vec![],
                updates: vec![],
            }],
            vec![],
            &[],
            &[],
            &[],
        );
        assert!(first.installed.is_empty());
        assert!(first.updates.is_empty());

        // 2. Successful empty scan clears stale prior updates for that provider.
        let cleared = merge_provider_partitions(
            &[ProviderScanPartition {
                source: PackageSourceKind::Winget,
                diagnostic: diag(
                    PackageSourceKind::Winget,
                    ProviderHealthState::Ready,
                    ProviderHealthState::Ready,
                    Some("10:05:00"),
                    None,
                ),
                installed: vec![sample_winget_app("Org.Alpha", "alpha", "2.0.0", None)],
                updates: vec![],
            }],
            vec![],
            &[],
            std::slice::from_ref(&winget_app),
            std::slice::from_ref(&winget_upd),
        );
        assert!(cleared.updates.is_empty());

        // 3. Failed scan retains prior data and preserves last_successful_scan_at.
        let mut failed_snap = merge_provider_partitions(
            &[ProviderScanPartition {
                source: PackageSourceKind::Winget,
                diagnostic: diag(
                    PackageSourceKind::Winget,
                    ProviderHealthState::ScanFailed,
                    ProviderHealthState::ScanFailed,
                    Some("10:10:00"),
                    None,
                ),
                installed: vec![],
                updates: vec![],
            }],
            vec![],
            &[],
            std::slice::from_ref(&winget_app),
            std::slice::from_ref(&winget_upd),
        );
        preserve_last_successful_timestamps(
            &mut failed_snap.diagnostics,
            &[diag(
                PackageSourceKind::Winget,
                ProviderHealthState::Ready,
                ProviderHealthState::Ready,
                Some("10:05:00"),
                Some("10:05:00"),
            )],
        );
        assert_eq!(failed_snap.updates.len(), 1);
        assert_eq!(
            failed_snap.diagnostics[0].freshness_label(),
            "Unavailable (cached 10:05:00)"
        );

        // 4. Disabled provider clears prior data and displays Disabled.
        let mut disabled_snap = merge_provider_partitions(
            &[ProviderScanPartition {
                source: PackageSourceKind::Winget,
                diagnostic: diag(
                    PackageSourceKind::Winget,
                    ProviderHealthState::Disabled,
                    ProviderHealthState::Disabled,
                    Some("10:15:00"),
                    Some("10:05:00"),
                ),
                installed: vec![],
                updates: vec![],
            }],
            vec![],
            &[],
            std::slice::from_ref(&winget_app),
            std::slice::from_ref(&winget_upd),
        );
        preserve_last_successful_timestamps(
            &mut disabled_snap.diagnostics,
            &failed_snap.diagnostics,
        );
        assert!(disabled_snap.updates.is_empty());
        assert_eq!(disabled_snap.diagnostics[0].freshness_label(), "Disabled");

        // 5. Partial success + retry replaces prior partition without duplicates.
        let retried = merge_provider_partitions(
            &[
                ProviderScanPartition {
                    source: PackageSourceKind::Winget,
                    diagnostic: diag(
                        PackageSourceKind::Winget,
                        ProviderHealthState::Ready,
                        ProviderHealthState::Ready,
                        Some("10:20:00"),
                        Some("10:20:00"),
                    ),
                    installed: vec![winget_app.clone()],
                    updates: vec![winget_upd.clone()],
                },
                ProviderScanPartition {
                    source: PackageSourceKind::Scoop,
                    diagnostic: diag(
                        PackageSourceKind::Scoop,
                        ProviderHealthState::ScanFailed,
                        ProviderHealthState::ScanFailed,
                        Some("10:20:00"),
                        None,
                    ),
                    installed: vec![],
                    updates: vec![],
                },
            ],
            vec![],
            &[],
            &[winget_app],
            &[winget_upd, scoop_upd],
        );
        assert_eq!(
            retried
                .updates
                .iter()
                .filter(|u| u.source == PackageSourceKind::Winget)
                .count(),
            1
        );
        assert_eq!(
            retried
                .updates
                .iter()
                .filter(|u| u.source == PackageSourceKind::Scoop)
                .count(),
            1
        );
    }
}
