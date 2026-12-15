use super::*;

impl AltairApp {
    pub fn check_remote_catalog_update(&mut self, cx: &mut Context<Self>) {
        self.sync_remote_catalog_with_mode(false, cx);
    }

    pub fn sync_remote_catalog_with_mode(&mut self, quiet: bool, cx: &mut Context<Self>) {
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
        let custom_url = self.catalog_url_input.read(cx).value().trim().to_string();
        self.state.settings.catalog_manifest_url =
            (!custom_url.is_empty()).then_some(custom_url.clone());
        if !quiet {
            self.state.save_settings();
        }

        let feed_url = if custom_url.is_empty() {
            altair_catalog::DEFAULT_CATALOG_MANIFEST_URL.to_string()
        } else {
            custom_url
        };
        self.state.syncing_remote_catalog = true;
        cx.notify();

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let db_arc = self.state.db.clone();
        let db_path = self.state.paths.catalog_db_path();
        let current_ver = self.state.settings.synced_catalog_version.clone();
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
                                    format!(
                                        "Using built-in curated catalog ({} apps) — no remote feed published at URL yet.",
                                        app.state.curated_apps.len()
                                    ),
                                    Some(ToastLevel::Info),
                                    cx,
                                );
                            }
                        }
                        Ok(SyncOutcome::Updated { version, .. }) => {
                            app.state.settings.synced_catalog_version = Some(version.clone());
                            app.state.save_settings();
                            if let Ok(db) = db_reload.lock() {
                                if let Ok(apps) = db.query(&altair_core::CatalogQuery {
                                    limit: 500,
                                    ..Default::default()
                                }) {
                                    app.state.curated_apps = apps;
                                }
                                if let Ok(packs) = db.starter_packs() {
                                    app.state.starter_packs = packs;
                                }
                                if let Ok(counts) = db.category_counts() {
                                    app.state.category_counts = counts;
                                }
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

    fn fetch_update_notes(&mut self, pkg_id: &str, cx: &mut Context<Self>) {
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
        if !self.state.settings.auto_fetch_icons || !self.state.is_effective_online() {
            return;
        }
        let icons_dir = self.state.paths.icons_cache_dir();
        let max_bytes = u64::from(self.state.settings.cache_limit_mb.max(64)) * 1024 * 1024;
        let current_bytes = dir_size_bytes(&icons_dir);
        if current_bytes >= max_bytes {
            return;
        }

        let targets: Vec<(String, String)> = self
            .state
            .curated_apps
            .iter()
            .filter(|a| !self.state.icon_paths.contains_key(&a.slug))
            .filter_map(|app| {
                let url = app
                    .media
                    .icon
                    .clone()
                    .filter(|u| u.starts_with("http"))
                    .or_else(|| {
                        app.sources.github_repo.as_deref().and_then(|repo| {
                            repo.split('/')
                                .next()
                                .filter(|o| !o.is_empty())
                                .map(|owner| format!("https://github.com/{owner}.png?size=128"))
                        })
                    })
                    .or_else(|| {
                        reqwest::Url::parse(&app.homepage)
                            .ok()
                            .and_then(|u| u.host_str().map(str::to_string))
                            .map(|host| {
                                format!("https://www.google.com/s2/favicons?domain={host}&sz=128")
                            })
                    })?;
                Some((app.slug.clone(), url))
            })
            .take(40)
            .collect();

        if targets.is_empty() {
            return;
        }
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, mut rx) = mpsc::unbounded_channel::<(String, std::path::PathBuf)>();

        rt.spawn(async move {
            let _ = std::fs::create_dir_all(&icons_dir);
            let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
            let mut handles = Vec::with_capacity(targets.len());
            for (slug, url) in targets {
                let permit = sem.clone();
                let http = http.clone();
                let icons_dir = icons_dir.clone();
                let tx = tx.clone();
                handles.push(tokio::spawn(async move {
                    let Ok(_guard) = permit.acquire().await else {
                        return;
                    };
                    let Ok(resp) = http.get(&url).send().await else {
                        return;
                    };
                    if !resp.status().is_success() {
                        return;
                    }
                    let Ok(bytes) = resp.bytes().await else {
                        return;
                    };
                    // Validate PNG magic header before persisting for safe GPUI rendering.
                    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() <= 512 * 1024 {
                        let dest = icons_dir.join(format!("{slug}.png"));
                        if std::fs::write(&dest, &bytes).is_ok() {
                            let _ = tx.send((slug, dest));
                        }
                    }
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
                    for (slug, path) in batch {
                        app.state.icon_paths.insert(slug, path);
                    }
                    cx.notify();
                });
            }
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
        let allow_shot_write =
            fetch_images && (!shots_fresh) && dir_size_bytes(&shots_root) < max_bytes;

        let slug = app.slug.clone();
        if allow_shot_write {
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
            let mut urls: Vec<String> = seeded_urls
                .into_iter()
                .filter(|u| u.starts_with("http"))
                .collect();
            let mut readme_summary: Option<String> = None;
            let mut fallback_desc: Option<String> = None;

            if let Some(repo) = github_repo.as_deref()
                && (need_readme || (allow_shot_write && urls.is_empty()))
            {
                let api_url = format!("https://api.github.com/repos/{repo}/readme");
                if let Ok(resp) = http
                    .get(&api_url)
                    .header("Accept", "application/vnd.github.raw+json")
                    .send()
                    .await
                    && resp.status().is_success()
                    && let Ok(md) = resp.text().await
                {
                    if need_readme {
                        readme_summary = extract_readme_summary(&md);
                    }
                    if allow_shot_write && urls.is_empty() {
                        let base = format!("https://raw.githubusercontent.com/{repo}/HEAD/");
                        urls.extend(extract_screenshot_urls(Some(&base), &md));
                    }
                }
                if allow_shot_write && urls.is_empty() {
                    urls.push(format!("https://opengraph.githubassets.com/1/{repo}"));
                }
            }

            if (urls.is_empty() && allow_shot_write || (need_readme && readme_summary.is_none()))
                && homepage.starts_with("http")
                && let Ok(resp) = http.get(&homepage).send().await
                && resp.status().is_success()
                && let Ok(html) = resp.text().await
            {
                if allow_shot_write && urls.is_empty() {
                    urls.extend(extract_screenshot_urls(Some(&homepage), &html));
                }
                if readme_summary.is_none() {
                    fallback_desc = extract_html_description(&html);
                }
            }

            let mut saved = Vec::new();
            if allow_shot_write {
                let app_dir = shots_root.join(&slug);
                if force_refresh {
                    let _ = std::fs::remove_dir_all(&app_dir);
                }
                for url in urls.into_iter().take(6) {
                    if saved.len() >= 4 {
                        break;
                    }
                    let Ok(resp) = http.get(&url).send().await else {
                        continue;
                    };
                    if !resp.status().is_success() {
                        continue;
                    }
                    let Ok(bytes) = resp.bytes().await else {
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

    /// Re-evaluates Windows Smart Guards and running processes asynchronously.
    pub fn recheck_guards_and_processes(&mut self, cx: &mut Context<Self>) {
        let rt = self.state.runtime.clone();
        let settings = self.state.settings.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                (
                    altair_pm::evaluate_guards(&settings),
                    altair_pm::running_process_names(),
                )
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok((guards, procs)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let was_online = app.state.is_effective_online();
                    app.state.guard_status = guards;
                    app.state.running_processes = procs;
                    let now_online = app.state.is_effective_online();
                    if !was_online && now_online {
                        app.state.offline_override = false;
                        app.set_status_banner(
                            "Internet connection restored — refreshing updates...",
                            cx,
                        );
                        app.refresh_installed_inventory(false, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Re-checks Windows connectivity, or toggles manual offline override when still reported offline.
    pub fn recheck_or_override_connectivity(&mut self, cx: &mut Context<Self>) {
        let state = altair_pm::check_internet_connectivity();
        self.state.guard_status.connectivity = state;
        self.state.guard_status.is_online = state.is_online();
        if state.is_online() {
            self.state.offline_override = false;
            self.set_status_banner("Internet connection detected — refreshing updates...", cx);
            self.refresh_installed_inventory(false, cx);
            if self.state.settings.self_update_mode != SelfUpdateMode::Manual {
                self.check_for_self_update(false, cx);
            }
        } else {
            self.state.offline_override = !self.state.offline_override;
            let msg = if self.state.offline_override {
                "Offline check overridden — allowing network requests."
            } else {
                "Still offline — background network checks remain paused."
            };
            self.push_toast(Some("Connectivity"), msg, Some(ToastLevel::Info), cx);
        }
        cx.notify();
    }

    /// Resets and updates WinGet sources (`winget source reset --force && winget source update`).
    pub fn repair_winget_sources(&mut self, cx: &mut Context<Self>) {
        if self.state.repairing_winget_sources {
            return;
        }
        self.state.repairing_winget_sources = true;
        cx.notify();

        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let res = WingetProvider::repair_sources(prefer_pwsh7)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.repairing_winget_sources = false;
                match res {
                    Ok(msg) => {
                        app.log_audit(
                            AuditCategory::System,
                            AuditLevel::Success,
                            "Repair WinGet Sources",
                            Some("winget"),
                            &msg,
                        );
                        app.push_toast(Some("WinGet Sources"), msg, Some(ToastLevel::Success), cx);
                        app.refresh_installed_inventory(true, cx);
                    }
                    Err(err) => {
                        app.log_audit(
                            AuditCategory::Errors,
                            AuditLevel::Error,
                            "Repair WinGet Sources Failed",
                            Some("winget"),
                            &err,
                        );
                        app.push_toast(
                            Some("WinGet Repair Failed"),
                            err,
                            Some(ToastLevel::Error),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Syncs `winget pin list` entries into Altair's `pinned_packages` settings list.
    pub fn sync_winget_pins(&mut self, cx: &mut Context<Self>) {
        if self.state.syncing_winget_pins {
            return;
        }
        self.state.syncing_winget_pins = true;
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let res = WingetProvider::new()
                .list_pins()
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.syncing_winget_pins = false;
                match res {
                    Ok(pins) => {
                        let mut added = 0usize;
                        for pin in &pins {
                            if !app
                                .state
                                .settings
                                .pinned_packages
                                .iter()
                                .any(|p| p.eq_ignore_ascii_case(&pin.id))
                            {
                                app.state.settings.pinned_packages.push(pin.id.clone());
                                added += 1;
                            }
                        }
                        if added > 0 {
                            app.state.save_settings();
                            app.state.sync_installed_flags();
                            app.sync_tray_status();
                        }
                        let msg =
                            format!("Synced {} WinGet pin(s) ({added} newly added).", pins.len());
                        app.log_audit(
                            AuditCategory::Packages,
                            AuditLevel::Success,
                            "Sync WinGet Pins",
                            Some("winget pin list"),
                            &msg,
                        );
                        app.push_toast(Some("WinGet Pins"), msg, Some(ToastLevel::Success), cx);
                    }
                    Err(err) => {
                        app.push_toast(
                            Some("WinGet Pin Sync Failed"),
                            err,
                            Some(ToastLevel::Warning),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn start_auto_update_scheduler(&self, cx: &mut Context<Self>) {
        let (tx, mut rx) = mpsc::unbounded_channel::<std::collections::HashSet<String>>();
        let rt = self.state.runtime.clone();

        // Background ticker refreshes running process snapshot every 60s and triggers scheduled checks.
        rt.spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(60));
            ticker.tick().await; // skip immediate tick since startup refresh runs right away
            loop {
                ticker.tick().await;
                let procs = tokio::task::spawn_blocking(altair_pm::running_process_names)
                    .await
                    .unwrap_or_default();
                if tx.send(procs).is_err() {
                    break;
                }
            }
        });

        cx.spawn(async move |this, cx| {
            while let Some(procs) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    let was_online = app.state.is_effective_online();
                    app.state.running_processes = procs;
                    app.state.refresh_guard_status();
                    let now_online = app.state.is_effective_online();
                    if !was_online && now_online {
                        app.state.offline_override = false;
                        app.set_status_banner(
                            "Internet connection restored — refreshing updates...",
                            cx,
                        );
                        app.refresh_installed_inventory(false, cx);
                        if app.state.settings.self_update_mode != SelfUpdateMode::Manual {
                            app.check_for_self_update(false, cx);
                        }
                    }

                    if app.state.is_effective_online()
                        && app.state.settings.update_mode != UpdateMode::Manual
                        && let Some(interval_secs) =
                            app.state.settings.update_schedule.interval_secs()
                    {
                        let elapsed = app
                            .state
                            .last_auto_check_at
                            .map(|last| (Utc::now() - last).num_seconds().max(0) as u64)
                            .unwrap_or(interval_secs);
                        if elapsed >= interval_secs {
                            app.refresh_installed_inventory_with_options(false, true, cx);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn maybe_apply_auto_update_policy(&mut self, cx: &mut Context<Self>) {
        self.state.refresh_guard_status();
        let effective_mode = if self.state.settings.update_mode == UpdateMode::Manual {
            UpdateMode::Manual
        } else if self.state.settings.is_auto_update_enabled() {
            UpdateMode::SilentAuto
        } else {
            UpdateMode::Notify
        };
        if effective_mode == UpdateMode::Manual {
            return;
        }

        let pending = self.state.actionable_updates();
        if pending.is_empty() {
            return;
        }

        if !self.state.is_effective_online() {
            return;
        }
        if !self.state.guard_status.is_clear() {
            let reason = self.state.guard_status.summary_reasons();
            self.set_status_banner(format!("Auto-updates paused by Smart Guard: {reason}"), cx);
            self.log_audit(
                AuditCategory::System,
                AuditLevel::Warning,
                "Auto-Update Paused",
                Some("Smart Guard"),
                &reason,
            );
            return;
        }

        match effective_mode {
            UpdateMode::Manual => {}
            UpdateMode::Notify => {
                let count = pending.len();
                self.notify_user_for(
                    "Updates Available",
                    &format!("{count} app update(s) ready in Updates."),
                    NotificationTarget::Updates,
                    cx,
                );
            }
            UpdateMode::SilentAuto => {
                let is_elevated = altair_pm::is_running_elevated();
                let auto_elevate = self.state.settings.auto_elevate_admin_packages;
                let mut to_queue = Vec::new();
                let mut elevated_batch: Vec<QueueTask> = Vec::new();
                let mut skipped_running = 0usize;
                let mut skipped_admin = 0usize;
                let mut saw_altair_update = false;
                for app in pending {
                    if app.is_altair_app() {
                        saw_altair_update = true;
                        continue;
                    }
                    if self.state.active_task_for_installed(app).is_some() {
                        continue;
                    }
                    let pkg_id = app.effective_package_id().to_string();
                    let stopped_previously = self
                        .state
                        .queue
                        .iter()
                        .find(|t| {
                            t.kind == QueueTaskKind::Update
                                && t.package_id.eq_ignore_ascii_case(&pkg_id)
                        })
                        .is_some_and(|latest| {
                            matches!(
                                latest.status,
                                QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
                            )
                        });
                    if stopped_previously {
                        continue;
                    }
                    if self.state.is_installed_app_running(app) {
                        skipped_running += 1;
                        continue;
                    }
                    let prev_ver =
                        (!app.installed_version.is_empty()).then(|| app.installed_version.clone());
                    let needs_admin = !is_elevated
                        && app.likely_requires_admin()
                        && !matches!(app.source, PackageSourceKind::Scoop);
                    if needs_admin {
                        if auto_elevate {
                            elevated_batch.push(QueueTask {
                                id: 0,
                                app_slug: app.catalog_slug.clone(),
                                app_name: app.name.clone(),
                                package_id: pkg_id,
                                source: app.source,
                                kind: QueueTaskKind::Update,
                                status: QueueTaskStatus::Queued,
                                progress: 0.0,
                                speed_mbps: None,
                                logs: Vec::new(),
                                error: None,
                                previous_version: prev_ver,
                                created_at: Utc::now(),
                                finished_at: None,
                            });
                        } else {
                            skipped_admin += 1;
                        }
                        continue;
                    }
                    to_queue.push((
                        app.catalog_slug.clone(),
                        app.name.clone(),
                        pkg_id,
                        app.source,
                        prev_ver,
                        app.install_scope,
                    ));
                }
                let queued = to_queue.len() + elevated_batch.len();
                let admin_queued = elevated_batch.len();
                for (slug, name, pkg_id, src, prev_ver, detected_scope) in to_queue {
                    self.enqueue_package_op_with_options(
                        slug,
                        name,
                        pkg_id,
                        src,
                        QueueTaskKind::Update,
                        false,
                        PackageOpOptions {
                            previous_version: prev_ver,
                            scope_override: detected_scope,
                            ..Default::default()
                        },
                        cx,
                    );
                }
                if !elevated_batch.is_empty() {
                    self.enqueue_tasks_elevated_cx(elevated_batch, cx);
                }
                if saw_altair_update
                    && matches!(
                        self.state.self_update,
                        SelfUpdateStatus::Idle | SelfUpdateStatus::Failed(_)
                    )
                {
                    self.check_for_self_update(false, cx);
                }
                if queued > 0 || skipped_running > 0 || skipped_admin > 0 {
                    let mut parts = Vec::new();
                    if queued > 0 {
                        if admin_queued > 0 {
                            parts.push(format!(
                                "queued {queued} app(s) ({admin_queued} via Admin UAC)"
                            ));
                        } else {
                            parts.push(format!("queued {queued} app(s)"));
                        }
                    }
                    if skipped_running > 0 {
                        parts.push(format!("skipped {skipped_running} running"));
                    }
                    if skipped_admin > 0 {
                        parts.push(format!("skipped {skipped_admin} requiring Admin UAC"));
                    }
                    let msg = format!("Auto-update {}.", parts.join("; "));
                    self.set_status_banner(msg.clone(), cx);
                    self.log_audit(
                        AuditCategory::Packages,
                        AuditLevel::Info,
                        "Auto-Update Policy Run",
                        None,
                        &msg,
                    );
                    self.notify_user_for("Auto-Update", &msg, NotificationTarget::Updates, cx);
                }
            }
        }
    }

    /// Checks GitHub Releases for a newer Altair release and optionally auto-downloads it.
    pub fn check_for_self_update(&mut self, manual: bool, cx: &mut Context<Self>) {
        if !self.state.is_effective_online() {
            if manual {
                self.push_toast(
                    Some("Offline"),
                    "No internet connection — cannot check for Altair updates.",
                    Some(ToastLevel::Warning),
                    cx,
                );
            }
            return;
        }
        if matches!(
            self.state.self_update,
            SelfUpdateStatus::Checking | SelfUpdateStatus::Downloading { .. }
        ) {
            return;
        }
        self.state.self_update = SelfUpdateStatus::Checking;
        if self.state.remote_changelog.is_none() {
            self.refresh_remote_changelog(cx);
        }
        cx.notify();

        let http = self.state.http.clone();
        let is_portable = self.state.paths.is_portable;
        let current_ver = env!("CARGO_PKG_VERSION").to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();

        self.state.runtime.spawn(async move {
            let res = altair_pm::check_for_altair_update(&http, &current_ver, is_portable)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(Some(release)) => {
                        let skipped = !manual
                            && app.state.settings.skipped_self_version.as_deref()
                                == Some(release.version.as_str());
                        if skipped {
                            app.state.self_update = SelfUpdateStatus::UpToDate;
                        } else if app.state.settings.self_update_mode
                            == SelfUpdateMode::AutoDownloadPrompt
                        {
                            app.start_self_update_download(release, cx);
                            return;
                        } else {
                            let tag = release.tag_name.clone();
                            app.state.self_update = SelfUpdateStatus::Available(release);
                            app.notify_user(
                                "Altair Update Available",
                                &format!("Altair {tag} is available. Open Changelog to update."),
                                cx,
                            );
                        }
                    }
                    Ok(None) => {
                        app.state.self_update = SelfUpdateStatus::UpToDate;
                        if manual {
                            app.set_status_banner(
                                format!("Altair v{} is up to date.", env!("CARGO_PKG_VERSION")),
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        app.state.self_update = if manual {
                            SelfUpdateStatus::Failed(err.clone())
                        } else {
                            SelfUpdateStatus::Idle
                        };
                        if manual {
                            app.set_status_banner(format!("Self-update check failed: {err}"), cx);
                            app.log_audit(
                                AuditCategory::Errors,
                                AuditLevel::Error,
                                "Self-Update Check Failed",
                                None,
                                &err,
                            );
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Downloads and SHA-256 verifies an Altair release installer/binary into `self_update_dir`.
    pub fn start_self_update_download(
        &mut self,
        release: SelfUpdateRelease,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            self.state.self_update,
            SelfUpdateStatus::Downloading { .. } | SelfUpdateStatus::ReadyToInstall { .. }
        ) {
            return;
        }

        let rel_for_dl = release.clone();
        self.state.self_update = SelfUpdateStatus::Downloading {
            release: release.clone(),
            percent: 0.0,
        };
        cx.notify();

        let http = self.state.http.clone();
        let dest_dir = self.state.paths.self_update_dir();
        let (tx, mut rx) =
            mpsc::unbounded_channel::<Result<Result<std::path::PathBuf, String>, f32>>();

        self.state.runtime.spawn(async move {
            let (prog_tx, mut prog_rx) = mpsc::unbounded_channel::<f32>();
            let tx_prog = tx.clone();
            let fwd = tokio::spawn(async move {
                while let Some(pct) = prog_rx.recv().await {
                    if tx_prog.send(Err(pct)).is_err() {
                        break;
                    }
                }
            });
            let res =
                altair_pm::download_and_verify_self_update(&http, &rel_for_dl, &dest_dir, prog_tx)
                    .await
                    .map_err(|e| e.to_string());
            let _ = fwd.await;
            let _ = tx.send(Ok(res));
        });

        cx.spawn(async move |this, cx| {
            while let Some(msg) = rx.recv().await {
                let _ = this.update(cx, |app, cx| match msg {
                    Err(pct) => {
                        if let SelfUpdateStatus::Downloading { percent, .. } =
                            &mut app.state.self_update
                        {
                            *percent = pct;
                            cx.notify();
                        }
                    }
                    Ok(Ok(path)) => {
                        let tag = release.tag_name.clone();
                        app.state.self_update = SelfUpdateStatus::ReadyToInstall {
                            release: release.clone(),
                            downloaded_path: path,
                        };
                        app.notify_user(
                            "Altair Update Ready",
                            &format!("Altair {tag} is verified and ready to install & restart."),
                            cx,
                        );
                        cx.notify();
                    }
                    Ok(Err(err)) => {
                        app.state.self_update = SelfUpdateStatus::Failed(err.clone());
                        app.set_status_banner(format!("Self-update download failed: {err}"), cx);
                        app.log_audit(
                            AuditCategory::Errors,
                            AuditLevel::Error,
                            "Self-Update Download Failed",
                            None,
                            &err,
                        );
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Launches the downloaded self-update helper (or Scoop detached updater) and quits Altair.
    pub fn apply_self_update_and_restart(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if altair_pm::current_altair_install_channel(self.state.paths.is_portable)
            == altair_pm::AltairInstallChannel::Scoop
        {
            match altair_pm::launch_scoop_altair_update_and_relaunch(
                self.state.settings.prefer_pwsh7,
            ) {
                Ok(()) => {
                    self.quitting = true;
                    cx.quit();
                }
                Err(err) => {
                    let msg = format!("Could not launch Scoop updater: {err}");
                    self.state.self_update = SelfUpdateStatus::Failed(msg.clone());
                    self.push_toast(Some("Self-Update Error"), msg, Some(ToastLevel::Error), cx);
                    cx.notify();
                }
            }
            return;
        }

        let SelfUpdateStatus::ReadyToInstall {
            downloaded_path, ..
        } = &self.state.self_update
        else {
            return;
        };

        match altair_pm::install_downloaded_update_and_relaunch(
            downloaded_path,
            self.state.paths.is_portable,
        ) {
            Ok(()) => {
                self.quitting = true;
                cx.quit();
            }
            Err(err) => {
                let msg = format!("Could not launch updater: {err}");
                self.state.self_update = SelfUpdateStatus::Failed(msg.clone());
                self.push_toast(Some("Self-Update Error"), msg, Some(ToastLevel::Error), cx);
                cx.notify();
            }
        }
    }

    /// Safely handles a user-initiated queue/Updates action targeting Altair App Store itself.
    /// Never runs in-process `winget upgrade` / `scoop update` on the active Altair binary.
    pub fn trigger_altair_self_update_from_queue(
        &mut self,
        allow_immediate_restart: bool,
        cx: &mut Context<Self>,
    ) {
        let channel = altair_pm::current_altair_install_channel(self.state.paths.is_portable);
        if channel == altair_pm::AltairInstallChannel::Scoop {
            if !allow_immediate_restart {
                self.push_toast(
                    Some("Altair Self-Update Deferred"),
                    "Other queued updates were started first. Click Update on Altair once the queue finishes to run `scoop update altair` safely.",
                    Some(ToastLevel::Info),
                    cx,
                );
                return;
            }
            match altair_pm::launch_scoop_altair_update_and_relaunch(
                self.state.settings.prefer_pwsh7,
            ) {
                Ok(()) => {
                    self.quitting = true;
                    cx.quit();
                }
                Err(err) => {
                    self.push_toast(
                        Some("Scoop Self-Update Error"),
                        format!("Could not hand off to `scoop update altair`: {err}"),
                        Some(ToastLevel::Error),
                        cx,
                    );
                }
            }
            return;
        }

        match self.state.self_update.clone() {
            SelfUpdateStatus::ReadyToInstall {
                downloaded_path, ..
            } => {
                if !allow_immediate_restart {
                    self.push_toast(
                        Some("Altair Update Ready"),
                        "Verified Altair update is ready — other queued updates are running first. Use Install & Restart when ready.",
                        Some(ToastLevel::Info),
                        cx,
                    );
                    return;
                }
                match altair_pm::install_downloaded_update_and_relaunch(
                    &downloaded_path,
                    self.state.paths.is_portable,
                ) {
                    Ok(()) => {
                        self.quitting = true;
                        cx.quit();
                    }
                    Err(err) => {
                        let msg = format!("Could not launch updater: {err}");
                        self.state.self_update = SelfUpdateStatus::Failed(msg.clone());
                        self.push_toast(
                            Some("Self-Update Error"),
                            msg,
                            Some(ToastLevel::Error),
                            cx,
                        );
                        cx.notify();
                    }
                }
            }
            SelfUpdateStatus::Available(rel) => {
                self.start_self_update_download(rel, cx);
                self.push_toast(
                    Some("Self-Update Started"),
                    "Downloading & SHA-256 verifying Altair's self-update package.",
                    Some(ToastLevel::Info),
                    cx,
                );
            }
            SelfUpdateStatus::Downloading { .. } => {
                self.push_toast(
                    Some("Self-Update In Progress"),
                    "Altair's verified update package is already downloading.",
                    Some(ToastLevel::Info),
                    cx,
                );
            }
            SelfUpdateStatus::Checking => {
                self.push_toast(
                    Some("Checking for Update"),
                    "Already checking GitHub Releases for Altair's latest verified installer.",
                    Some(ToastLevel::Info),
                    cx,
                );
            }
            SelfUpdateStatus::Idle | SelfUpdateStatus::UpToDate | SelfUpdateStatus::Failed(_) => {
                self.check_for_self_update(true, cx);
                self.push_toast(
                    Some("Altair Self-Update"),
                    "Checking GitHub Releases directly to apply Altair's update safely without interrupting the process.",
                    Some(ToastLevel::Info),
                    cx,
                );
            }
        }
    }

    pub fn refresh_remote_changelog(&self, cx: &mut Context<Self>) {
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let res = http
                .get("https://raw.githubusercontent.com/dcryptoniun/AltairAppStore/main/CHANGELOG.md")
                .timeout(Duration::from_secs(10))
                .send()
                .await
                .ok();
            let text = match res {
                Some(r) if r.status().is_success() => r.text().await.ok(),
                _ => None,
            };
            let _ = tx.send(text);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(Some(md)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.remote_changelog = Some(md);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Probes system availability of WinGet, Scoop, Chocolatey, and Git concurrently.
    pub fn refresh_pm_dependencies(&mut self, cx: &mut Context<Self>) {
        if self.state.checking_pm_deps {
            return;
        }
        altair_pm::set_tool_custom_paths(self.state.settings.tool_custom_paths.clone());
        self.state.checking_pm_deps = true;
        cx.notify();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let statuses = altair_pm::check_package_manager_dependencies().await;
            let _ = tx.send(statuses);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(statuses) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.checking_pm_deps = false;
                    app.state.pm_dependencies = statuses;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Installs or updates a system package manager dependency (`WinGet`, `Scoop`, `Chocolatey`, `Git`).
    pub fn install_or_update_pm_dependency(
        &mut self,
        kind: PackageManagerKind,
        is_update: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.installing_pm_dep.is_some() {
            return;
        }
        self.state.installing_pm_dep = Some(kind);
        let verb = if is_update { "Updating" } else { "Installing" };
        self.set_status_banner(format!("{verb} {}...", kind.display_name()), cx);

        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = altair_pm::install_or_update_package_manager(kind, is_update, &http)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.installing_pm_dep = None;
                    match res {
                        Ok(msg) => {
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Success,
                                if is_update {
                                    "Updated Dependency"
                                } else {
                                    "Installed Dependency"
                                },
                                Some(kind.short_name()),
                                &msg,
                            );
                            app.set_status_banner(msg.clone(), cx);
                            app.push_toast(
                                Some("Package Manager"),
                                msg,
                                Some(ToastLevel::Success),
                                cx,
                            );
                            app.refresh_pm_dependencies(cx);
                            app.refresh_installed_inventory(false, cx);
                        }
                        Err(err) => {
                            let msg = format!(
                                "Failed to {} {}: {err}",
                                if is_update { "update" } else { "install" },
                                kind.display_name()
                            );
                            app.log_audit(
                                AuditCategory::Errors,
                                AuditLevel::Error,
                                "Dependency Setup Failed",
                                Some(kind.short_name()),
                                &err,
                            );
                            app.set_status_banner(msg.clone(), cx);
                            app.push_toast(
                                Some("Package Manager Error"),
                                msg,
                                Some(ToastLevel::Error),
                                cx,
                            );
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Prompts for a custom executable/script path for a package manager or tool dependency.
    pub fn browse_custom_tool_path(
        &mut self,
        kind: PackageManagerKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind.tool_id().is_none() {
            return;
        }
        let prompt = format!("Select executable or script for {}", kind.display_name());
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let clean = path.to_string_lossy().into_owned();
            let _ = this.update_in(window, |app, _, cx| {
                let target = match kind {
                    PackageManagerKind::Winget => &mut app.state.settings.tool_custom_paths.winget,
                    PackageManagerKind::PowerShell7 => {
                        &mut app.state.settings.tool_custom_paths.pwsh7
                    }
                    PackageManagerKind::WindowsPowerShell => return,
                    PackageManagerKind::Scoop => &mut app.state.settings.tool_custom_paths.scoop,
                    PackageManagerKind::Chocolatey => {
                        &mut app.state.settings.tool_custom_paths.chocolatey
                    }
                    PackageManagerKind::Git => &mut app.state.settings.tool_custom_paths.git,
                };
                *target = Some(clean.clone());
                altair_pm::set_tool_custom_paths(app.state.settings.tool_custom_paths.clone());
                app.state.save_settings();
                app.audit_setting_change(&format!("Custom Path: {}", kind.short_name()), &clean);
                app.push_toast(
                    None,
                    format!("Set custom {} path; re-probing...", kind.short_name()),
                    Some(ToastLevel::Success),
                    cx,
                );
                app.refresh_pm_dependencies(cx);
            });
            Some(())
        })
        .detach();
    }

    /// Clears any custom executable override for `kind` and falls back to automatic detection.
    pub fn clear_custom_tool_path(&mut self, kind: PackageManagerKind, cx: &mut Context<Self>) {
        let target = match kind {
            PackageManagerKind::Winget => &mut self.state.settings.tool_custom_paths.winget,
            PackageManagerKind::PowerShell7 => &mut self.state.settings.tool_custom_paths.pwsh7,
            PackageManagerKind::WindowsPowerShell => return,
            PackageManagerKind::Scoop => &mut self.state.settings.tool_custom_paths.scoop,
            PackageManagerKind::Chocolatey => &mut self.state.settings.tool_custom_paths.chocolatey,
            PackageManagerKind::Git => &mut self.state.settings.tool_custom_paths.git,
        };
        *target = None;
        altair_pm::set_tool_custom_paths(self.state.settings.tool_custom_paths.clone());
        self.state.save_settings();
        self.audit_setting_change(
            &format!("Custom Path: {}", kind.short_name()),
            "Cleared (Auto)",
        );
        self.refresh_pm_dependencies(cx);
    }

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
    fn check_pending_update_installer_hosts(&mut self, cx: &mut Context<Self>) {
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
            let eff_id = inst.effective_package_id().to_string();
            let repo_opt = self
                .state
                .settings
                .custom_github_repo_for(&eff_id)
                .or_else(|| self.state.settings.custom_github_repo_for(&inst.id))
                .map(str::to_string)
                .or_else(|| (inst.source == PackageSourceKind::GitHub).then(|| inst.id.clone()));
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
