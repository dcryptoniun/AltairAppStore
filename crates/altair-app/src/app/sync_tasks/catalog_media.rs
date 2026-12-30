use super::super::*;
use super::{read_bounded_bytes, read_bounded_text};

const MAX_ICON_PREFETCH_PER_PASS: usize = 120;

enum IconPrefetchEvent {
    Cached(String, std::path::PathBuf),
    Failed(String),
}

/// Builds deduplicated icon candidate URLs in priority order:
/// catalog icon URL -> GitHub owner avatar -> homepage favicon.
pub(crate) fn build_icon_candidate_urls(
    app: &CatalogApp,
    discovered_repo: Option<&str>,
) -> Vec<String> {
    let mut urls: Vec<String> = Vec::with_capacity(3);
    let mut push_unique = |candidate: String| {
        if !urls.iter().any(|u| u == &candidate) {
            urls.push(candidate);
        }
    };
    if let Some(url) = app
        .media
        .icon
        .as_deref()
        .map(str::trim)
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
    {
        push_unique(url.to_string());
    }
    let repo_candidate = app
        .sources
        .github_repo
        .clone()
        .or_else(|| discovered_repo.map(str::to_string))
        .or_else(|| altair_pm::extract_github_owner_repo(&app.homepage));
    if let Some(owner) = repo_candidate
        .as_deref()
        .and_then(|repo| repo.split('/').next())
        .filter(|o| !o.is_empty())
    {
        push_unique(format!("https://github.com/{owner}.png?size=128"));
    }
    if let Some(host) = reqwest::Url::parse(&app.homepage)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
    {
        push_unique(format!(
            "https://www.google.com/s2/favicons?domain={host}&sz=128"
        ));
    }
    urls
}

impl AltairApp {
    pub fn sync_official_catalog(&mut self, cx: &mut Context<Self>) {
        self.sync_catalog_from_url(
            altair_catalog::DEFAULT_CATALOG_MANIFEST_URL.to_string(),
            false,
            self.state.settings.catalog_manifest_url.is_some(),
            cx,
        );
    }

    pub fn apply_custom_catalog_url(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let custom_url = self.catalog_url_input.read(cx).value().trim().to_string();
        if custom_url.is_empty() {
            self.push_toast(
                Some("Custom Catalog URL"),
                "Enter an https://.../manifest.json custom catalog URL, or use the Official Altair Catalog.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        self.state.settings.catalog_manifest_url = Some(custom_url.clone());
        self.state.save_settings();
        self.audit_setting_change("Custom Catalog URL", &custom_url);
        self.sync_catalog_from_url(custom_url, false, true, cx);
    }

    pub fn clear_custom_catalog_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.catalog_url_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.state.settings.catalog_manifest_url = None;
        self.state.settings.synced_catalog_version = None;
        self.state.save_settings();
        self.audit_setting_change("Custom Catalog URL", "Cleared (Official Fallback)");
        if self.state.settings.use_official_catalog && self.state.is_effective_online() {
            self.sync_official_catalog(cx);
        } else {
            self.push_toast(
                Some("Custom Catalog Cleared"),
                "Custom catalog URL removed.",
                Some(ToastLevel::Info),
                cx,
            );
            cx.notify();
        }
    }

    pub fn sync_remote_catalog_with_mode(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let custom_url = self.catalog_url_input.read(cx).value().trim().to_string();
        self.state.settings.catalog_manifest_url =
            (!custom_url.is_empty()).then_some(custom_url.clone());
        if !quiet {
            self.state.save_settings();
        }

        let feed_url = if !custom_url.is_empty() {
            custom_url
        } else if self.state.settings.use_official_catalog {
            altair_catalog::DEFAULT_CATALOG_MANIFEST_URL.to_string()
        } else {
            if !quiet {
                self.push_toast(
                    Some("Catalog Sync Paused"),
                    "Official Altair Catalog is disabled and no Custom Catalog URL is configured.",
                    Some(ToastLevel::Info),
                    cx,
                );
            }
            return;
        };

        self.sync_catalog_from_url(feed_url, quiet, false, cx);
    }

    fn sync_catalog_from_url(
        &mut self,
        feed_url: String,
        quiet: bool,
        force_apply: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.syncing_remote_catalog {
            return;
        }
        if !self.state.is_effective_online() {
            if !quiet {
                self.push_toast(
                    Some("Offline"),
                    "No internet connection — catalog sync skipped.",
                    Some(ToastLevel::Warning),
                    cx,
                );
            }
            return;
        }

        self.state.syncing_remote_catalog = true;
        cx.notify();

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let db_arc = self.state.db.clone();
        let db_path = self.state.paths.catalog_db_path();
        let current_ver = if force_apply {
            None
        } else {
            self.state.settings.synced_catalog_version.clone()
        };
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let outcome = altair_catalog::sync_catalog_into_db(
                &http,
                &feed_url,
                current_ver.as_deref(),
                &db_arc,
                &db_path,
            )
            .await;
            let _ = tx.send(outcome);
        });

