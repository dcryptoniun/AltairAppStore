use super::*;
use altair_core::{CustomAppEntry, CustomScanFolder};

impl AltairApp {
    /// Re-enumerates connected fixed and removable drives cleanly.
    pub fn refresh_detected_drives(&mut self, cx: &mut Context<Self>) {
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let drives = tokio::task::spawn_blocking(altair_pm::list_available_drives)
                .await
                .unwrap_or_default();
            let _ = tx.send(drives);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(drives) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let count = drives.len();
                    app.state.detected_drives = drives;
                    app.push_toast(
                        Some("Drives Refreshed"),
                        format!("Detected {count} available drive(s)."),
                        Some(ToastLevel::Info),
                        cx,
                    );
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Saves the global default custom install root directory from the Settings input.
    pub fn save_global_custom_install_dir(&mut self, cx: &mut Context<Self>) {
        let raw = self
            .custom_install_dir_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if raw.is_empty() {
            self.state.settings.custom_install_dir = None;
            self.state.save_settings();
            self.audit_setting_change("Default Custom Install Dir", "Cleared");
            self.push_toast(
                None,
                "Cleared default custom install directory.",
                Some(ToastLevel::Info),
                cx,
            );
            cx.notify();
            return;
        }
        match altair_pm::validate_custom_folder_path(&raw) {
            Ok(path) => {
                let clean = path.to_string_lossy().into_owned();
                self.state.settings.custom_install_dir = Some(clean.clone());
                self.state.save_settings();
                self.audit_setting_change("Default Custom Install Dir", &clean);
                self.push_toast(
                    None,
                    format!("Default install root set to {clean}"),
                    Some(ToastLevel::Success),
                    cx,
                );
                if self.state.settings.scan_custom_dir_subfolders {
                    self.refresh_installed_inventory(true, cx);
                } else {
                    cx.notify();
                }
            }
            Err(msg) => {
                self.push_toast(Some("Invalid Folder"), msg, Some(ToastLevel::Error), cx);
            }
        }
    }

    /// Opens a native Windows folder picker for the global default custom install root.
    pub fn pick_global_custom_install_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Default Custom Install Root".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let _ = this.update_in(window, |app, win, cx| {
                let raw = path.to_string_lossy().into_owned();
                let valid = match altair_pm::validate_custom_folder_path(&raw) {
                    Ok(v) => v,
                    Err(msg) => {
                        app.push_toast(Some("Invalid Folder"), msg, Some(ToastLevel::Error), cx);
                        return;
                    }
                };
                let p_str = valid.to_string_lossy().into_owned();
                app.custom_install_dir_input
                    .update(cx, |inp, cx| inp.set_value(p_str.clone(), win, cx));
                app.state.settings.custom_install_dir = Some(p_str.clone());
                app.state.save_settings();
                app.audit_setting_change("Default Custom Install Dir", &p_str);
                app.push_toast(
                    None,
                    format!("Default install root set to {p_str}"),
                    Some(ToastLevel::Success),
                    cx,
                );
                if app.state.settings.scan_custom_dir_subfolders {
                    app.refresh_installed_inventory(true, cx);
                } else {
                    cx.notify();
                }
            });
            Some(())
        })
        .detach();
    }

    /// Saves the custom portable root override from the Settings input.
    pub fn save_portable_custom_root(&mut self, cx: &mut Context<Self>) {
        let raw = self.portable_root_input.read(cx).value().trim().to_string();
        if raw.is_empty() {
            self.state.settings.portable_custom_root = None;
            self.state.save_settings();
            self.audit_setting_change("Custom Portable Root", "Reset to default");
            self.push_toast(
                None,
                "Reset portable root to default (%LOCALAPPDATA%\\Programs\\AltairPortable).",
                Some(ToastLevel::Info),
                cx,
            );
            cx.notify();
            return;
        }
        match altair_pm::validate_custom_folder_path(&raw) {
            Ok(path) => {
                let clean = path.to_string_lossy().into_owned();
                self.state.settings.portable_custom_root = Some(clean.clone());
                self.state.save_settings();
                self.audit_setting_change("Custom Portable Root", &clean);
                self.push_toast(
                    None,
                    format!("Custom portable root set to {clean}"),
                    Some(ToastLevel::Success),
                    cx,
                );
                self.refresh_installed_inventory(true, cx);
            }
            Err(msg) => {
                self.push_toast(Some("Invalid Folder"), msg, Some(ToastLevel::Error), cx);
            }
        }
    }

    /// Opens a native Windows folder picker for the custom portable root override.
    pub fn pick_portable_custom_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Custom Portable Apps Root".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let _ = this.update_in(window, |app, win, cx| {
                let raw = path.to_string_lossy().into_owned();
                let valid = match altair_pm::validate_custom_folder_path(&raw) {
                    Ok(v) => v,
                    Err(msg) => {
                        app.push_toast(Some("Invalid Folder"), msg, Some(ToastLevel::Error), cx);
                        return;
                    }
                };
                let p_str = valid.to_string_lossy().into_owned();
                app.portable_root_input
                    .update(cx, |inp, cx| inp.set_value(p_str.clone(), win, cx));
                app.state.settings.portable_custom_root = Some(p_str.clone());
                app.state.save_settings();
                app.audit_setting_change("Custom Portable Root", &p_str);
                app.push_toast(
                    None,
                    format!("Custom portable root set to {p_str}"),
                    Some(ToastLevel::Success),
                    cx,
                );
                app.refresh_installed_inventory(true, cx);
            });
            Some(())
        })
        .detach();
    }

    /// Adds a custom scan folder from the Settings text inputs and optionally rescans Library.
    pub fn add_custom_scan_folder_from_inputs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw_path = self
            .custom_scan_folder_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let raw_label = self
            .custom_scan_label_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let valid_path = match altair_pm::validate_custom_folder_path(&raw_path) {
            Ok(p) => p,
            Err(msg) => {
                self.push_toast(Some("Invalid Folder"), msg, Some(ToastLevel::Error), cx);
                return;
            }
        };
        let label = (!raw_label.is_empty()).then_some(raw_label);
        let overlap_note = altair_pm::detect_overlapping_custom_root(
            &self.state.settings.custom_scan_folders,
            &valid_path,
        );
        let p_str = valid_path.to_string_lossy().into_owned();
        let added = self
            .state
            .settings
            .add_custom_scan_folder(CustomScanFolder::new(p_str.clone(), label));
        self.state.save_settings();
        self.custom_scan_folder_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.custom_scan_label_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.audit_setting_change("Custom Scan Folder Added", &p_str);
        let body = match overlap_note {
            Some(note) => format!("Configured {p_str}. Note: {note}"),
            None => format!("Now scanning {p_str} for apps."),
        };
        self.push_toast(
            Some(if added {
                "Scan Folder Added"
            } else {
                "Scan Folder Updated"
            }),
            body,
            Some(ToastLevel::Success),
            cx,
        );
        self.refresh_installed_inventory(true, cx);
    }

    /// Opens a native Windows folder picker to add a custom scan folder (supports multi-select!).
    pub fn pick_and_add_custom_scan_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some("Select Custom Folder(s) to Scan for Apps".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let paths = rx.await.ok()?.ok()??;
            if paths.is_empty() {
                return Some(());
            }
            let _ = this.update_in(window, |app, _, cx| {
                let mut added = 0usize;
                let mut updated = 0usize;
                let mut overlapped = 0usize;
                let mut skipped = 0usize;
                let mut last_err = None;
                for path in paths {
                    let p_str = path.to_string_lossy().into_owned();
                    match altair_pm::validate_custom_folder_path(&p_str) {
                        Ok(valid) => {
                            if altair_pm::detect_overlapping_custom_root(
                                &app.state.settings.custom_scan_folders,
                                &valid,
                            )
                            .is_some()
                            {
                                overlapped += 1;
                            }
                            let label = valid
                                .file_name()
                                .and_then(|n| n.to_str())
                                .filter(|s| !s.trim().is_empty())
                                .map(str::to_string);
                            if app
                                .state
                                .settings
                                .add_custom_scan_folder(CustomScanFolder::new(
                                    valid.to_string_lossy().into_owned(),
                                    label,
                                ))
                            {
                                added += 1;
                            } else {
                                updated += 1;
                            }
                        }
                        Err(msg) => {
                            skipped += 1;
                            last_err = Some(msg);
                        }
                    }
                }
                if added > 0 || updated > 0 {
                    app.state.save_settings();
                    app.audit_setting_change(
                        "Custom Scan Folders Updated",
                        &format!(
                            "{added} added, {updated} already present/updated, {skipped} skipped"
                        ),
                    );
                    let mut parts = Vec::new();
                    if added > 0 {
                        parts.push(format!("{added} added"));
                    }
                    if updated > 0 {
                        parts.push(format!("{updated} updated/already present"));
                    }
                    if overlapped > 0 {
                        parts.push(format!("{overlapped} nested/overlapping"));
                    }
                    if skipped > 0 {
                        parts.push(format!(
                            "{skipped} rejected ({})",
                            last_err.unwrap_or("invalid path")
                        ));
                    }
                    app.push_toast(
                        Some("Custom Scan Folders"),
                        format!("{} — rescanning Library.", parts.join(", ")),
                        Some(if skipped > 0 || overlapped > 0 {
                            ToastLevel::Warning
                        } else {
                            ToastLevel::Success
                        }),
                        cx,
                    );
                    app.refresh_installed_inventory(true, cx);
                } else if let Some(err) = last_err {
                    app.push_toast(Some("Invalid Folder"), err, Some(ToastLevel::Error), cx);
                }
            });
            Some(())
        })
        .detach();
    }

    /// Opens a native Windows folder picker to register a single custom portable/app folder directly in Library.
    pub fn pick_and_add_custom_app_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select App Folder to Add to Library".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let _ = this.update_in(window, |app, _, cx| {
                let p_str = path.to_string_lossy().into_owned();
                let valid = match altair_pm::validate_custom_folder_path(&p_str) {
                    Ok(v) => v,
                    Err(msg) => {
                        app.push_toast(Some("Invalid Folder"), msg, Some(ToastLevel::Error), cx);
                        return;
                    }
                };
                let (hint_name, hint_pub, hint_ver) = altair_pm::read_folder_metadata_hint(&valid);
                let name = hint_name.unwrap_or_else(|| {
                    valid
                        .file_name()
                        .and_then(|n| n.to_str())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("Custom App")
                        .to_string()
                });
                let exe_path = altair_pm::find_primary_portable_exe(&valid, &name)
                    .map(|p| p.to_string_lossy().into_owned());
                let loc = valid.to_string_lossy().into_owned();
                let entry = CustomAppEntry {
                    id: String::new(),
                    name: name.clone(),
                    install_location: loc.clone(),
                    exe_path,
                    publisher: hint_pub.unwrap_or_else(|| "Custom Folder".to_string()),
                    version: hint_ver.unwrap_or_default(),
                    github_repo: None,
                    winget_id: None,
                    preserve_data_patterns: Vec::new(),
                    added_at_utc: Utc::now().to_rfc3339(),
                };
                app.state.settings.upsert_custom_app(entry);
                app.state.save_settings();
                app.audit_setting_change("Added Custom App Folder", &loc);
                app.push_toast(
                    Some("Custom App Added"),
                    format!("Pinned '{name}' ({loc}) in Library — rescanning now."),
                    Some(ToastLevel::Success),
                    cx,
                );
                app.refresh_installed_inventory(true, cx);
            });
            Some(())
        })
        .detach();
    }

    /// Opens a native folder picker for App Detail's per-app custom install location field.
    pub fn pick_detail_custom_location(
        &mut self,
        package_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Custom Install Folder for This App".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let _ = this.update_in(window, |app, win, cx| {
                let raw = path.to_string_lossy().into_owned();
                let valid = match altair_pm::validate_custom_folder_path(&raw) {
                    Ok(v) => v,
                    Err(msg) => {
                        app.push_toast(Some("Invalid Folder"), msg, Some(ToastLevel::Error), cx);
                        return;
                    }
                };
                let p_str = valid.to_string_lossy().into_owned();
                app.detail_location_input
                    .update(cx, |inp, cx| inp.set_value(p_str.clone(), win, cx));
                app.save_detail_package_options(
                    &package_id,
                    |o| {
                        o.custom_location = Some(p_str.clone());
                        o.lock_location = true;
                    },
                    None,
                    cx,
                );
                app.push_toast(
                    Some("Location Locked"),
                    format!("Future installs & updates for {package_id} will use {p_str}."),
                    Some(ToastLevel::Success),
                    cx,
                );
            });
            Some(())
        })
        .detach();
    }

    /// Toggles locking an app's current `install_location` so updates never move it.
    pub fn toggle_lock_app_location(
        &mut self,
        package_id: &str,
        install_location: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let currently_locked = self
            .state
            .settings
            .package_options_for(package_id)
            .is_some_and(|o| o.lock_location);
        if currently_locked {
            let mut opts = self
                .state
                .settings
                .package_options_for(package_id)
                .cloned()
                .unwrap_or_default();
            opts.lock_location = false;
            self.state.settings.set_package_options(package_id, opts);
            self.state.save_settings();
            self.audit_setting_change("Unlocked App Location", package_id);
            self.push_toast(
                None,
                format!("Unlocked custom install location for {package_id}."),
                Some(ToastLevel::Info),
                cx,
            );
        } else if let Some(loc) =
            install_location.and_then(altair_core::AltairSettings::normalize_location_path)
        {
            if !altair_core::AltairSettings::is_valid_custom_path_syntax(&loc) {
                self.push_toast(
                    Some("Invalid Folder"),
                    "Enter a full absolute path (e.g. D:\\Apps\\MyApp) before locking.",
                    Some(ToastLevel::Warning),
                    cx,
                );
                return;
            }
            self.state
                .settings
                .remember_package_location(package_id, &loc, true);
            self.state.save_settings();
            self.audit_setting_change("Locked App Location", &loc);
            self.push_toast(
                Some("Location Locked"),
                format!("Updates for {package_id} will stay inside {loc}."),
                Some(ToastLevel::Success),
                cx,
            );
        } else {
            self.push_toast(
                Some("No Folder Set"),
                "Enter or browse for a custom install folder first to lock this app's location.",
                Some(ToastLevel::Info),
                cx,
            );
        }
        cx.notify();
    }

    /// Opens the pre-update portable backups folder in Windows Explorer.
    pub fn open_portable_backups_folder(&mut self, cx: &mut Context<Self>) {
        let base =
            altair_core::resolve_backup_dir(&self.state.settings, &self.state.paths.data_dir);
        let sub = base.join("portable-pre-update");
        if let Err(err) = std::fs::create_dir_all(&sub) {
            self.push_toast(
                Some("Backup Folder"),
                format!("Could not open backup folder: {err}"),
                Some(ToastLevel::Error),
                cx,
            );
            return;
        }
        cx.open_with_system(&sub);
    }

    /// Adds a folder-name exclusion pattern for multi-drive scanning.
    pub fn add_scan_exclude_pattern_from_input(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pat = self.scan_exclude_input.read(cx).value().trim().to_string();
        if pat.is_empty() {
            return;
        }
        if !self
            .state
            .settings
            .scan_exclude_patterns
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&pat))
        {
            self.state.settings.scan_exclude_patterns.push(pat.clone());
            self.state.save_settings();
            self.audit_setting_change("Added Scan Exclude Pattern", &pat);
        }
        self.scan_exclude_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.notify();
    }

    /// Adds a data/config preservation pattern for in-place portable updates.
    pub fn add_preserve_data_pattern_from_input(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pat = self
            .preserve_pattern_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if pat.is_empty() {
            return;
        }
        if !self
            .state
            .settings
            .portable_preserve_data_patterns
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&pat))
        {
            self.state
                .settings
                .portable_preserve_data_patterns
                .push(pat.clone());
            self.state.save_settings();
            self.audit_setting_change("Added Data Preserve Pattern", &pat);
        }
        self.preserve_pattern_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.notify();
    }
}
