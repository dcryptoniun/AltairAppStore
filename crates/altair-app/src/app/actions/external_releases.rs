use super::super::*;
use altair_core::TrackedExternalApp;
use altair_pm::{
    ExternalDownloadMode, ExternalReleaseInfo, ExternalReleaseSource,
    download_external_release_asset, extract_github_portable_zip_preserving,
    fetch_external_release, pick_preferred_windows_asset,
};

fn build_tracked_id(source: ExternalReleaseSource, norm_target: &str) -> String {
    format!("{}::{}", source.slug(), norm_target.to_ascii_lowercase())
}

fn default_display_name(source: ExternalReleaseSource, target: &str) -> String {
    if source == ExternalReleaseSource::Dolphin {
        if target.to_ascii_lowercase().contains("release") {
            "Dolphin Emulator (Release)".to_string()
        } else {
            "Dolphin Emulator (Beta)".to_string()
        }
    } else {
        target
            .rsplit('/')
            .next()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(target)
            .to_string()
    }
}

fn apply_release_info(
    entry: &mut TrackedExternalApp,
    info: &ExternalReleaseInfo,
    preferred_substr: Option<&str>,
) {
    entry.target = info.target.clone();
    entry.latest_version = Some(info.version.clone());
    entry.latest_published_at = info.published_at.clone();
    entry.latest_page_url = info.page_url.clone();
    entry.latest_notes = info.notes.clone();
    entry.browser_only = info.download_mode == ExternalDownloadMode::BrowserOnly;
    if let Some(asset) = pick_preferred_windows_asset(info, preferred_substr) {
        entry.latest_asset_name = Some(asset.name.clone());
        entry.latest_asset_url = Some(asset.url.clone());
    } else {
        entry.latest_asset_name = None;
        entry.latest_asset_url = None;
    }
    entry.last_checked_at = Some(chrono::Local::now().format("%Y-%m-%d %H:%M").to_string());
    entry.last_error = None;
}