        let db_reload = self.state.db.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.syncing_remote_catalog = false;
                    match res {
                        Ok(SyncOutcome::UpToDate(v)) => {
                            if !quiet {
                                app.push_toast(
                                    Some("Catalog Sync"),
                                    format!("Catalog is already up to date (v{v})."),
                                    Some(ToastLevel::Success),
                                    cx,
                                );
                            }
                        }
                        Ok(SyncOutcome::NoRemoteFeed(_)) => {
                            if !quiet {
                                app.push_toast(
                                    Some("Catalog Sync"),
                                    "No remote catalog feed published at URL yet.",
                                    Some(ToastLevel::Info),
                                    cx,
                                );
                            }
                        }
                        Ok(SyncOutcome::Updated { version, .. }) => {
                            app.state.settings.synced_catalog_version = Some(version.clone());
                            app.state.save_settings();
                            if let Ok(db) = db_reload.lock() {
                                let tax = db.load_taxonomy().unwrap_or_default();
                                if let Ok(apps) = db.query(&altair_core::CatalogQuery {
                                    limit: 5000,
                                    ..Default::default()
                                }) {
                                    app.state.curated_apps = apps;
                                }
                                if let Ok(packs) = db.starter_packs() {
                                    app.state.starter_packs = packs;
                                }
                                if let Ok(counts) = db.category_counts(&tax) {
                                    app.state.category_counts = counts;
                                }
                                app.state.taxonomy = tax;
                                if let Ok(stats) = db.stats() {
                                    app.state.catalog_stats = stats;
                                }
                            }
                            app.state.refresh_browse_results();
                            app.state.refresh_discover_cache();
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Success,
                                "Remote Catalog Synced",
                                Some(&version),
                                &format!("Synced external catalog feed v{version}"),
                            );
                            app.push_toast(
                                Some("Catalog Updated"),
                                format!("Synced remote catalog v{version} cleanly."),
                                Some(ToastLevel::Success),
                                cx,
                            );
                        }
                        Err(err) => {
                            if !quiet {
                                app.push_toast(
                                    Some("Catalog Sync Failed"),
                                    err.to_string(),
                                    Some(ToastLevel::Error),
                                    cx,
                                );
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn fetch_package_versions_for_slug(
        &mut self,
        app_slug: Option<&str>,
        pkg_id: &str,
        cx: &mut Context<Self>,
    ) {
        if self.state.available_versions.contains_key(pkg_id)
            || self.state.loading_versions.as_deref() == Some(pkg_id)
        {
            return;
        }
        let id = pkg_id.to_string();
        let slug_opt = app_slug.map(str::to_string);
        if let Some(s) = &slug_opt {
            self.state.loading_descriptions.insert(s.clone());
        }
        self.state.loading_versions = Some(id.clone());
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let id_bg = id.clone();
        rt.spawn(async move {
            let winget = WingetProvider::new();
            let res = winget.list_versions(&id_bg).await;
            let show_meta = winget
                .fetch_show_info(&id_bg)
                .await
                .ok()
                .map(|txt| altair_pm::parse_winget_show_metadata(&txt));
            let _ = tx.send((id_bg, slug_opt, res, show_meta));
        });
        cx.spawn(async move |this, cx| {
            if let Ok((pkg, slug_opt, res, show_meta)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_versions = None;
                    if let Some(s) = &slug_opt {
                        app.state.loading_descriptions.remove(s);
                    }
                    if let Ok(versions) = res {
                        app.state.available_versions.insert(pkg.clone(), versions);
                    }
                    if let Some(meta) = show_meta {
                        if let Some(digest) = meta.sha256 {
                            app.state
                                .release_sha256
                                .entry(pkg.clone())
                                .or_insert((digest, "WinGet manifest".to_string()));
                        }
                        if let Some(slug) = slug_opt {
                            if let Some(desc) = meta.description.or(meta.short_description) {
                                app.state
                                    .fetched_descriptions
                                    .entry(slug.clone())
                                    .or_insert(desc);
                            }
                            if let Some(repo) = meta.github_repo {
                                let newly_found =
                                    !app.state.discovered_github_repos.contains_key(&slug);
                                app.state
                                    .discovered_github_repos
                                    .entry(slug.clone())
                                    .or_insert_with(|| repo.clone());
                                if newly_found {
                                    app.fetch_release_notes_if_needed(&slug, &repo, cx);
                                    app.fetch_github_versions(&repo, cx);
                                    if let Some(cat_app) = app.state.resolve_catalog_app(&slug) {
                                        let want_shots = app.state.settings.auto_fetch_screenshots;
                                        app.fetch_app_media_overview(
                                            &cat_app, false, want_shots, cx,
                                        );
                                    }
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

    pub fn fetch_github_versions(&mut self, repo: &str, cx: &mut Context<Self>) {
        let key = repo.trim().to_ascii_lowercase();
        if key.is_empty()
            || !self.state.settings.enable_github_releases
            || !self.state.is_effective_online()
            || self.state.github_versions.contains_key(&key)
            || self.state.loading_github_versions.as_deref() == Some(key.as_str())
        {
            return;
        }
        self.state.loading_github_versions = Some(key.clone());
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let repo_owned = repo.trim().to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = altair_pm::fetch_github_releases(&http, &repo_owned, 15).await;
            let tags = res.map(|rels| rels.into_iter().map(|r| r.tag_name).collect::<Vec<_>>());
            let _ = tx.send((key, tags));
        });
        cx.spawn(async move |this, cx| {
            if let Ok((key, res)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_github_versions = None;
                    if let Ok(tags) = res {
                        app.state.github_versions.insert(key, tags);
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

    pub(in crate::app) fn fetch_update_notes(&mut self, pkg_id: &str, cx: &mut Context<Self>) {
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

    pub fn prefetch_catalog_icons(&mut self, cx: &mut Context<Self>) {
        if self.state.prefetching_icons
            || !self.state.settings.auto_fetch_icons
            || !self.state.is_effective_online()
        {
            return;
        }
        let icons_dir = self.state.paths.icons_cache_dir();
        let max_bytes = u64::from(self.state.settings.cache_limit_mb.max(64)) * 1024 * 1024;
        let mut ordered_apps: Vec<&CatalogApp> = Vec::with_capacity(self.state.curated_apps.len());
        let mut seen_slugs: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for app in self
            .state
            .curated_apps
            .iter()
            .filter(|a| self.state.is_catalog_app_favorited(a))
            .chain(self.state.curated_apps.iter())
        {
            if seen_slugs.insert(app.slug.as_str()) {
                ordered_apps.push(app);
            }
        }
        let targets: Vec<(String, Vec<String>)> = ordered_apps
            .into_iter()
            .filter(|a| {
                !self.state.icon_paths.contains_key(&a.slug)
                    && !self.state.failed_icon_slugs.contains(&a.slug)
            })
            .filter_map(|app| {
                let discovered = self
                    .state
                    .discovered_github_repos
                    .get(&app.slug)
                    .map(String::as_str);
                let urls = build_icon_candidate_urls(app, discovered);
                (!urls.is_empty()).then(|| (app.slug.clone(), urls))
            })
            .take(MAX_ICON_PREFETCH_PER_PASS)
            .collect();

        if targets.is_empty() {
            return;
        }
        self.state.prefetching_icons = true;
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, mut rx) = mpsc::unbounded_channel::<IconPrefetchEvent>();

        rt.spawn(async move {
            if !cache_has_space(icons_dir.clone(), max_bytes).await {
                return;
            }
            let _ = std::fs::create_dir_all(&icons_dir);
            let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
            let mut handles = Vec::with_capacity(targets.len());
            for (slug, urls) in targets {
                let permit = sem.clone();
                let http = http.clone();
                let icons_dir = icons_dir.clone();
                let tx = tx.clone();
                handles.push(tokio::spawn(async move {
                    let Ok(_guard) = permit.acquire().await else {
                        return;
                    };
                    if slug.is_empty()
                        || slug == "."
                        || slug == ".."
                        || slug.contains(['/', '\\', '\0'])
                        || slug.contains("..")
                    {
                        return;
                    }
                    for url in urls {
                        let Some(safe_url) = crate::media::validate_remote_fetch_url(&url, false)
                        else {
                            continue;
                        };
                        let Ok(resp) = http.get(&safe_url).send().await else {
                            continue;
                        };
                        if !resp.status().is_success() {
                            continue;
                        }
                        let Some(bytes) = read_bounded_bytes(resp, 512 * 1024).await else {
                            continue;
                        };
                        // Validate PNG magic header + pixel bounds before persisting for safe GPUI rendering.
                        let dims_ok = crate::media::image_dimensions_from_bytes(&bytes)
                            .is_some_and(|(w, h)| {
                                w > 0
                                    && h > 0
                                    && w <= crate::media::MAX_REMOTE_IMAGE_DIM
                                    && h <= crate::media::MAX_REMOTE_IMAGE_DIM
                            });
                        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && dims_ok {
                            let dest = icons_dir.join(format!("{slug}.png"));
                            let tmp = icons_dir.join(format!("{slug}.png.tmp"));
                            if std::fs::write(&tmp, &bytes).is_ok()
                                && std::fs::rename(&tmp, &dest).is_ok()
                            {
                                let _ = tx.send(IconPrefetchEvent::Cached(slug, dest));
                                return;
                            }
                            let _ = std::fs::remove_file(&tmp);
                        }
                    }
                    let _ = tx.send(IconPrefetchEvent::Failed(slug));
                }));
            }
            for h in handles {
                let _ = h.await;
            }
        });

        cx.spawn(async move |this, cx| {
            while let Some(first) = rx.recv().await {
                let mut batch = vec![first];
                while let Ok(more) = rx.try_recv() {
                    batch.push(more);
                }
                let _ = this.update(cx, |app, cx| {
                    let mut changed = false;
                    for ev in batch {
                        match ev {
                            IconPrefetchEvent::Cached(slug, path) => {
                                app.state.failed_icon_slugs.remove(&slug);
                                app.state.icon_paths.insert(slug, path);
                                changed = true;
                            }
                            IconPrefetchEvent::Failed(slug) => {
                                app.state.failed_icon_slugs.insert(slug);
                            }
                        }
                    }
                    if changed {
                        cx.notify();
                    }
                });
            }
            let _ = this.update(cx, |app, _cx| {
                app.state.prefetching_icons = false;
            });
        })
        .detach();
    }

    /// Lazily fetches and caches app screenshots (and README/homepage descriptions) on demand.
    pub fn fetch_app_screenshots(
        &mut self,
        app: &CatalogApp,
        force_refresh: bool,
        cx: &mut Context<Self>,
    ) {
        self.fetch_app_media_overview(app, force_refresh, true, cx);
    }

    pub fn fetch_app_media_overview(
        &mut self,
        app: &CatalogApp,
        force_refresh: bool,
        fetch_images: bool,
        cx: &mut Context<Self>,
    ) {
        if !fetch_images && !self.state.is_effective_online() {
            return;
        }
        if fetch_images
            && !self.state.settings.auto_fetch_screenshots
            && !force_refresh
            && self.state.readme_descriptions.contains_key(&app.slug)
        {
            return;
        }
        if self.state.loading_screenshots.as_deref() == Some(&app.slug) {
            return;
        }
        const SCREENSHOT_MAX_AGE_SECS: u64 = 7 * 24 * 3600;
        let shots_fresh = !force_refresh
            && self
                .state
                .cached_screenshots
                .get(&app.slug)
                .is_some_and(|existing| {
                    !cache_files_need_refresh(existing, SCREENSHOT_MAX_AGE_SECS)
                });
        let readme_fresh = !force_refresh && self.state.readme_descriptions.contains_key(&app.slug);
        if (!fetch_images || shots_fresh) && readme_fresh {
            return;
        }

        let shots_root = self.state.paths.screenshots_cache_dir();
        let max_bytes = u64::from(self.state.settings.cache_limit_mb.max(64)) * 1024 * 1024;
        let request_shots = fetch_images && !shots_fresh;

        let slug = app.slug.clone();
        if request_shots {
            self.state.loading_screenshots = Some(slug.clone());
        }
        self.state.loading_descriptions.insert(slug.clone());
        let seeded_urls = app.media.screenshots.clone();
        let homepage = app.homepage.clone();
        let github_repo = app
            .sources
            .github_repo
            .clone()
            .or_else(|| self.state.discovered_github_repos.get(&app.slug).cloned())
            .or_else(|| altair_pm::extract_github_owner_repo(&app.homepage));
        let need_readme = !readme_fresh;
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel::<(
            String,
            Vec<std::path::PathBuf>,
            Option<String>,
            Option<String>,
        )>();

        rt.spawn(async move {
            let allow_shot_write =
                request_shots && cache_has_space(shots_root.clone(), max_bytes).await;
            let mut urls: Vec<String> = seeded_urls
                .into_iter()
                .filter(|u| u.starts_with("http"))
                .collect();
            let mut readme_summary: Option<String> = None;
            let mut fallback_desc: Option<String> = None;

            if let Some(repo_raw) = github_repo.as_deref()
                && let Some(repo) = altair_core::AltairSettings::parse_github_repo_slug(repo_raw)
                && (need_readme || (allow_shot_write && urls.is_empty()))
            {
                let api_url = format!("https://api.github.com/repos/{repo}/readme");
                if let Some(safe_api) = crate::media::validate_remote_fetch_url(&api_url, false) {
                    let gh_cfg = altair_pm::GitHubClientConfig::from_saved_credentials();
                    let req = altair_pm::apply_github_auth_headers(http.get(&safe_api), &gh_cfg)
                        .header("Accept", "application/vnd.github.raw+json");
                    if let Ok(resp) = req.send().await {
                        altair_pm::record_github_headers_from_response(resp.headers(), &gh_cfg);
                        if resp.status().is_success()
                            && let Some(md) = read_bounded_text(resp, 1024 * 1024).await
                        {
                            if need_readme {
                                readme_summary = extract_readme_summary(&md);
                            }
                            if allow_shot_write && urls.is_empty() {
                                let base =
                                    format!("https://raw.githubusercontent.com/{repo}/HEAD/");
                                urls.extend(extract_screenshot_urls(Some(&base), &md));
                            }
                        }
                    }
                }
                if allow_shot_write && urls.is_empty() {
                    urls.push(format!("https://opengraph.githubassets.com/1/{repo}"));
                }
            }

            if (urls.is_empty() && allow_shot_write || (need_readme && readme_summary.is_none()))
                && let Some(safe_home) = crate::media::validate_remote_fetch_url(&homepage, true)
                && let Ok(resp) = http.get(&safe_home).send().await
                && resp.status().is_success()
                && let Some(html) = read_bounded_text(resp, 2 * 1024 * 1024).await
            {
                if allow_shot_write && urls.is_empty() {
                    urls.extend(extract_screenshot_urls(Some(&safe_home), &html));
                }
                if readme_summary.is_none() {
                    fallback_desc = extract_html_description(&html);
                }
            }

            let safe_slug = !slug.is_empty()
                && slug != "."
                && slug != ".."
                && !slug.contains(['/', '\\', '\0'])
                && !slug.contains("..");
            let mut saved = Vec::new();
            if allow_shot_write && safe_slug {
                let app_dir = shots_root.join(&slug);
                if force_refresh && !app_dir.is_symlink() {
                    let _ = std::fs::remove_dir_all(&app_dir);
                }
                for url in urls.into_iter().take(6) {
                    if saved.len() >= 4 {
                        break;
                    }
                    let Some(safe_img) = crate::media::validate_remote_fetch_url(&url, true) else {
                        continue;
                    };
                    let Ok(resp) = http.get(&safe_img).send().await else {
                        continue;
                    };
                    if !resp.status().is_success() {
                        continue;
                    }
                    let Some(bytes) = read_bounded_bytes(resp, 8 * 1024 * 1024).await else {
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
            }
            let _ = tx.send((slug, saved, readme_summary, fallback_desc));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((slug, paths, readme_summary, fallback_desc)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    if app.state.loading_screenshots.as_deref() == Some(&slug) {
                        app.state.loading_screenshots = None;
                    }
                    app.state.loading_descriptions.remove(&slug);
                    if !paths.is_empty() {
                        app.state.cached_screenshots.insert(slug.clone(), paths);
                    }
                    if let Some(summary) = readme_summary {
                        app.state.readme_descriptions.insert(slug.clone(), summary);
                    }
                    if let Some(desc) = fallback_desc {
                        app.state.fetched_descriptions.entry(slug).or_insert(desc);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

async fn cache_has_space(dir: std::path::PathBuf, limit: u64) -> bool {
    tokio::task::spawn_blocking(move || dir_size_bytes(&dir) < limit)
        .await
        .unwrap_or(false)
}

#[cfg(test)]
mod icon_prefetch_tests {
    use super::build_icon_candidate_urls;
    use altair_core::{AppMedia, CatalogApp, PackageSources};

    fn sample_app(icon: Option<&str>, github_repo: Option<&str>, homepage: &str) -> CatalogApp {
        CatalogApp {
            slug: "demo".to_string(),
            name: "Demo".to_string(),
            publisher: "Acme".to_string(),
            summary: "Demo app for icon fallback tests".to_string(),
            description: String::new(),
            categories: vec!["utilities".to_string()],
            tags: Vec::new(),
            badges: Vec::new(),
            license: "MIT".to_string(),
            homepage: homepage.to_string(),
            repository: None,
            version: "1.0.0".to_string(),
            size_mb: None,
            installer_type: String::new(),
            self_updating: false,
            no_admin_required: false,
            sources: PackageSources {
                github_repo: github_repo.map(str::to_string),
                ..PackageSources::default()
            },
            media: AppMedia {
                icon: icon.map(str::to_string),
                screenshots: Vec::new(),
            },
            is_curated: true,
            popularity_score: 0,
            updated_at: None,
        }
    }

    #[test]
    fn orders_icon_candidates_with_github_and_favicon_fallbacks() {
        let app = sample_app(
            Some("https://cdn.example.com/demo.png"),
            Some("acme/demo"),
            "https://demo.example.com",
        );
        assert_eq!(
            build_icon_candidate_urls(&app, None),
            vec![
                "https://cdn.example.com/demo.png",
                "https://github.com/acme.png?size=128",
                "https://www.google.com/s2/favicons?domain=demo.example.com&sz=128",
            ]
        );
    }

    #[test]
    fn infers_github_owner_from_homepage_and_ignores_non_http_icon() {
        let app = sample_app(
            Some("file:///C:/icon.png"),
            None,
            "https://github.com/denoland/deno",
        );
        assert_eq!(
            build_icon_candidate_urls(&app, None),
            vec![
                "https://github.com/denoland.png?size=128",
                "https://www.google.com/s2/favicons?domain=github.com&sz=128",
            ]
        );
    }
}
