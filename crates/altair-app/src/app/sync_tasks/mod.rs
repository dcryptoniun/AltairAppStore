use super::*;

mod catalog_media;
mod github_search;
mod self_update_deps;

impl AltairApp {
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
            let prev = self.state.pending_inventory_refresh.unwrap_or(false);
            self.state.pending_inventory_refresh = Some(prev || manual);
            return;
        }
        self.state.scanning_inventory = true;
        self.state.inventory_scan_gen = self.state.inventory_scan_gen.wrapping_add(1).max(1);
        let scan_gen = self.state.inventory_scan_gen;
        cx.notify();

        let rt = self.state.runtime.clone();
        let curated = self.state.curated_apps.clone();
        let settings_snapshot = self.state.settings.clone();
        let prev_installed = self.state.installed.clone();
        let prev_updates = self.state.updates.clone();
        let prev_diagnostics = self.state.scan_report.providers.clone();
        let prev_guards = self.state.guard_status.clone();
        let prev_procs = self.state.running_processes.clone();
        let prev_reg_hints = self.state.registry_github_hints.clone();
        let prev_reg_apps: Vec<InstalledApp> = prev_installed
            .iter()
            .filter(|a| a.source == PackageSourceKind::Unknown)
            .cloned()
            .collect();
        let online = self.state.is_effective_online();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            use altair_pm::{
                InventoryScanReport, ProviderDiagnosticEntry, ProviderHealthState,
                ProviderScanPartition, merge_provider_partitions,
            };
            let checked_hms = Local::now().format("%H:%M:%S").to_string();
            let sources_to_scan = [
                PackageSourceKind::Winget,
                PackageSourceKind::MsStore,
                PackageSourceKind::Scoop,
                PackageSourceKind::Chocolatey,
                PackageSourceKind::Npm,
                PackageSourceKind::Pipx,
                PackageSourceKind::UvTool,
                PackageSourceKind::DotNet,
                PackageSourceKind::Cargo,
                PackageSourceKind::PowerShellGallery,
                PackageSourceKind::Bun,
                PackageSourceKind::Pip,
                PackageSourceKind::Vcpkg,
            ];
            // Limit concurrent CLI provider scans to 2 so sync/refresh never starves UI or disk.
            let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(2));
            let mut handles = Vec::with_capacity(sources_to_scan.len());

            // Kick off Registry + Portable GitHub + Guards + Drives on a dedicated low-priority
            // thread IN PARALLEL with CLI provider scans (instead of blocking serially afterward).
            let settings_for_block = settings_snapshot.clone();
            let reg_rx = altair_pm::spawn_low_priority_blocking("altair-reg-scan", move || {
                let drives = altair_pm::list_available_drives();
                let portable_roots =
                    altair_pm::resolve_portable_roots(&settings_for_block, &drives);
                (
                    altair_pm::scan_registry_installed_apps(),
                    altair_pm::scan_registry_github_hints(),
                    altair_pm::scan_portable_github_apps_in_roots(&portable_roots),
                    altair_pm::evaluate_guards(&settings_for_block),
                    altair_pm::running_process_names(),
                    drives,
                )
            });

            for source in sources_to_scan {
                let enabled = settings_snapshot.is_source_enabled(source);
                let check_edge = settings_snapshot.check_edge_updates;
                let permit_sem = sem.clone();
                let hms = checked_hms.clone();
                handles.push((
                    source,
                    tokio::spawn(async move {
                        let _permit = permit_sem.acquire_owned().await.ok();
                        let mut part =
                            scan_single_provider_partition(source, enabled, online, manual, &hms)
                                .await;
                        altair_pm::strip_edge_updates_from_partition(&mut part, check_edge);
                        part
                    }),
                ));
            }

            let mut partitions: Vec<ProviderScanPartition> =
                Vec::with_capacity(sources_to_scan.len());
            for (source, handle) in handles {
                match handle.await {
                    Ok(part) => partitions.push(part),
                    Err(join_err) => {
                        let reason = format!(
                            "{} scan task failed: {}",
                            source.display_name(),
                            if join_err.is_panic() {
                                "task panicked"
                            } else {
                                "task cancelled"
                            }
                        );
                        tracing::error!(provider = %source.display_name(), error = %join_err, "provider scan task join failure");
                        partitions.push(failed_provider_partition(source, &checked_hms, reason));
                    }
                }
            }

            let enable_github = settings_snapshot.enable_github_releases;
            let blocking_res = reg_rx.await;

            let (reg, reg_hints, portable_gh, guards, procs, detected_drives, reg_error) =
                match blocking_res {
                    Ok(data) => (data.0, data.1, data.2, data.3, data.4, data.5, None),
                    Err(recv_err) => {
                        tracing::error!(error = %recv_err, "Registry & system scan thread failed");
                        (
                            prev_reg_apps,
                            prev_reg_hints,
                            Vec::new(),
                            prev_guards,
                            prev_procs,
                            Vec::new(),
                            Some("Windows Registry scan interrupted".to_string()),
                        )
                    }
                };

            partitions.push(ProviderScanPartition {
                source: PackageSourceKind::GitHub,
                diagnostic: ProviderDiagnosticEntry {
                    source: PackageSourceKind::GitHub,
                    label: "GitHub Portable".to_string(),
                    inventory_state: if enable_github {
                        ProviderHealthState::Ready
                    } else {
                        ProviderHealthState::Disabled
                    },
                    update_state: if !enable_github {
                        ProviderHealthState::Disabled
                    } else if !online {
                        ProviderHealthState::OfflineSkipped
                    } else {
                        ProviderHealthState::Ready
                    },
                    inventory_count: portable_gh.len(),
                    update_count: 0,
                    error_summary: None,
                    last_checked_hms: Some(checked_hms.clone()),
                    last_successful_scan_at: None,
                },
                installed: portable_gh,
                updates: Vec::new(),
            });

            let prefer_portable_scoop = settings_snapshot.prefer_portable_scoop;
            let (mut snap, duplicate_groups) =
                altair_pm::spawn_low_priority_blocking("altair-inv-merge", {
                    let partitions_m = partitions.clone();
                    let reg_m = reg.clone();
                    move || {
                        let mut s = merge_provider_partitions(
                            &partitions_m,
                            reg_m,
                            &curated,
                            &prev_installed,
                            &prev_updates,
                        );
                        altair_pm::preserve_last_successful_timestamps(
                            &mut s.diagnostics,
                            &prev_diagnostics,
                        );
                        let dups =
                            altair_pm::find_duplicate_app_groups(&s.installed, prefer_portable_scoop);
                        (s, dups)
                    }
                })
                .await
                .unwrap_or_else(|_| {
                    (
                        altair_pm::MergedInventorySnapshot {
                            installed: Vec::new(),
                            updates: Vec::new(),
                            diagnostics: Vec::new(),
                        },
                        Vec::new(),
                    )
                });
            let known_for_fs = snap.installed.clone();
            let drives_for_fs = detected_drives.clone();
            let settings_for_fs = settings_snapshot.clone();
            let fs_res = altair_pm::spawn_low_priority_blocking("altair-drive-scan", move || {
                altair_pm::scan_custom_and_drive_apps_with_report(
                    &settings_for_fs,
                    &drives_for_fs,
                    &known_for_fs,
                )
            })
            .await
            .unwrap_or_else(|recv_err| {
                tracing::error!(error = %recv_err, "Multi-drive custom-folder scan thread failed");
                altair_pm::DriveScanResult::default()
            });
            let fs_apps = fs_res.apps;
            let drive_scan_summary = fs_res.summary;
            if !drive_scan_summary.complete {
                tracing::warn!(
                    roots_limited = drive_scan_summary.roots_limited,
                    roots_unavailable = drive_scan_summary.roots_unavailable,
                    access_errors = drive_scan_summary.access_errors,
                    dirs_visited = drive_scan_summary.dirs_visited,
                    "Multi-drive folder scan completed partially"
                );
            }
            let fs_count = fs_apps.len();
            if fs_count > 0 {
                snap.installed.extend(fs_apps);
                snap.installed.sort_by_key(|a| a.name.to_ascii_lowercase());
            }
            let mut provider_entries = snap.diagnostics;
            provider_entries.push(registry_diagnostic_entry(
                reg.len(),
                &checked_hms,
                reg_error,
            ));
            let scan_report = InventoryScanReport {
                providers: provider_entries,
            };
            let partition_map: std::collections::HashMap<PackageSourceKind, ProviderScanPartition> =
                partitions.into_iter().map(|p| (p.source, p)).collect();
            let _ = tx.send((
                snap.installed,
                reg_hints,
                snap.updates,
                guards,
                procs,
                scan_report,
                partition_map,
                detected_drives,
                drive_scan_summary,
                duplicate_groups,
            ));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((
                merged,
                reg_hints,
                all_upds,
                guards,
                procs,
                scan_report,
                partition_map,
                detected_drives,
                drive_scan_summary,
                mut precomputed_dups,
            )) = rx.await
            {
                let _ = this.update(cx, |app, cx| {
                    if app.state.inventory_scan_gen != scan_gen {
                        tracing::debug!(
                            expected_gen = app.state.inventory_scan_gen,
                            stale_gen = scan_gen,
                            "ignoring stale inventory scan result"
                        );
                        return;
                    }
                    app.state.installed = merged;
                    app.state.registry_github_hints = reg_hints;
                    app.state.updates = all_upds;
                    app.state.scan_report = scan_report;
                    app.state.provider_partitions = partition_map;
                    app.state.detected_drives = detected_drives;
                    app.state.drive_scan_summary = Some(drive_scan_summary);
                    app.state.guard_status = guards;
                    app.state.set_running_processes(procs);
                    app.state.discover_refresh_seed =
                        app.state.discover_refresh_seed.wrapping_add(1).max(1);
                    precomputed_dups
                        .retain(|g| !app.state.dismissed_duplicate_groups.contains(&g.group_key));
                    app.state.duplicate_groups = precomputed_dups;
                    app.state.sync_installed_flags_with_precomputed_dups();
                    app.state.scanning_inventory = false;
                    app.state.last_refresh_at = Some(Local::now().format("%H:%M:%S").to_string());
                    app.state.last_auto_check_at = Some(Utc::now());
                    let upd_count = app.state.actionable_updates().len();
                    app.sync_tray_status();
                    if app.state.settings.enable_github_releases && app.state.is_effective_online()
                    {
                        app.check_custom_github_updates_with_options(manual, cx);
                        app.probe_github_rate_limit(false, cx);
                    } else {
                        app.state.refresh_github_rate_limit_info();
                    }
                    if let Some(fail_msg) = app.state.scan_report.failed_summary() {
                        app.log_audit(
                            AuditCategory::System,
                            AuditLevel::Warning,
                            "Provider Scan Incomplete",
                            None,
                            &fail_msg,
                        );
                        if manual {
                            app.set_status_banner(
                                format!("Partial scan completed with errors: {fail_msg}"),
                                cx,
                            );
                        }
                    } else if manual {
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
                    app.maybe_run_scheduled_backup(cx);
                    if let Some(pending_manual) = app.state.pending_inventory_refresh.take() {
                        app.refresh_installed_inventory_with_options(pending_manual, false, cx);
                    }
                    cx.notify();
                });
            } else {
                let _ = this.update(cx, |app, cx| {
                    if app.state.inventory_scan_gen != scan_gen {
                        return;
                    }
                    app.state.scanning_inventory = false;
                    if let Some(pending_manual) = app.state.pending_inventory_refresh.take() {
                        app.refresh_installed_inventory_with_options(pending_manual, false, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Retries inventory and update scanning for a single provider without discarding healthy
    /// updates from other providers.
    pub fn retry_provider_scan(&mut self, source: PackageSourceKind, cx: &mut Context<Self>) {
        if source == PackageSourceKind::GitHub {
            self.check_custom_github_updates_with_options(true, cx);
            return;
        }
        if self.state.scanning_inventory || self.state.retrying_provider == Some(source) {
            return;
        }
        self.state.retrying_provider = Some(source);
        self.state.inventory_scan_gen = self.state.inventory_scan_gen.wrapping_add(1).max(1);
        let scan_gen = self.state.inventory_scan_gen;
        cx.notify();

        let rt = self.state.runtime.clone();
        let enabled = self.state.settings.is_source_enabled(source);
        let check_edge = self.state.settings.check_edge_updates;
        let online = self.state.is_effective_online();
        let curated = self.state.curated_apps.clone();
        let mut partitions_snapshot = self.state.provider_partitions.clone();
        let prev_installed = self.state.installed.clone();
        let prev_updates = self.state.updates.clone();
        let prev_reg_apps: Vec<InstalledApp> = prev_installed
            .iter()
            .filter(|a| a.source == PackageSourceKind::Unknown)
            .cloned()
            .collect();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let hms = Local::now().format("%H:%M:%S").to_string();
            let mut part =
                scan_single_provider_partition(source, enabled, online, true, &hms).await;
            altair_pm::strip_edge_updates_from_partition(&mut part, check_edge);
            partitions_snapshot.insert(source, part.clone());
            let partitions_vec: Vec<altair_pm::ProviderScanPartition> =
                partitions_snapshot.values().cloned().collect();
            let (reg, reg_error) = match tokio::task::spawn_blocking(
                altair_pm::scan_registry_installed_apps,
            )
            .await
            {
                Ok(apps) => (apps, None),
                Err(join_err) => {
                    tracing::error!(error = %join_err, "Registry rescan task failed during retry");
                    (
                        prev_reg_apps,
                        Some(if join_err.is_panic() {
                            "Windows Registry scan panicked".to_string()
                        } else {
                            "Windows Registry scan cancelled".to_string()
                        }),
                    )
                }
            };
            let snap = altair_pm::merge_provider_partitions(
                &partitions_vec,
                reg.clone(),
                &curated,
                &prev_installed,
                &prev_updates,
            );
            let _ = tx.send((part, snap, reg.len(), reg_error, hms));
        });

        cx.spawn(async move |this, cx| {
            let Ok((part, snap, reg_len, reg_error, hms)) = rx.await else {
                let _ = this.update(cx, |app, cx| {
                    app.state.retrying_provider = None;
                    cx.notify();
                });
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.retrying_provider = None;
                if app.state.inventory_scan_gen != scan_gen {
                    tracing::debug!(
                        provider = %source.display_name(),
                        expected_gen = app.state.inventory_scan_gen,
                        stale_gen = scan_gen,
                        "ignoring stale provider retry scan result"
                    );
                    cx.notify();
                    return;
                }
                app.state.provider_partitions.insert(source, part.clone());
                app.state.installed = snap.installed;
                app.state.updates = snap.updates;
                let mut entries = snap.diagnostics;
                entries.push(registry_diagnostic_entry(reg_len, &hms, reg_error));
                app.state.scan_report = altair_pm::InventoryScanReport { providers: entries };
                app.state.sync_installed_flags();
                app.sync_tray_status();
                if app.state.settings.is_auto_update_enabled() {
                    app.maybe_apply_auto_update_policy(cx);
                }
                if let Some(err) = &part.diagnostic.error_summary {
                    app.set_status_banner(
                        format!("{} retry failed: {err}", part.diagnostic.label),
                        cx,
                    );
                } else {
                    app.set_status_banner(
                        format!(
                            "{} refreshed ({} installed, {} update(s)).",
                            part.diagnostic.label,
                            part.diagnostic.inventory_count,
                            part.diagnostic.update_count
                        ),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Asynchronously verifies whether pending updates changed installer download hosts
    /// compared to the currently installed version (surfacing a non-blocking warning badge).
    pub(in crate::app) fn check_pending_update_installer_hosts(&mut self, cx: &mut Context<Self>) {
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
            let pkg_id = app.effective_package_id().to_string();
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
                let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(2));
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
                let packages =
                    altair_catalog::download_and_parse_source2(&http, &dest_db, None).await?;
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
            let res = rx.await.unwrap_or_else(|_| {
                Err(anyhow::anyhow!("WinGet index worker stopped unexpectedly"))
            });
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
                        app.state.refresh_discover_cache();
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
                        app.state.refresh_browse_results();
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
        })
        .detach();
    }
}

/// Streams an HTTP response body into memory while enforcing a hard `max_bytes` cap cleanly.
pub(super) async fn read_bounded_bytes(
    mut resp: reqwest::Response,
    max_bytes: usize,
) -> Option<Vec<u8>> {
    if let Some(len) = resp.content_length()
        && len > max_bytes as u64
    {
        return None;
    }
    let initial_cap = resp
        .content_length()
        .and_then(|l| usize::try_from(l).ok())
        .map(|l| l.min(max_bytes).min(64 * 1024))
        .unwrap_or(0);
    let mut buf = Vec::with_capacity(initial_cap);
    while let Some(chunk) = resp.chunk().await.ok()? {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return None;
        }
        buf.extend_from_slice(&chunk);
    }
    Some(buf)
}

/// Streams a UTF-8 HTTP response body up to `max_bytes` cleanly.
pub(super) async fn read_bounded_text(resp: reqwest::Response, max_bytes: usize) -> Option<String> {
    let bytes = read_bounded_bytes(resp, max_bytes).await?;
    Some(
        String::from_utf8(bytes)
            .unwrap_or_else(|err| String::from_utf8_lossy(err.as_bytes()).into_owned()),
    )
}

async fn scan_single_provider_partition(
    source: PackageSourceKind,
    enabled: bool,
    online: bool,
    manual: bool,
    checked_hms: &str,
) -> altair_pm::ProviderScanPartition {
    use altair_pm::{
        BunProvider, CargoProvider, DotNetToolProvider, MsStoreProvider, NpmProvider, PipProvider,
        PipxProvider, PowerShellGalleryProvider, ProviderDiagnosticEntry, ProviderHealthState,
        ProviderScanPartition, UvToolProvider, VcpkgProvider,
    };

    if !enabled {
        return ProviderScanPartition {
            source,
            diagnostic: ProviderDiagnosticEntry {
                source,
                label: source.display_name().to_string(),
                inventory_state: ProviderHealthState::Disabled,
                update_state: ProviderHealthState::Disabled,
                inventory_count: 0,
                update_count: 0,
                error_summary: None,
                last_checked_hms: Some(checked_hms.to_string()),
                last_successful_scan_at: None,
            },
            installed: Vec::new(),
            updates: Vec::new(),
        };
    }

    match source {
        PackageSourceKind::Winget => {
            scan_with_provider(&WingetProvider::new(), source, online, true, checked_hms).await
        }
        PackageSourceKind::MsStore => {
            scan_with_provider(&MsStoreProvider::new(), source, online, true, checked_hms).await
        }
        PackageSourceKind::Scoop => {
            let p = ScoopProvider::new();
            let mut bucket_refresh_warning: Option<String> = None;
            if p.is_available().await && online {
                match ScoopProvider::refresh_buckets_if_stale(manual).await {
                    Ok(true) => {
                        tracing::info!(manual, "Refreshed Scoop buckets before update scan");
                    }
                    Ok(false) => {
                        tracing::debug!("Skipped Scoop bucket refresh (within 30-min TTL)");
                    }
                    Err(err) => {
                        let msg = format!(
                            "Scoop bucket refresh warning: {}",
                            altair_pm::concise_error(&err)
                        );
                        tracing::warn!(%msg, "Scoop bucket refresh failed; continuing with local manifests");
                        bucket_refresh_warning = Some(msg);
                    }
                }
            }
            let mut part = scan_with_provider(&p, source, online, false, checked_hms).await;
            if part.diagnostic.error_summary.is_none()
                && let Some(warn) = bucket_refresh_warning
            {
                part.diagnostic.error_summary = Some(warn);
            }
            part
        }
        PackageSourceKind::Chocolatey => {
            scan_with_provider(&ChocoProvider::new(), source, online, true, checked_hms).await
        }
        PackageSourceKind::Npm => {
            scan_with_provider(&NpmProvider::new(), source, online, true, checked_hms).await
        }
        PackageSourceKind::Pipx => {
            scan_with_provider(&PipxProvider::new(), source, online, true, checked_hms).await
        }
        PackageSourceKind::UvTool => {
            scan_with_provider(&UvToolProvider::new(), source, online, true, checked_hms).await
        }
        PackageSourceKind::DotNet => {
            scan_with_provider(
                &DotNetToolProvider::new(),
                source,
                online,
                true,
                checked_hms,
            )
            .await
        }
        PackageSourceKind::Cargo => {
            scan_with_provider(&CargoProvider::new(), source, online, true, checked_hms).await
        }
        PackageSourceKind::PowerShellGallery => {
            scan_with_provider(
                &PowerShellGalleryProvider::new(),
                source,
                online,
                true,
                checked_hms,
            )
            .await
        }
        PackageSourceKind::Bun => {
            scan_with_provider(&BunProvider::new(), source, online, true, checked_hms).await
        }
        PackageSourceKind::Pip => {
            scan_with_provider(&PipProvider::new(), source, online, true, checked_hms).await
        }
        PackageSourceKind::Vcpkg => {
            scan_with_provider(&VcpkgProvider::new(), source, online, false, checked_hms).await
        }
        _ => ProviderScanPartition {
            source,
            diagnostic: ProviderDiagnosticEntry {
                source,
                label: source.display_name().to_string(),
                inventory_state: ProviderHealthState::Disabled,
                update_state: ProviderHealthState::Disabled,
                inventory_count: 0,
                update_count: 0,
                error_summary: None,
                last_checked_hms: Some(checked_hms.to_string()),
                last_successful_scan_at: None,
            },
            installed: Vec::new(),
            updates: Vec::new(),
        },
    }
}

async fn scan_with_provider<P: PackageProvider>(
    provider: &P,
    source: PackageSourceKind,
    online: bool,
    updates_require_online: bool,
    checked_hms: &str,
) -> altair_pm::ProviderScanPartition {
    use altair_pm::{
        ProviderDiagnosticEntry, ProviderHealthState, ProviderScanPartition, concise_error,
    };

    if !provider.is_available().await {
        return ProviderScanPartition {
            source,
            diagnostic: ProviderDiagnosticEntry {
                source,
                label: source.display_name().to_string(),
                inventory_state: ProviderHealthState::Unavailable,
                update_state: ProviderHealthState::Unavailable,
                inventory_count: 0,
                update_count: 0,
                error_summary: Some(format!(
                    "{} CLI is not available on PATH",
                    source.display_name()
                )),
                last_checked_hms: Some(checked_hms.to_string()),
                last_successful_scan_at: None,
            },
            installed: Vec::new(),
            updates: Vec::new(),
        };
    }

    let mut err_msg: Option<String> = None;
    let (inv_state, installed) = match provider.list_installed().await {
        Ok(apps) => (ProviderHealthState::Ready, apps),
        Err(err) => {
            let msg = concise_error(&err);
            tracing::warn!(provider = %source.display_name(), error = %err, "provider inventory scan failed");
            err_msg = Some(msg);
            (ProviderHealthState::ScanFailed, Vec::new())
        }
    };

    let (upd_state, updates) = if updates_require_online && !online {
        (ProviderHealthState::OfflineSkipped, Vec::new())
    } else {
        match provider.list_updates().await {
            Ok(upds) => (ProviderHealthState::Ready, upds),
            Err(err) => {
                let msg = concise_error(&err);
                tracing::warn!(provider = %source.display_name(), error = %err, "provider update scan failed");
                if err_msg.is_none() {
                    err_msg = Some(msg);
                }
                (ProviderHealthState::ScanFailed, Vec::new())
            }
        }
    };

    ProviderScanPartition {
        source,
        diagnostic: ProviderDiagnosticEntry {
            source,
            label: source.display_name().to_string(),
            inventory_state: inv_state,
            update_state: upd_state,
            inventory_count: installed.len(),
            update_count: updates.len(),
            error_summary: err_msg,
            last_checked_hms: Some(checked_hms.to_string()),
            last_successful_scan_at: None,
        },
        installed,
        updates,
    }
}

pub(crate) fn failed_provider_partition(
    source: PackageSourceKind,
    checked_hms: &str,
    error_summary: String,
) -> altair_pm::ProviderScanPartition {
    altair_pm::ProviderScanPartition {
        source,
        diagnostic: altair_pm::ProviderDiagnosticEntry {
            source,
            label: source.display_name().to_string(),
            inventory_state: altair_pm::ProviderHealthState::ScanFailed,
            update_state: altair_pm::ProviderHealthState::ScanFailed,
            inventory_count: 0,
            update_count: 0,
            error_summary: Some(error_summary),
            last_checked_hms: Some(checked_hms.to_string()),
            last_successful_scan_at: None,
        },
        installed: Vec::new(),
        updates: Vec::new(),
    }
}

pub(crate) fn registry_diagnostic_entry(
    inventory_count: usize,
    checked_hms: &str,
    error_summary: Option<String>,
) -> altair_pm::ProviderDiagnosticEntry {
    let ok = error_summary.is_none();
    let state = if ok {
        altair_pm::ProviderHealthState::Ready
    } else {
        altair_pm::ProviderHealthState::ScanFailed
    };
    altair_pm::ProviderDiagnosticEntry {
        source: PackageSourceKind::Unknown,
        label: "Windows Registry (ARP)".to_string(),
        inventory_state: state,
        update_state: state,
        inventory_count,
        update_count: 0,
        error_summary,
        last_checked_hms: Some(checked_hms.to_string()),
        last_successful_scan_at: ok.then(|| checked_hms.to_string()),
    }
}

#[cfg(test)]
mod response_tests {
    use super::read_bounded_bytes;
    use std::io::{Read, Write};

    async fn read_body(declared: usize, limit: usize) -> Option<Vec<u8>> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 1024];
            let _ = socket.read(&mut request).unwrap();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {declared}\r\nConnection: close\r\n\r\nabc"
            )
            .unwrap();
        });
        let response = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("http://{addr}/"))
            .send()
            .await
            .unwrap();
        server.join().unwrap();
        read_bounded_bytes(response, limit).await
    }

    #[tokio::test]
    async fn reject_truncated_and_oversized_media() {
        assert_eq!(read_body(3, 3).await.as_deref(), Some(&b"abc"[..]));
        assert!(read_body(4, 4).await.is_none());
        assert!(read_body(3, 2).await.is_none());
    }
}
