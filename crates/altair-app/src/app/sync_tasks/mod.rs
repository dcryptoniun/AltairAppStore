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
        cx.notify();

        let rt = self.state.runtime.clone();
        let curated = self.state.curated_apps.clone();
        let settings_snapshot = self.state.settings.clone();
        let use_winget = settings_snapshot.enable_winget;
        let use_scoop = settings_snapshot.enable_scoop;
        let use_choco = settings_snapshot.enable_chocolatey;
        let online = self.state.is_effective_online();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            use altair_pm::{
                InventoryScanReport, ProviderDiagnosticEntry, ProviderHealthState, concise_error,
            };
            let checked_hms = Local::now().format("%H:%M:%S").to_string();
            let mut extra_installed = Vec::new();
            let mut all_upds = Vec::new();
            let mut provider_entries = Vec::new();

            if !use_winget {
                provider_entries.push(ProviderDiagnosticEntry {
                    source: PackageSourceKind::Winget,
                    label: "WinGet".to_string(),
                    inventory_state: ProviderHealthState::Disabled,
                    update_state: ProviderHealthState::Disabled,
                    inventory_count: 0,
                    update_count: 0,
                    error_summary: None,
                    last_checked_hms: Some(checked_hms.clone()),
                });
            } else {
                let wg = WingetProvider::new();
                if !wg.is_available().await {
                    provider_entries.push(ProviderDiagnosticEntry {
                        source: PackageSourceKind::Winget,
                        label: "WinGet".to_string(),
                        inventory_state: ProviderHealthState::Unavailable,
                        update_state: ProviderHealthState::Unavailable,
                        inventory_count: 0,
                        update_count: 0,
                        error_summary: Some("winget executable did not respond".to_string()),
                        last_checked_hms: Some(checked_hms.clone()),
                    });
                } else {
                    let mut wg_err: Option<String> = None;
                    let (inv_state, inv_count) = match wg.list_installed().await {
                        Ok(apps) => {
                            let c = apps.len();
                            extra_installed.extend(apps);
                            (ProviderHealthState::Ready, c)
                        }
                        Err(err) => {
                            let msg = concise_error(&err);
                            tracing::warn!(error = %err, "winget list failed during inventory refresh");
                            wg_err = Some(msg);
                            (ProviderHealthState::ScanFailed, 0)
                        }
                    };
                    let (upd_state, upd_count) = if !online {
                        (ProviderHealthState::OfflineSkipped, 0)
                    } else {
                        match wg.list_updates().await {
                            Ok(upds) => {
                                let c = upds.len();
                                all_upds.extend(upds);
                                (ProviderHealthState::Ready, c)
                            }
                            Err(err) => {
                                let msg = concise_error(&err);
                                tracing::warn!(error = %err, "winget upgrade failed during inventory refresh");
                                if wg_err.is_none() {
                                    wg_err = Some(msg);
                                }
                                (ProviderHealthState::ScanFailed, 0)
                            }
                        }
                    };
                    provider_entries.push(ProviderDiagnosticEntry {
                        source: PackageSourceKind::Winget,
                        label: "WinGet".to_string(),
                        inventory_state: inv_state,
                        update_state: upd_state,
                        inventory_count: inv_count,
                        update_count: upd_count,
                        error_summary: wg_err,
                        last_checked_hms: Some(checked_hms.clone()),
                    });
                }
            }

            if !use_scoop {
                provider_entries.push(ProviderDiagnosticEntry {
                    source: PackageSourceKind::Scoop,
                    label: "Scoop".to_string(),
                    inventory_state: ProviderHealthState::Disabled,
                    update_state: ProviderHealthState::Disabled,
                    inventory_count: 0,
                    update_count: 0,
                    error_summary: None,
                    last_checked_hms: Some(checked_hms.clone()),
                });
            } else {
                let scoop = ScoopProvider::new();
                if !scoop.is_available().await {
                    provider_entries.push(ProviderDiagnosticEntry {
                        source: PackageSourceKind::Scoop,
                        label: "Scoop".to_string(),
                        inventory_state: ProviderHealthState::Unavailable,
                        update_state: ProviderHealthState::Unavailable,
                        inventory_count: 0,
                        update_count: 0,
                        error_summary: None,
                        last_checked_hms: Some(checked_hms.clone()),
                    });
                } else {
                    if manual && online {
                        let _ = ScoopProvider::refresh_buckets().await;
                    }
                    let mut scoop_err: Option<String> = None;
                    let (inv_state, inv_count) = match scoop.list_installed().await {
                        Ok(apps) => {
                            let c = apps.len();
                            extra_installed.extend(apps);
                            (ProviderHealthState::Ready, c)
                        }
                        Err(err) => {
                            let msg = concise_error(&err);
                            tracing::warn!(error = %err, "scoop list failed during inventory refresh");
                            scoop_err = Some(msg);
                            (ProviderHealthState::ScanFailed, 0)
                        }
                    };
                    let (upd_state, upd_count) = match scoop.list_updates().await {
                        Ok(upds) => {
                            let c = upds.len();
                            all_upds.extend(upds);
                            (ProviderHealthState::Ready, c)
                        }
                        Err(err) => {
                            let msg = concise_error(&err);
                            tracing::warn!(error = %err, "scoop updates check failed during inventory refresh");
                            if scoop_err.is_none() {
                                scoop_err = Some(msg);
                            }
                            (ProviderHealthState::ScanFailed, 0)
                        }
                    };
                    provider_entries.push(ProviderDiagnosticEntry {
                        source: PackageSourceKind::Scoop,
                        label: "Scoop".to_string(),
                        inventory_state: inv_state,
                        update_state: upd_state,
                        inventory_count: inv_count,
                        update_count: upd_count,
                        error_summary: scoop_err,
                        last_checked_hms: Some(checked_hms.clone()),
                    });
                }
            }

            if !use_choco {
                provider_entries.push(ProviderDiagnosticEntry {
                    source: PackageSourceKind::Chocolatey,
                    label: "Chocolatey".to_string(),
                    inventory_state: ProviderHealthState::Disabled,
                    update_state: ProviderHealthState::Disabled,
                    inventory_count: 0,
                    update_count: 0,
                    error_summary: None,
                    last_checked_hms: Some(checked_hms.clone()),
                });
            } else {
                let choco = ChocoProvider::new();
                if !choco.is_available().await {
                    provider_entries.push(ProviderDiagnosticEntry {
                        source: PackageSourceKind::Chocolatey,
                        label: "Chocolatey".to_string(),
                        inventory_state: ProviderHealthState::Unavailable,
                        update_state: ProviderHealthState::Unavailable,
                        inventory_count: 0,
                        update_count: 0,
                        error_summary: None,
                        last_checked_hms: Some(checked_hms.clone()),
                    });
                } else {
                    let mut choco_err: Option<String> = None;
                    let (inv_state, inv_count) = match choco.list_installed().await {
                        Ok(apps) => {
                            let c = apps.len();
                            extra_installed.extend(apps);
                            (ProviderHealthState::Ready, c)
                        }
                        Err(err) => {
                            let msg = concise_error(&err);
                            tracing::warn!(error = %err, "choco list failed during inventory refresh");
                            choco_err = Some(msg);
                            (ProviderHealthState::ScanFailed, 0)
                        }
                    };
                    let (upd_state, upd_count) = if !online {
                        (ProviderHealthState::OfflineSkipped, 0)
                    } else {
                        match choco.list_updates().await {
                            Ok(upds) => {
                                let c = upds.len();
                                all_upds.extend(upds);
                                (ProviderHealthState::Ready, c)
                            }
                            Err(err) => {
                                let msg = concise_error(&err);
                                tracing::warn!(error = %err, "choco outdated failed during inventory refresh");
                                if choco_err.is_none() {
                                    choco_err = Some(msg);
                                }
                                (ProviderHealthState::ScanFailed, 0)
                            }
                        }
                    };
                    provider_entries.push(ProviderDiagnosticEntry {
                        source: PackageSourceKind::Chocolatey,
                        label: "Chocolatey".to_string(),
                        inventory_state: inv_state,
                        update_state: upd_state,
                        inventory_count: inv_count,
                        update_count: upd_count,
                        error_summary: choco_err,
                        last_checked_hms: Some(checked_hms.clone()),
                    });
                }
            }

            let (reg, reg_hints, portable_gh, guards, procs) = tokio::task::spawn_blocking(move || {
                (
                    altair_pm::scan_registry_installed_apps(),
                    altair_pm::scan_registry_github_hints(),
                    altair_pm::scan_portable_github_apps(),
                    altair_pm::evaluate_guards(&settings_snapshot),
                    altair_pm::running_process_names(),
                )
            })
            .await
            .unwrap_or_default();
            extra_installed.extend(portable_gh);
            provider_entries.push(ProviderDiagnosticEntry {
                source: PackageSourceKind::Unknown,
                label: "Windows Registry (ARP)".to_string(),
                inventory_state: ProviderHealthState::Ready,
                update_state: ProviderHealthState::Ready,
                inventory_count: reg.len(),
                update_count: 0,
                error_summary: None,
                last_checked_hms: Some(checked_hms),
            });
            let scan_report = InventoryScanReport {
                providers: provider_entries,
            };
            let merged = altair_pm::merge_installed_inventory(
                extra_installed,
                all_upds.clone(),
                reg,
                &curated,
            );
            let _ = tx.send((merged, reg_hints, all_upds, guards, procs, scan_report));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((merged, reg_hints, wg_upds, guards, procs, scan_report)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.installed = merged;
                    app.state.registry_github_hints = reg_hints;
                    app.state.updates = wg_upds;
                    app.state.scan_report = scan_report;
                    app.state.guard_status = guards;
                    app.state.running_processes = procs;
                    app.state.discover_refresh_seed =
                        app.state.discover_refresh_seed.wrapping_add(1).max(1);
                    app.state.sync_installed_flags();
                    app.state.scanning_inventory = false;
                    app.state.last_refresh_at = Some(Local::now().format("%H:%M:%S").to_string());
                    app.state.last_auto_check_at = Some(Utc::now());
                    let upd_count = app.state.actionable_updates().len();
                    app.sync_tray_status();
                    if app.state.settings.enable_github_releases && app.state.is_effective_online()
                    {
                        app.check_custom_github_updates(cx);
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
                    if let Some(pending_manual) = app.state.pending_inventory_refresh.take() {
                        app.refresh_installed_inventory_with_options(pending_manual, false, cx);
                    }
                    cx.notify();
                });
            } else {
                let _ = this.update(cx, |app, cx| {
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
        .map(|l| l.min(max_bytes))
        .unwrap_or(0);
    let mut buf = Vec::with_capacity(initial_cap);
    while let Ok(Some(chunk)) = resp.chunk().await {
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
    Some(String::from_utf8_lossy(&bytes).into_owned())
}
