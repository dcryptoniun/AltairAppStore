use super::super::*;

// The UI owns the only strong reference. Superseded timers and responses
// must not keep an old generation alive.
fn begin_search(generation: &mut std::sync::Arc<()>) -> std::sync::Weak<()> {
    *generation = std::sync::Arc::default();
    std::sync::Arc::downgrade(generation)
}

fn format_release_notes_error(err: &anyhow::Error) -> String {
    let raw = format!("{err}");
    let lower = raw.to_ascii_lowercase();
    if lower.contains("403") && lower.contains("rate") {
        "GitHub API rate limit reached. Try again later or add a GitHub token in Settings."
            .to_string()
    } else if lower.contains("404") || lower.contains("not found") {
        "No published GitHub release was found for this repository.".to_string()
    } else if lower.contains("timeout") || lower.contains("timed out") {
        "Request to GitHub Releases timed out. Please retry.".to_string()
    } else if lower.contains("dns") || lower.contains("connect") || lower.contains("network") {
        "Could not reach GitHub Releases. Check your connection and retry.".to_string()
    } else {
        format!("Could not load release notes: {raw}")
    }
}

impl AltairApp {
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
        self.state.release_notes_errors.remove(slug);
        cx.notify();

        let slug_owned = slug.to_string();
        let repo_owned = repo.to_string();
        let asset_hints = self
            .state
            .resolve_catalog_app(slug)
            .and_then(|app| app.sources.github_asset_hints());
        let matching_installed: Vec<(String, String, String)> = self
            .state
            .installed
            .iter()
            .filter(|inst| {
                !inst.is_altair_app()
                    && !inst.source.is_dev_tool()
                    && (inst.catalog_slug.as_deref() == Some(slug)
                        || self
                            .state
                            .custom_or_catalog_github_repo(inst)
                            .as_deref()
                            .is_some_and(|r| r.eq_ignore_ascii_case(repo)))
            })
            .map(|inst| {
                (
                    inst.effective_package_id().to_string(),
                    inst.installed_version.clone(),
                    inst.catalog_slug
                        .clone()
                        .unwrap_or_else(|| slug_owned.clone()),
                )
            })
            .collect();

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let res = altair_pm::fetch_latest_release(&http, &repo_owned).await;
            let mut sha = None;
            let mut outcomes = Vec::new();
            if let Ok(info) = &res {
                if let Some(asset) = altair_pm::pick_windows_asset_with_hints(
                    info,
                    altair_core::TargetArch::Auto,
                    false,
                    asset_hints.as_ref(),
                ) {
                    sha = altair_pm::resolve_release_asset_sha256(&http, info, asset).await;
                }
                for (pkg_key, inst_ver, inst_slug) in matching_installed {
                    let eval = altair_pm::evaluate_github_release_for_installed(
                        &http,
                        info,
                        &inst_ver,
                        asset_hints.as_ref(),
                    )
                    .await;
                    outcomes.push((pkg_key, inst_slug, eval));
                }
            }
            let _ = tx.send((res, sha, outcomes));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((res, sha, outcomes)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_release = None;
                    match res {
                        Ok(info) => {
                            app.state.release_notes_errors.remove(&slug_owned);
                            app.state.release_notes.insert(slug_owned.clone(), info);
                        }
                        Err(err) => {
                            app.state
                                .release_notes_errors
                                .insert(slug_owned.clone(), format_release_notes_error(&err));
                        }
                    }
                    if let Some(pair) = sha {
                        app.state.release_sha256.insert(slug_owned, pair);
                    }
                    let had_outcomes = !outcomes.is_empty();
                    for (pkg_key, inst_slug, outcome) in outcomes {
                        apply_github_check_outcome(&mut app.state, &pkg_key, &inst_slug, outcome);
                    }
                    app.state.refresh_github_rate_limit_info();
                    if had_outcomes {
                        app.state.sync_installed_flags();
                        app.sync_tray_status();
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Queries the live `winget` CLI catalog asynchronously with debouncing for arbitrary apps.
    pub fn trigger_live_winget_search(
        &mut self,
        query: &str,
        debounce_ms: u64,
        cx: &mut Context<Self>,
    ) {
        let current = begin_search(&mut self.state.live_search_generation);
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
            self.state.searching_winget = false;
            self.state.refresh_browse_results();
            cx.notify();
            return;
        }

        self.state.searching_winget = true;
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        let pending = current.clone();
        rt.spawn(async move {
            if debounce_ms > 0 {
                tokio::time::sleep(Duration::from_millis(debounce_ms)).await;
            }
            if pending.upgrade().is_none() {
                return;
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
                    if current.upgrade().is_none() {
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

    /// Checks a single custom/linked GitHub repo against `installed_version`, handling all error
    /// states cleanly (`disabled`, `offline`, `404`, `rate-limited`, `no-releases`, `no-asset`).
    pub fn check_single_github_repo_update(
        &mut self,
        pkg_key: &str,
        repo: &str,
        installed_version: &str,
        app_slug: &str,
        cx: &mut Context<Self>,
    ) {
        if !self.state.settings.enable_github_releases {
            self.state.github_repo_statuses.insert(
                pkg_key.to_string(),
                "GitHub Releases disabled in Settings".to_string(),
            );
            cx.notify();
            return;
        }
        if !self.state.is_effective_online() {
            self.state.github_repo_statuses.insert(
                pkg_key.to_string(),
                "Offline — connect to internet to check GitHub Releases".to_string(),
            );
            cx.notify();
            return;
        }

        let pkg_owned = pkg_key.to_string();
        let repo_owned = repo.to_string();
        let inst_ver_owned = installed_version.to_string();
        let slug_owned = app_slug.to_string();
        self.state.checking_github_repo = Some(pkg_owned.clone());
        cx.notify();

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let cfg =
                altair_pm::GitHubClientConfig::from_saved_credentials().with_bypass_cache(true);
            let res = altair_pm::check_github_repo_update_with_config(
                &http,
                &repo_owned,
                &inst_ver_owned,
                &cfg,
            )
            .await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.checking_github_repo = None;
                    apply_github_check_outcome(&mut app.state, &pkg_owned, &slug_owned, res);
                    app.state.refresh_github_rate_limit_info();
                    app.state.sync_installed_flags();
                    app.sync_tray_status();
                    if app.state.settings.is_auto_update_enabled() {
                        app.maybe_apply_auto_update_policy(cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Probes GitHub `GET /rate_limit` (0 quota cost) to verify saved PAT credentials and
    /// immediately synchronize API quota remaining counters in UI/Settings/Updates.
    pub fn probe_github_rate_limit(&mut self, notify_result: bool, cx: &mut Context<Self>) {
        if !self.state.is_effective_online() {
            self.state.refresh_github_rate_limit_info();
            cx.notify();
            return;
        }
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let cfg = altair_pm::GitHubClientConfig::from_saved_credentials();
            let has_token = cfg.token.as_deref().is_some_and(|t| !t.trim().is_empty());
            let res = altair_pm::probe_github_rate_limit_with_config(&http, &cfg).await;
            let _ = tx.send((has_token, res));
        });
        cx.spawn(async move |this, cx| {
            if let Ok((has_token, res)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.refresh_github_rate_limit_info();
                    match res {
                        Ok(st) => {
                            if notify_result
                                && has_token
                                && st.authenticated
                                && let (Some(rem), Some(lim)) = (st.remaining, st.limit)
                            {
                                app.push_toast(
                                    None,
                                    format!(
                                        "GitHub token verified ({rem}/{lim} API requests available)."
                                    ),
                                    Some(ToastLevel::Success),
                                    cx,
                                );
                                app.check_custom_github_updates_with_options(true, cx);
                            } else if notify_result && has_token && !st.authenticated {
                                app.push_toast(
                                    Some("GitHub Token Warning"),
                                    "GitHub returned an unauthenticated 60/hr quota — check your token permissions.",
                                    Some(ToastLevel::Warning),
                                    cx,
                                );
                            }
                        }
                        Err(err) => {
                            if has_token {
                                app.log_audit(
                                    AuditCategory::System,
                                    AuditLevel::Warning,
                                    "GitHub Token Check Failed",
                                    None,
                                    &err.to_string(),
                                );
                                if notify_result {
                                    app.push_toast(
                                        Some("GitHub Token Rejected"),
                                        format!("Could not authenticate with GitHub: {err}"),
                                        Some(ToastLevel::Error),
                                        cx,
                                    );
                                }
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Checks all linked GitHub repositories, optionally bypassing the ETag TTL cache on manual refresh.
    pub fn check_custom_github_updates_with_options(
        &mut self,
        force_refresh: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.state.settings.enable_github_releases || !self.state.is_effective_online() {
            return;
        }
        let targets = altair_pm::collect_github_check_targets_with_catalog(
            &self.state.installed,
            &self.state.settings,
            &self.state.curated_apps,
        );
        if targets.is_empty() {
            self.probe_github_rate_limit(false, cx);
            return;
        }
        self.state.checking_all_github_repos = true;
        cx.notify();

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            use std::sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            };
            let cfg = Arc::new(
                altair_pm::GitHubClientConfig::from_saved_credentials()
                    .with_bypass_cache(force_refresh),
            );
            let sem = Arc::new(tokio::sync::Semaphore::new(4));
            let rate_limited = Arc::new(AtomicBool::new(false));
            let mut handles = Vec::with_capacity(targets.len());

            for t in targets {
                let permit_sem = sem.clone();
                let rl_flag = rate_limited.clone();
                let client = http.clone();
                let cfg_ref = cfg.clone();
                handles.push(tokio::spawn(async move {
                    let _permit = permit_sem.acquire_owned().await.ok()?;
                    if rl_flag.load(Ordering::Relaxed) {
                        return Some((
                            t.pkg_key,
                            t.catalog_slug,
                            Ok(altair_pm::GitHubCheckOutcome::RateLimited { reset_hint: None }),
                        ));
                    }
                    let outcome = altair_pm::check_github_repo_update_with_options(
                        &client,
                        &t.repo,
                        &t.installed_version,
                        t.asset_hints.as_ref(),
                        &cfg_ref,
                    )
                    .await;
                    if matches!(
                        &outcome,
                        Ok(altair_pm::GitHubCheckOutcome::RateLimited { .. })
                    ) {
                        rl_flag.store(true, Ordering::Relaxed);
                    }
                    Some((t.pkg_key, t.catalog_slug, outcome))
                }));
            }

            let mut results = Vec::new();
            for h in handles {
                if let Ok(Some(item)) = h.await {
                    results.push(item);
                }
            }
            let _ = tx.send(results);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(results) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.checking_all_github_repos = false;
                    for (pkg_key, slug, outcome) in results {
                        apply_github_check_outcome(&mut app.state, &pkg_key, &slug, outcome);
                    }
                    app.state.refresh_github_rate_limit_info();
                    app.state.sync_installed_flags();
                    app.sync_tray_status();
                    if app.state.settings.is_auto_update_enabled() {
                        app.maybe_apply_auto_update_policy(cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Queries live npm or NuGet (.NET Tool) registry APIs asynchronously for Browse discovery.
    pub fn trigger_dev_tool_search(
        &mut self,
        source: PackageSourceKind,
        query: &str,
        debounce_ms: u64,
        cx: &mut Context<Self>,
    ) {
        let current = begin_search(&mut self.state.dev_tool_search_generation);
        let trimmed = query.trim().to_string();

        if !matches!(
            source,
            PackageSourceKind::MsStore
                | PackageSourceKind::Npm
                | PackageSourceKind::DotNet
                | PackageSourceKind::Cargo
                | PackageSourceKind::PowerShellGallery
                | PackageSourceKind::Bun
                | PackageSourceKind::Vcpkg
        ) || !self.state.settings.is_source_enabled(source)
            || !self.state.is_effective_online()
            || trimmed.len() < 2
        {
            self.state.searching_dev_tools = false;
            if trimmed.len() < 2 {
                self.state.live_dev_tool_query.clear();
                self.state.live_dev_tool_results.clear();
                self.state.live_dev_tool_error = None;
            }
            self.state.refresh_browse_results();
            return;
        }

        self.state.searching_dev_tools = true;
        self.state.live_dev_tool_error = None;
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        let pending = current.clone();
        rt.spawn(async move {
            if debounce_ms > 0 {
                tokio::time::sleep(Duration::from_millis(debounce_ms)).await;
            }
            if pending.upgrade().is_none() {
                return;
            }
            let res: anyhow::Result<Vec<CatalogApp>> = match source {
                PackageSourceKind::MsStore => altair_pm::MsStoreProvider::new()
                    .search_packages(&trimmed, 30)
                    .await
                    .map(|hits| {
                        hits.into_iter()
                            .map(crate::state::msstore_hit_to_catalog_app)
                            .collect()
                    }),
                PackageSourceKind::Npm => {
                    altair_pm::providers::npm::search_npm_packages(&http, &trimmed)
                        .await
                        .map(|hits| {
                            hits.into_iter()
                                .map(crate::state::npm_hit_to_catalog_app)
                                .collect()
                        })
                }
                PackageSourceKind::DotNet => {
                    altair_pm::providers::dotnet::search_dotnet_tools(&http, &trimmed)
                        .await
                        .map(|hits| {
                            hits.into_iter()
                                .map(crate::state::dotnet_hit_to_catalog_app)
                                .collect()
                        })
                }
                PackageSourceKind::Cargo => altair_pm::search_cargo_crates(&http, &trimmed)
                    .await
                    .map(|hits| {
                        hits.into_iter()
                            .map(crate::state::cargo_hit_to_catalog_app)
                            .collect()
                    }),
                PackageSourceKind::PowerShellGallery => {
                    altair_pm::search_psgallery_modules(&trimmed)
                        .await
                        .map(|hits| {
                            hits.into_iter()
                                .map(crate::state::psgallery_hit_to_catalog_app)
                                .collect()
                        })
                }
                PackageSourceKind::Bun => {
                    altair_pm::providers::npm::search_npm_packages(&http, &trimmed)
                        .await
                        .map(|hits| {
                            hits.into_iter()
                                .map(crate::state::bun_hit_to_catalog_app)
                                .collect()
                        })
                }
                PackageSourceKind::Vcpkg => altair_pm::VcpkgProvider::new()
                    .search_ports(&trimmed)
                    .await
                    .map(|hits| {
                        hits.into_iter()
                            .map(crate::state::vcpkg_hit_to_catalog_app)
                            .collect()
                    }),
                _ => Ok(Vec::new()),
            };
            let _ = tx.send((trimmed, res));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((searched_q, res)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    if current.upgrade().is_none() {
                        return;
                    }
                    app.state.searching_dev_tools = false;
                    match res {
                        Ok(hits) => {
                            app.state.live_dev_tool_query = searched_q;
                            app.state.live_dev_tool_error = None;
                            app.state.live_dev_tool_results = hits;
                        }
                        Err(err) => {
                            app.state.live_dev_tool_error = Some(err.to_string());
                        }
                    }
                    app.state.refresh_browse_results();
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Queries GitHub Repositories via HTTPS REST API (works without `git.exe`).
    pub fn trigger_live_github_search(
        &mut self,
        query: &str,
        debounce_ms: u64,
        cx: &mut Context<Self>,
    ) {
        let current = begin_search(&mut self.state.github_search_generation);
        let trimmed = query.trim().to_string();

        if !self.state.settings.enable_github_releases {
            self.state.searching_github = false;
            self.state.live_github_results.clear();
            self.state.live_github_error =
                Some("GitHub Releases source is currently disabled in Settings.".to_string());
            self.state.refresh_browse_results();
            return;
        }
        if !self.state.is_effective_online() {
            self.state.searching_github = false;
            self.state.live_github_error = Some(
                "Offline — internet connection required for GitHub repository search.".to_string(),
            );
            return;
        }
        if trimmed.len() < 2 {
            self.state.searching_github = false;
            self.state.live_github_query.clear();
            self.state.live_github_results.clear();
            self.state.live_github_error = None;
            self.state.refresh_browse_results();
            return;
        }
        if self.state.live_github_query.eq_ignore_ascii_case(&trimmed)
            && !self.state.live_github_results.is_empty()
        {
            self.state.searching_github = false;
            self.state.live_github_error = None;
            self.state.refresh_browse_results();
            cx.notify();
            return;
        }

        self.state.searching_github = true;
        self.state.live_github_error = None;
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        let pending = current.clone();
        rt.spawn(async move {
            if debounce_ms > 0 {
                tokio::time::sleep(Duration::from_millis(debounce_ms)).await;
            }
            if pending.upgrade().is_none() {
                return;
            }
            let res = altair_pm::search_github_repositories(&http, &trimmed).await;
            let _ = tx.send((trimmed, res));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((searched_q, res)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    if current.upgrade().is_none() {
                        return;
                    }
                    app.state.searching_github = false;
                    match res {
                        Ok(hits) => {
                            app.state.live_github_query = searched_q;
                            app.state.live_github_error = None;
                            app.state.live_github_results = hits
                                .into_iter()
                                .map(crate::state::github_hit_to_catalog_app)
                                .collect();
                        }
                        Err(err) => {
                            app.state.live_github_error = Some(err.to_string());
                        }
                    }
                    app.state.refresh_browse_results();
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn apply_github_check_outcome(
    state: &mut crate::state::AltairState,
    pkg_key: &str,
    slug: &str,
    res: anyhow::Result<altair_pm::GitHubCheckOutcome>,
) {
    use altair_pm::GitHubCheckOutcome;
    match &res {
        Ok(GitHubCheckOutcome::UpdateAvailable {
            release, sha256, ..
        }) => {
            state
                .release_notes
                .insert(slug.to_string(), release.clone());
            if let Some(pair) = sha256 {
                state.release_sha256.insert(slug.to_string(), pair.clone());
            }
        }
        Ok(
            GitHubCheckOutcome::UpToDate { release, .. }
            | GitHubCheckOutcome::UnknownInstalledVersion { release, .. }
            | GitHubCheckOutcome::PrereleaseOnly { release, .. }
            | GitHubCheckOutcome::NoCompatibleWindowsAsset { release, .. },
        ) => {
            state
                .release_notes
                .insert(slug.to_string(), release.clone());
        }
        _ => {}
    }

    let status_msg = altair_pm::apply_github_outcome_to_state(
        &mut state.installed,
        &mut state.updates,
        &state.settings,
        pkg_key,
        &res,
    );
    state
        .github_repo_statuses
        .insert(pkg_key.to_string(), status_msg);
}

#[cfg(test)]
mod tests {
    use super::begin_search;
    #[test]
    fn superseded_searches_expire_before_dispatch_and_on_response() {
        let mut generation = std::sync::Arc::default();
        let first = begin_search(&mut generation);
        let response = first.clone();
        let second = begin_search(&mut generation);
        assert!(first.upgrade().is_none());
        assert!(response.upgrade().is_none());
        assert!(second.upgrade().is_some());
        drop(generation);
        assert!(second.upgrade().is_none());
    }
}
