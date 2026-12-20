use super::super::*;

impl AltairApp {
    /// Toggles favorite status for a `CatalogApp`, persisting to settings and logging audit activity.
    pub fn toggle_favorite_catalog(&mut self, app: &CatalogApp, cx: &mut Context<Self>) {
        let added = self.state.toggle_catalog_favorite(app);
        let msg = if added {
            format!("Added '{}' to Favorites.", app.name)
        } else {
            format!("Removed '{}' from Favorites.", app.name)
        };
        self.log_audit(
            AuditCategory::Packages,
            AuditLevel::Info,
            if added {
                "Added Favorite"
            } else {
                "Removed Favorite"
            },
            Some(&app.name),
            &msg,
        );
        self.push_toast(
            None,
            msg,
            Some(if added {
                ToastLevel::Success
            } else {
                ToastLevel::Info
            }),
            cx,
        );
        cx.notify();
    }

    /// Toggles favorite status for an `InstalledApp`, persisting to settings and logging audit activity.
    pub fn toggle_favorite_installed(&mut self, app: &InstalledApp, cx: &mut Context<Self>) {
        let added = self.state.toggle_installed_favorite(app);
        let msg = if added {
            format!("Added '{}' to Favorites.", app.name)
        } else {
            format!("Removed '{}' from Favorites.", app.name)
        };
        self.log_audit(
            AuditCategory::Packages,
            AuditLevel::Info,
            if added {
                "Added Favorite"
            } else {
                "Removed Favorite"
            },
            Some(&app.name),
            &msg,
        );
        self.push_toast(
            None,
            msg,
            Some(if added {
                ToastLevel::Success
            } else {
                ToastLevel::Info
            }),
            cx,
        );
        cx.notify();
    }

    /// Queues installation for all favorited apps that are not currently installed on this PC.
    pub fn install_missing_favorites(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let missing: Vec<altair_core::FavoriteAppEntry> = self
            .state
            .uninstalled_favorites()
            .into_iter()
            .cloned()
            .collect();
        let mut queued = 0usize;
        for fav in missing {
            let Some(source) = fav.preferred_source else {
                continue;
            };
            let Some(pkg_id) = fav.package_id.filter(|s| !s.trim().is_empty()) else {
                continue;
            };
            if source == PackageSourceKind::Unknown {
                continue;
            }
            self.enqueue_package_op(
                fav.catalog_slug,
                pkg_id,
                fav.display_name,
                source,
                QueueTaskKind::Install,
                false,
                window,
                cx,
            );
            queued += 1;
        }
        if queued > 0 {
            self.push_toast(
                Some("Favorites"),
                format!("Queued {queued} missing favorite app(s) for install."),
                Some(ToastLevel::Success),
                cx,
            );
        } else {
            self.push_toast(
                Some("Favorites"),
                "All favorited apps with a known package source are already installed.",
                Some(ToastLevel::Info),
                cx,
            );
        }
        cx.notify();
    }