impl AltairApp {
    /// Adds a new GitLab, Gitea/Codeberg, itch.io, or Dolphin release entry and immediately checks it online.
    pub fn add_and_check_external_release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.external_adding {
            return;
        }
        let source = self.state.external_source_selected;
        let raw_target = self
            .external_target_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let target = if raw_target.is_empty() && source == ExternalReleaseSource::Dolphin {
            "beta".to_string()
        } else {
            raw_target
        };
        if target.is_empty() {
            self.push_toast(
                Some("External Release Sources"),
                match source {
                    ExternalReleaseSource::GitLab => {
                        "Enter a GitLab path like group/project or host/group/project."
                    }
                    ExternalReleaseSource::Gitea => {
                        "Enter a Codeberg/Gitea repo like codeberg.org/owner/repo."
                    }
                    ExternalReleaseSource::ItchIo => {
                        "Enter an itch.io page like creator.itch.io/game."
                    }
                    ExternalReleaseSource::Dolphin => "Enter 'beta' or 'release'.",
                },
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        let typed_name = self.external_name_input.read(cx).value().trim().to_string();
        let asset_raw = self
            .external_asset_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let preferred_asset = (!asset_raw.is_empty()).then_some(asset_raw);

        self.state.external_adding = true;
        cx.notify();

        let http = self.state.http.clone();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let target_bg = target.clone();
        let pref_bg = preferred_asset.clone();
        rt.spawn(async move {
            let res = fetch_external_release(&http, source, &target_bg, pref_bg.as_deref()).await;
            let _ = tx.send(res);
        });

        cx.spawn_in(window, async move |this, window| {
            let Ok(res) = rx.await else {
                let _ = this.update_in(window, |app, _, cx| {
                    app.state.external_adding = false;
                    cx.notify();
                });
                return;
            };
            let _ = this.update_in(window, |app, win, cx| {
                app.state.external_adding = false;
                match res {
                    Ok(info) => {
                        let id = build_tracked_id(source, &info.target);
                        let name = if typed_name.is_empty() {
                            default_display_name(source, &info.target)
                        } else {
                            typed_name.clone()
                        };
                        let existing_inst = app
                            .state
                            .settings
                            .tracked_external_apps
                            .iter()
                            .find(|e| e.id.eq_ignore_ascii_case(&id))
                            .and_then(|e| e.installed_version.clone());
                        let existing_loc = app
                            .state
                            .settings
                            .tracked_external_apps
                            .iter()
                            .find(|e| e.id.eq_ignore_ascii_case(&id))
                            .and_then(|e| e.install_location.clone());
                        let mut entry = TrackedExternalApp {
                            id,
                            name: name.clone(),
                            source: source.slug().to_string(),
                            target: info.target.clone(),
                            installed_version: existing_inst,
                            latest_version: None,
                            latest_published_at: None,
                            latest_page_url: None,
                            latest_asset_name: None,
                            latest_asset_url: None,
                            latest_notes: None,
                            preferred_asset_substr: preferred_asset.clone(),
                            install_location: existing_loc,
                            browser_only: info.download_mode == ExternalDownloadMode::BrowserOnly,
                            last_checked_at: None,
                            last_error: None,
                        };
                        apply_release_info(&mut entry, &info, preferred_asset.as_deref());
                        let added = app.state.settings.upsert_tracked_external_app(entry);
                        app.state.save_settings();
                        app.external_target_input.update(cx, |i, cx| {
                            i.set_value(String::new(), win, cx);
                        });
                        app.external_name_input.update(cx, |i, cx| {
                            i.set_value(String::new(), win, cx);
                        });
                        app.external_asset_input.update(cx, |i, cx| {
                            i.set_value(String::new(), win, cx);
                        });
                        app.audit_setting_change(
                            if added {
                                "External Source Added"
                            } else {
                                "External Source Updated"
                            },
                            &format!("[{}] {} ({})", source.display_name(), name, info.version),
                        );
                        app.push_toast(
                            Some(if added {
                                "Tracking External Release"
                            } else {
                                "Updated External Release"
                            }),
                            format!(
                                "{} ({}) — latest version {}.",
                                name,
                                source.display_name(),
                                info.version
                            ),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    }
                    Err(err) => {
                        app.push_toast(
                            Some("External Release Check Failed"),
                            err.to_string(),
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

    /// Re-checks a single tracked external release entry against its upstream host.
    pub fn check_external_release(&mut self, id: String, cx: &mut Context<Self>) {
        if self.state.external_busy_ids.contains(&id) {
            return;
        }
        let Some(entry) = self
            .state
            .settings
            .tracked_external_apps
            .iter()
            .find(|e| e.id == id)
            .cloned()
        else {
            return;
        };
        let Ok(source) = ExternalReleaseSource::parse_cli(&entry.source) else {
            return;
        };
        self.state.external_busy_ids.insert(id.clone());
        cx.notify();

        let http = self.state.http.clone();
        let rt = self.state.runtime.clone();
        let target = entry.target.clone();
        let pref = entry.preferred_asset_substr.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = fetch_external_release(&http, source, &target, pref.as_deref()).await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                let _ = this.update(cx, |app, cx| {
                    app.state.external_busy_ids.remove(&id);
                    cx.notify();
                });
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.external_busy_ids.remove(&id);
                let mut msg = None;
                if let Some(slot) = app
                    .state
                    .settings
                    .tracked_external_apps
                    .iter_mut()
                    .find(|e| e.id == id)
                {
                    match res {
                        Ok(info) => {
                            let pref_opt = slot.preferred_asset_substr.clone();
                            apply_release_info(slot, &info, pref_opt.as_deref());
                            if slot.has_update() {
                                msg = Some((
                                    ToastLevel::Info,
                                    format!("{} update available: {}", slot.name, info.version),
                                ));
                            }
                        }
                        Err(err) => {
                            slot.last_error = Some(err.to_string());
                            slot.last_checked_at =
                                Some(chrono::Local::now().format("%Y-%m-%d %H:%M").to_string());
                            msg = Some((
                                ToastLevel::Warning,
                                format!("Could not check '{}': {err}", slot.name),
                            ));
                        }
                    }
                }
                app.state.save_settings();
                if let Some((lvl, body)) = msg {
                    app.push_toast(Some("External Release"), body, Some(lvl), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Re-checks every tracked external release entry.
    pub fn check_all_external_releases(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = self
            .state
            .settings
            .tracked_external_apps
            .iter()
            .map(|e| e.id.clone())
            .collect();
        for id in ids {
            self.check_external_release(id, cx);
        }
    }

    /// Downloads (and for `.zip`, extracts preserving user data) the latest Windows asset for
    /// a tracked GitLab, Gitea/Codeberg, or Dolphin entry. For `itch.io` browser-only entries,
    /// safely opens the verified HTTPS release page in the default browser.
    pub fn download_or_open_external_release(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(entry) = self
            .state
            .settings
            .tracked_external_apps
            .iter()
            .find(|e| e.id == id)
            .cloned()
        else {
            return;
        };
        if entry.browser_only || entry.latest_asset_url.is_none() {
            if let Some(page) = entry.latest_page_url.as_deref()
                && altair_pm::validate_external_https_url(page).is_ok()
            {
                cx.open_url(page);
            } else {
                self.push_toast(
                    Some("External Release"),
                    "No direct download asset or release page URL is available yet. Click Check first.",
                    Some(ToastLevel::Warning),
                    cx,
                );
            }
            return;
        }
        if self.state.external_busy_ids.contains(&id) {
            return;
        }
        let asset_url = entry.latest_asset_url.clone().unwrap_or_default();
        let asset_name = entry
            .latest_asset_name
            .clone()
            .unwrap_or_else(|| format!("{}.bin", altair_core::sanitize_pack_slug(&entry.name)));
        let dl_dir = self.state.paths.cache_dir.join("external-downloads");
        let portable_root = self
            .state
            .settings
            .resolve_portable_root_override()
            .unwrap_or_else(altair_pm::default_portable_root);
        let install_dir = entry
            .install_location
            .as_deref()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| portable_root.join(altair_core::sanitize_pack_slug(&entry.name)));
        let preserve = self.state.settings.portable_preserve_data_patterns.clone();
        let latest_ver = entry.latest_version.clone();
        let app_name = entry.name.clone();

        self.state.external_busy_ids.insert(id.clone());
        self.push_toast(
            Some("Downloading Release"),
            format!("Downloading {asset_name} for {app_name}..."),
            Some(ToastLevel::Info),
            cx,
        );
        cx.notify();

        let http = self.state.http.clone();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res: anyhow::Result<(std::path::PathBuf, Option<std::path::PathBuf>)> = async {
                let downloaded =
                    download_external_release_asset(&http, &asset_url, &dl_dir, &asset_name)
                        .await?;
                let is_zip = downloaded
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
                if is_zip {
                    let dl_bg = downloaded.clone();
                    let dest_bg = install_dir.clone();
                    tokio::task::spawn_blocking(move || {
                        extract_github_portable_zip_preserving(&dl_bg, &dest_bg, &preserve)
                    })
                    .await
                    .map_err(|e| anyhow::anyhow!("Extract task failed: {e}"))??;
                    Ok((downloaded, Some(install_dir)))
                } else {
                    Ok((downloaded, None))
                }
            }
            .await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                let _ = this.update(cx, |app, cx| {
                    app.state.external_busy_ids.remove(&id);
                    cx.notify();
                });
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.external_busy_ids.remove(&id);
                match res {
                    Ok((file_path, Some(extracted_dir))) => {
                        if let Some(slot) = app
                            .state
                            .settings
                            .tracked_external_apps
                            .iter_mut()
                            .find(|e| e.id == id)
                        {
                            slot.installed_version = latest_ver.clone();
                            slot.install_location = Some(extracted_dir.display().to_string());
                            slot.last_error = None;
                        }
                        app.state.save_settings();
                        app.push_toast(
                            Some("External App Updated"),
                            format!(
                                "Extracted {} → {} (user data preserved).",
                                file_path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("archive"),
                                extracted_dir.display()
                            ),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    }
                    Ok((file_path, None)) => {
                        let is_7z = file_path
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("7z"));
                        if is_7z {
                            if let Some(parent) = file_path.parent() {
                                cx.open_with_system(parent);
                            }
                            app.push_toast(
                                Some("Archive Downloaded"),
                                format!(
                                    "Saved {} — extract manually with 7-Zip / NanaZip, then click Mark Installed.",
                                    file_path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("archive.7z")
                                ),
                                Some(ToastLevel::Info),
                                cx,
                            );
                        } else {
                            cx.open_with_system(&file_path);
                            app.push_toast(
                                Some("Installer Downloaded"),
                                format!(
                                    "Launched {} — click Mark Installed after setup finishes.",
                                    file_path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("installer")
                                ),
                                Some(ToastLevel::Success),
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        if let Some(slot) = app
                            .state
                            .settings
                            .tracked_external_apps
                            .iter_mut()
                            .find(|e| e.id == id)
                        {
                            slot.last_error = Some(err.to_string());
                        }
                        app.state.save_settings();
                        app.push_toast(
                            Some("External Download Failed"),
                            format!("{app_name}: {err}"),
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

    /// Marks the entry's current `latest_version` as installed locally.
    pub fn mark_external_release_installed(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut toast = None;
        if let Some(slot) = self
            .state
            .settings
            .tracked_external_apps
            .iter_mut()
            .find(|e| e.id == id)
            && let Some(ver) = slot.latest_version.clone()
        {
            slot.installed_version = Some(ver.clone());
            toast = Some(format!("Recorded '{}' as installed ({ver}).", slot.name));
        }
        if let Some(msg) = toast {
            self.state.save_settings();
            self.push_toast(Some("External Release"), msg, Some(ToastLevel::Info), cx);
            cx.notify();
        }
    }

    /// Removes a tracked external release entry (leaves any local files untouched).
    pub fn remove_external_release(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.state.settings.remove_tracked_external_app(id) {
            self.state.external_busy_ids.remove(id);
            self.state.save_settings();
            self.push_toast(
                Some("External Release"),
                "Stopped tracking external release (local files untouched).",
                Some(ToastLevel::Info),
                cx,
            );
            cx.notify();
        }
    }
}
