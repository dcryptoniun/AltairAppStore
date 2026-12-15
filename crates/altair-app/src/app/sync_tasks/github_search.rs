use super::super::*;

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
        cx.notify();

        let slug_owned = slug.to_string();
        let repo_owned = repo.to_string();
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let res = altair_pm::fetch_latest_release(&http, &repo_owned).await;
            let sha = match &res {
                Ok(info) => {
                    if let Some(asset) = altair_pm::pick_windows_asset(info) {
                        altair_pm::resolve_release_asset_sha256(&http, info, asset).await
                    } else {
                        None
                    }
                }
                Err(_) => None,
            };
            let _ = tx.send((res, sha));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((res, sha)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_release = None;
                    if let Ok(info) = res {
                        app.state.release_notes.insert(slug_owned.clone(), info);
                    }
                    if let Some(pair) = sha {
                        app.state.release_sha256.insert(slug_owned, pair);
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
            let res =
                altair_pm::check_github_repo_update(&http, &repo_owned, &inst_ver_owned).await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.checking_github_repo = None;
                    apply_github_check_outcome(&mut app.state, &pkg_owned, &slug_owned, res);
                    app.state.sync_installed_flags();
                    app.sync_tray_status();
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Background check across all user-linked and Altair-installed GitHub repositories.
    pub fn check_custom_github_updates(&mut self, cx: &mut Context<Self>) {
        if !self.state.settings.enable_github_releases || !self.state.is_effective_online() {
            return;
        }

        let mut targets: Vec<(String, String, String, String)> = Vec::new();
        for inst in &self.state.installed {
            if inst.is_altair_app() {
                continue;
            }
            let eff_id = inst.effective_package_id().to_string();
            let repo_opt = self
                .state
                .settings
                .custom_github_repo_for(&eff_id)
                .or_else(|| self.state.settings.custom_github_repo_for(&inst.id))
                .or_else(|| {
                    inst.winget_id
                        .as_deref()
                        .and_then(|wid| self.state.settings.custom_github_repo_for(wid))
                })
                .map(str::to_string)
                .or_else(|| {
                    (inst.source == PackageSourceKind::GitHub
                        && !inst.id.starts_with("arp::")
                        && inst.id.contains('/'))
                    .then(|| inst.id.clone())
                });
            if let Some(repo) = repo_opt {
                let slug = inst
                    .catalog_slug
                    .clone()
                    .unwrap_or_else(|| crate::state::installed_synthetic_slug(inst));
                targets.push((eff_id, repo, inst.installed_version.clone(), slug));
            }
        }
        if targets.is_empty() {
            return;
        }

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let mut results = Vec::with_capacity(targets.len());
            for (pkg_key, repo, inst_ver, slug) in targets {
                let outcome = altair_pm::check_github_repo_update(&http, &repo, &inst_ver).await;
                let rate_limited = matches!(
                    &outcome,
                    Ok(altair_pm::GitHubCheckOutcome::RateLimited { .. })
                );
                results.push((pkg_key, slug, outcome));
                if rate_limited {
                    break;
                }
            }
            let _ = tx.send(results);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(results) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    for (pkg_key, slug, outcome) in results {
                        apply_github_check_outcome(&mut app.state, &pkg_key, &slug, outcome);
                    }
                    app.state.sync_installed_flags();
                    app.sync_tray_status();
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
        self.state.github_search_seq = self.state.github_search_seq.wrapping_add(1);
        let seq = self.state.github_search_seq;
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
            return;
        }

        self.state.searching_github = true;
        self.state.live_github_error = None;
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            if debounce_ms > 0 {
                tokio::time::sleep(Duration::from_millis(debounce_ms)).await;
            }
            let res = altair_pm::search_github_repositories(&http, &trimmed).await;
            let _ = tx.send((trimmed, res));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((searched_q, res)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    if app.state.github_search_seq != seq {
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
    match res {
        Ok(GitHubCheckOutcome::UpdateAvailable {
            latest_version,
            release,
            asset: _,
            sha256,
        }) => {
            state.github_repo_statuses.insert(
                pkg_key.to_string(),
                format!("Update available: v{latest_version}"),
            );
            state.release_notes.insert(slug.to_string(), release);
            if let Some(pair) = sha256 {
                state.release_sha256.insert(slug.to_string(), pair);
            }
            for inst in &mut state.installed {
                if inst.effective_package_id().eq_ignore_ascii_case(pkg_key)
                    || inst.id.eq_ignore_ascii_case(pkg_key)
                {
                    let is_gh_tracked = matches!(
                        inst.source,
                        PackageSourceKind::Unknown | PackageSourceKind::GitHub
                    );
                    if inst.available_version.is_none() || is_gh_tracked {
                        inst.available_version = Some(latest_version.clone());
                    }
                    let app_name = inst.name.clone();
                    let cur_ver = inst.installed_version.clone();
                    if !state.updates.iter().any(|u| {
                        u.source == PackageSourceKind::GitHub
                            && u.package_id.eq_ignore_ascii_case(pkg_key)
                    }) && is_gh_tracked
                    {
                        state.updates.push(altair_pm::PackageUpdateInfo {
                            package_id: pkg_key.to_string(),
                            name: app_name,
                            current_version: cur_ver,
                            available_version: latest_version.clone(),
                            source: PackageSourceKind::GitHub,
                        });
                    }
                }
            }
        }
        Ok(GitHubCheckOutcome::UpToDate {
            current_version,
            latest_version,
            release,
        }) => {
            state.github_repo_statuses.insert(
                pkg_key.to_string(),
                format!("Up to date (local v{current_version} vs latest v{latest_version})"),
            );
            state.release_notes.insert(slug.to_string(), release);
        }
        Ok(GitHubCheckOutcome::UnknownInstalledVersion {
            latest_version,
            release,
            asset,
        }) => {
            let asset_note = asset
                .map(|a| format!(" • Asset: {}", a.name))
                .unwrap_or_else(|| " • No Windows x64 asset".to_string());
            state.github_repo_statuses.insert(
                pkg_key.to_string(),
                format!("Latest release v{latest_version} (local version unknown){asset_note}"),
            );
            state.release_notes.insert(slug.to_string(), release);
        }
        Ok(GitHubCheckOutcome::PrereleaseOnly {
            latest_tag,
            release,
        }) => {
            state.github_repo_statuses.insert(
                pkg_key.to_string(),
                format!("Only pre-releases published (latest tag {latest_tag})"),
            );
            state.release_notes.insert(slug.to_string(), release);
        }
        Ok(GitHubCheckOutcome::NoReleasesPublished) => {
            state.github_repo_statuses.insert(
                pkg_key.to_string(),
                "Repository has no published GitHub Releases yet".to_string(),
            );
        }
        Ok(GitHubCheckOutcome::RepoNotFound) => {
            state.github_repo_statuses.insert(
                pkg_key.to_string(),
                "Repository not found or private (HTTP 404)".to_string(),
            );
        }
        Ok(GitHubCheckOutcome::RateLimited { reset_hint }) => {
            let hint = reset_hint.unwrap_or_else(|| "try again later".to_string());
            state.github_repo_statuses.insert(
                pkg_key.to_string(),
                format!("GitHub API rate limit reached ({hint})"),
            );
        }
        Ok(GitHubCheckOutcome::NoCompatibleWindowsAsset {
            latest_version,
            release,
        }) => {
            state.github_repo_statuses.insert(
                pkg_key.to_string(),
                format!("Release v{latest_version} has no compatible Windows x64 asset"),
            );
            state.release_notes.insert(slug.to_string(), release);
        }
        Err(err) => {
            state
                .github_repo_statuses
                .insert(pkg_key.to_string(), format!("Check failed: {err}"));
        }
    }
}