    /// Exports the user's favorited apps as a reusable `.toml` reinstall bundle.
    pub fn export_favorites_bundle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.settings.favorite_apps.is_empty() {
            self.push_toast(
                None,
                "Add at least one favorite app before exporting a bundle.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        let bundle =
            AltairBundle::from_favorites("Altair Favorites", &self.state.settings.favorite_apps);
        let toml_text = match bundle.to_toml() {
            Ok(t) => t,
            Err(err) => {
                self.push_toast(
                    None,
                    format!("Failed to serialize favorites bundle: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
                return;
            }
        };
        let path_rx = cx.prompt_for_new_path(&self.state.paths.packs_dir(), Some("favorites.toml"));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(dest))) = path_rx.await else {
                return;
            };
            match std::fs::write(&dest, toml_text) {
                Ok(()) => {
                    let _ = this.update(cx, |app, cx| {
                        app.push_toast(
                            Some("Favorites Exported"),
                            format!("Saved favorites bundle to {}", dest.display()),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |app, cx| {
                        app.push_toast(
                            None,
                            format!("Export failed: {err}"),
                            Some(ToastLevel::Error),
                            cx,
                        );
                    });
                }
            }
        })
        .detach();
    }

    /// Computes live disk usage of Altair's local cache directories asynchronously.
    pub fn refresh_cache_usage(&mut self, cx: &mut Context<Self>) {
        let dirs = [
            self.state.paths.icons_cache_dir(),
            self.state.paths.screenshots_cache_dir(),
            self.state.paths.cache_dir.clone(),
        ];
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let bytes = tokio::task::spawn_blocking(move || {
                dirs.iter().fold(0u64, |acc, d| acc + dir_size_bytes(d))
            })
            .await
            .unwrap_or(0);
            let _ = tx.send(bytes);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(bytes) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.cache_usage_bytes = Some(bytes);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Runs a dry-run test of either the `"pre"` or `"post"` PowerShell hook input buffer
    /// against dummy `ALTAIR_*` environment variables and displays the output inline.
    pub fn test_install_hook(&mut self, phase: &'static str, cx: &mut Context<Self>) {
        if self.state.testing_hook {
            return;
        }
        let script = if phase == "pre" {
            self.pre_hook_input.read(cx).value().trim().to_string()
        } else {
            self.post_hook_input.read(cx).value().trim().to_string()
        };
        if script.is_empty() {
            self.state.hook_test_output = Some((
                false,
                format!("Enter a {phase}-operation command before running a dry-run test."),
            ));
            cx.notify();
            return;
        }
        self.state.testing_hook = true;
        self.state.hook_test_output = None;
        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let timeout_secs = self.state.settings.sanitized_hook_timeout_secs();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res =
                altair_pm::dry_run_install_hook(&script, phase, prefer_pwsh7, timeout_secs).await;
            let _ = tx.send(res);
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.testing_hook = false;
                    match res {
                        Ok(out) => {
                            let code = out
                                .exit_code
                                .map(|c| c.to_string())
                                .unwrap_or_else(|| "?".to_string());
                            let mut parts = vec![format!("[{phase}] exit {code}")];
                            if !out.stdout.is_empty() {
                                parts.push(format!("stdout: {}", out.stdout));
                            }
                            if !out.stderr.is_empty() {
                                parts.push(format!("stderr: {}", out.stderr));
                            }
                            app.state.hook_test_output = Some((out.success, parts.join(" • ")));
                        }
                        Err(err) => {
                            app.state.hook_test_output = Some((false, format!("[{phase}] {err}")));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Tests connectivity for the configured proxy URL asynchronously without blocking the UI.
    pub fn test_proxy_connectivity(&mut self, cx: &mut Context<Self>) {
        let raw = self.proxy_url_input.read(cx).value().trim().to_string();
        let http = crate::state::build_http_client((!raw.is_empty()).then_some(raw.as_str()));
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = tokio::time::timeout(
                Duration::from_secs(10),
                http.get("https://api.github.com/zen").send(),
            )
            .await;
            let _ = tx.send(res);
        });
        self.push_toast(
            Some("Proxy Check"),
            "Testing connectivity to api.github.com...",
            Some(ToastLevel::Info),
            cx,
        );
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| match res {
                    Ok(Ok(resp)) if resp.status().is_success() => {
                        app.push_toast(
                            Some("Proxy Check"),
                            format!("Connection succeeded (HTTP {}).", resp.status().as_u16()),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    }
                    Ok(Ok(resp)) => {
                        app.push_toast(
                            Some("Proxy Check"),
                            format!("Server responded with HTTP {}.", resp.status().as_u16()),
                            Some(ToastLevel::Warning),
                            cx,
                        );
                    }
                    Ok(Err(err)) => {
                        app.push_toast(
                            Some("Proxy Check Failed"),
                            format!("{err}"),
                            Some(ToastLevel::Error),
                            cx,
                        );
                    }
                    Err(_) => {
                        app.push_toast(
                            Some("Proxy Check Failed"),
                            "Request timed out after 10s.",
                            Some(ToastLevel::Error),
                            cx,
                        );
                    }
                });
            }
        })
        .detach();
    }
}
