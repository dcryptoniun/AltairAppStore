use super::super::*;

impl AltairApp {
    pub(in crate::app) fn default_pack_dialog_dir(&self) -> std::path::PathBuf {
        std::env::var_os("USERPROFILE")
            .map(std::path::PathBuf::from)
            .map(|p| {
                let dl = p.join("Downloads");
                if dl.is_dir() { dl } else { p }
            })
            .unwrap_or_else(|| self.state.paths.packs_dir())
    }

    pub fn open_new_pack_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.pack_builder_open = true;
        self.state.pack_draft_id = None;
        self.state.pack_draft_apps.clear();
        self.state.pack_builder_query.clear();
        self.pack_name_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.pack_desc_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.pack_search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn edit_custom_pack(&mut self, pack_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pack) = self
            .state
            .custom_packs
            .iter()
            .find(|p| p.file_slug() == pack_id)
            .cloned()
        else {
            return;
        };
        self.state.pack_builder_open = true;
        self.state.pack_draft_id = Some(pack.file_slug());
        self.state.pack_draft_apps = pack.apps;
        self.state.pack_builder_query.clear();
        let name = pack.meta.name;
        let desc = pack.meta.description.unwrap_or_default();
        self.pack_name_input
            .update(cx, |input, cx| input.set_value(name, window, cx));
        self.pack_desc_input
            .update(cx, |input, cx| input.set_value(desc, window, cx));
        self.pack_search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn add_app_to_pack_draft(&mut self, entry: BundleAppEntry, cx: &mut Context<Self>) {
        if !self
            .state
            .pack_draft_apps
            .iter()
            .any(|a| a.package_id.eq_ignore_ascii_case(&entry.package_id))
        {
            self.state.pack_draft_apps.push(entry);
            cx.notify();
        }
    }

    pub fn remove_app_from_pack_draft(&mut self, package_id: &str, cx: &mut Context<Self>) {
        self.state
            .pack_draft_apps
            .retain(|a| !a.package_id.eq_ignore_ascii_case(package_id));
        cx.notify();
    }

    pub fn add_winget_id_to_pack_draft(&mut self, raw_id: &str, cx: &mut Context<Self>) {
        let trimmed = raw_id.trim();
        if trimmed.is_empty() {
            return;
        }
        let name = self
            .state
            .curated_apps
            .iter()
            .find(|a| {
                a.sources
                    .winget
                    .as_deref()
                    .is_some_and(|id| id.eq_ignore_ascii_case(trimmed))
            })
            .map(|a| a.name.clone())
            .unwrap_or_else(|| trimmed.to_string());
        self.add_app_to_pack_draft(
            BundleAppEntry {
                name,
                slug: None,
                source: PackageSourceKind::Winget,
                package_id: trimmed.to_string(),
                version: None,
                pinned: false,
                custom_args: None,
            },
            cx,
        );
    }

    pub fn save_pack_draft(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AltairBundle> {
        let raw_name = self.pack_name_input.read(cx).value().trim().to_string();
        let name = if raw_name.is_empty() {
            "My Custom Pack".to_string()
        } else {
            raw_name
        };
        if self.state.pack_draft_apps.is_empty() {
            self.push_toast(
                None,
                "Add at least one app before saving your pack.",
                Some(ToastLevel::Warning),
                cx,
            );
            return None;
        }
        let desc = self.pack_desc_input.read(cx).value().trim().to_string();
        let pack = AltairBundle::new_custom_pack(
            name,
            (!desc.is_empty()).then_some(desc),
            self.state.pack_draft_id.clone(),
            self.state.pack_draft_apps.clone(),
        );
        match save_custom_pack(&self.state.paths.packs_dir(), &pack) {
            Ok(_) => {
                self.state.custom_packs = load_custom_packs(&self.state.paths.packs_dir());
                self.state.pack_builder_open = false;
                self.state.pack_draft_id = None;
                self.push_toast(
                    None,
                    format!(
                        "Saved custom pack '{}' ({} apps).",
                        pack.meta.name,
                        pack.apps.len()
                    ),
                    Some(ToastLevel::Success),
                    cx,
                );
                cx.notify();
                Some(pack)
            }
            Err(err) => {
                self.push_toast(
                    None,
                    format!("Failed to save custom pack: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
                None
            }
        }
    }

    pub fn delete_custom_pack_by_id(
        &mut self,
        pack_id: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = delete_custom_pack(&self.state.paths.packs_dir(), pack_id) {
            self.push_toast(
                None,
                format!("Failed to delete pack: {err}"),
                Some(ToastLevel::Error),
                cx,
            );
            return;
        }
        self.state.custom_packs = load_custom_packs(&self.state.paths.packs_dir());
        self.push_toast(None, "Removed custom pack.", Some(ToastLevel::Success), cx);
        cx.notify();
    }

    pub fn download_pack_file(
        &mut self,
        pack: AltairBundle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial_dir = self.default_pack_dialog_dir();
        let suggested = format!("{}.toml", pack.file_slug());
        let rx = cx.prompt_for_new_path(&initial_dir, Some(&suggested));
        cx.spawn_in(window, async move |this, window| {
            let mut path = rx.await.ok()?.ok()??;
            if path.extension().is_none() {
                path.set_extension("toml");
            }
            match pack.save_to_file(&path) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let _ = this.update_in(window, |app, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path_str.clone()));
                        app.push_toast(
                            None,
                            format!(
                                "Saved '{}' ({} apps) to {path_str}",
                                pack.meta.name,
                                pack.apps.len()
                            ),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("Failed to save pack file: {err}"),
                            Some(ToastLevel::Error),
                            cx,
                        );
                    });
                }
            }
            Some(())
        })
        .detach();
    }

    pub fn import_pack_file(
        &mut self,
        auto_install: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select Bundle (.toml, UniGetUI .ubundle, .json)".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            match AltairBundle::load_from_file(&path) {
                Ok(mut bundle) => {
                    if bundle.meta.pack_id.is_none() {
                        bundle.meta.pack_id = Some(bundle.file_slug());
                    }
                    let _ = this.update_in(window, |app, win, cx| {
                        let _ = save_custom_pack(&app.state.paths.packs_dir(), &bundle);
                        app.state.custom_packs = load_custom_packs(&app.state.paths.packs_dir());
                        app.state.imported_pack_preview = Some(bundle.clone());
                        let restored_prefs = app.restore_preferences_from_bundle(&bundle);
                        if auto_install {
                            app.install_bundle_apps(&bundle, false, win, cx);
                        } else {
                            let total = bundle.apps.len() + bundle.dev_tools.len();
                            let pref_note = if restored_prefs > 0 {
                                format!(" (+ {restored_prefs} saved preference/override rule(s) restored)")
                            } else {
                                String::new()
                            };
                            app.push_toast(
                                None,
                                format!(
                                    "Imported '{}' ({total} packages){pref_note} — ready to install in one click.",
                                    bundle.meta.name
                                ),
                                Some(ToastLevel::Success),
                                cx,
                            );
                        }
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("Failed to import pack file: {err}"),
                            Some(ToastLevel::Error),
                            cx,
                        );
                    });
                }
            }
            Some(())
        })
        .detach();
    }

    pub fn install_bundle_apps(
        &mut self,
        bundle: &AltairBundle,
        include_installed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut items = Vec::new();
        for entry in bundle.all_entries() {
            let already_installed = self.state.installed.iter().any(|i| {
                i.effective_package_id()
                    .eq_ignore_ascii_case(&entry.package_id)
                    || i.id.eq_ignore_ascii_case(&entry.package_id)
            });
            if include_installed || !already_installed {
                let no_admin = entry
                    .slug
                    .as_deref()
                    .and_then(|s| self.resolve_catalog_app(s))
                    .is_some_and(|a| a.no_admin_required);
                items.push(PendingInstallItem {
                    app_slug: entry.slug.clone(),
                    app_name: entry.name.clone(),
                    package_id: entry.package_id.clone(),
                    source: entry.source,
                    no_admin_required: no_admin,
                    custom_args: entry.custom_args.clone(),
                    version: entry.version.clone(),
                });
            }
        }
        let queued = items.len();
        if queued == 0 {
            self.push_toast(
                None,
                format!("All apps in '{}' are already installed.", bundle.meta.name),
                Some(ToastLevel::Info),
                cx,
            );
        } else {
            self.enqueue_detected_installs(items, window, cx);
            self.navigate(Screen::Queue, cx);
        }
    }

    pub fn export_pc_bundle(
        &mut self,
        only_selected: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let apps: Vec<_> = if only_selected && !self.state.selected_library_ids.is_empty() {
            self.state
                .installed
                .iter()
                .filter(|a| {
                    let key = a.effective_package_id();
                    self.state.selected_library_ids.contains(key)
                })
                .cloned()
                .collect()
        } else {
            self.state.installed.clone()
        };
        let bundle = AltairBundle::from_installed("Altair PC Snapshot", &apps);
        let initial_dir = self.default_pack_dialog_dir();
        let rx = cx.prompt_for_new_path(&initial_dir, Some("altair-pc-snapshot.toml"));
        cx.spawn_in(window, async move |this, window| {
            let mut path = rx.await.ok()?.ok()??;
            if path.extension().is_none() {
                path.set_extension("toml");
            }
            match bundle.save_to_file(&path) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let total = bundle.apps.len() + bundle.dev_tools.len();
                    let _ = this.update_in(window, |app, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path_str.clone()));
                        app.push_toast(
                            None,
                            format!("Exported {total} packages to {path_str}"),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("Bundle export failed: {err}"),
                            Some(ToastLevel::Error),
                            cx,
                        );
                    });
                }
            }
            Some(())
        })
        .detach();
    }

    pub(in crate::app) fn selected_or_all_installed_apps(
        &self,
        only_selected: bool,
    ) -> Vec<InstalledApp> {
        if only_selected && !self.state.selected_library_ids.is_empty() {
            self.state
                .installed
                .iter()
                .filter(|a| {
                    let key = a.effective_package_id();
                    self.state.selected_library_ids.contains(key)
                })
                .cloned()
                .collect()
        } else {
            self.state.installed.clone()
        }
    }

    pub fn export_winget_json(
        &mut self,
        only_selected: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let apps = self.selected_or_all_installed_apps(only_selected);
        match altair_pm::export_winget_import_json(&apps) {
            Ok(content) => self.prompt_and_write_text_export(
                "altair-winget-packages.json",
                "json",
                content,
                "WinGet JSON",
                window,
                cx,
            ),
            Err(err) => self.push_toast(
                None,
                format!("WinGet JSON export failed: {err}"),
                Some(ToastLevel::Error),
                cx,
            ),
        }
    }

    pub fn export_powershell_script(
        &mut self,
        only_selected: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let apps = self.selected_or_all_installed_apps(only_selected);
        let content = altair_pm::export_powershell_bootstrap("Altair Provisioning", &apps);
        self.prompt_and_write_text_export(
            "altair-bootstrap.ps1",
            "ps1",
            content,
            "PowerShell Script",
            window,
            cx,
        );
    }

    pub(in crate::app) fn prompt_and_write_text_export(
        &self,
        default_name: &str,
        ext: &'static str,
        content: String,
        label: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial_dir = self.default_pack_dialog_dir();
        let rx = cx.prompt_for_new_path(&initial_dir, Some(default_name));
        cx.spawn_in(window, async move |this, window| {
            let mut path = rx.await.ok()?.ok()??;
            if path.extension().is_none() {
                path.set_extension(ext);
            }
            match std::fs::write(&path, &content) {
                Ok(()) => {
                    let path_str = path.display().to_string();
                    let _ = this.update_in(window, |app, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path_str.clone()));
                        app.push_toast(
                            None,
                            format!("Exported {label} to {path_str}"),
                            Some(ToastLevel::Success),
                            cx,
                        );
                    });
                }
                Err(err) => {
                    let _ = this.update_in(window, |app, _, cx| {
                        app.push_toast(
                            None,
                            format!("{label} export failed: {err}"),
                            Some(ToastLevel::Error),
                            cx,
                        );
                    });
                }
            }
            Some(())
        })
        .detach();
    }

    pub fn ignore_selected_library(&mut self, cx: &mut Context<Self>) {
        let selected_keys: Vec<String> = self.state.selected_library_ids.iter().cloned().collect();
        if selected_keys.is_empty() {
            return;
        }
        let mut added = 0usize;
        for key in &selected_keys {
            if !self
                .state
                .settings
                .ignored_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(key))
            {
                self.state.settings.ignored_packages.push(key.clone());
                added += 1;
            }
        }
        self.state.selected_library_ids.clear();
        self.state.sync_installed_flags();
        self.state.save_settings();
        self.sync_tray_status();
        self.set_status_banner(
            format!("Ignored updates for {added} selected package(s). Restore anytime in Library → Ignored or Updates."),
            cx,
        );
        self.log_audit(
            AuditCategory::Packages,
            AuditLevel::Warning,
            "Bulk Ignored Packages",
            None,
            &format!("Ignored {added} package(s) from Library"),
        );
        cx.notify();
    }

    pub(in crate::app) fn restore_preferences_from_bundle(
        &mut self,
        bundle: &AltairBundle,
    ) -> usize {
        let Some(prefs) = &bundle.preferences else {
            return 0;
        };
        let mut restored = 0usize;
        for id in &prefs.pinned_packages {
            if !self
                .state
                .settings
                .pinned_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(id))
            {
                self.state.settings.pinned_packages.push(id.clone());
                restored += 1;
            }
        }
        for fav in &prefs.favorite_apps {
            if !self
                .state
                .settings
                .favorite_apps
                .iter()
                .any(|f| f.canonical_key.eq_ignore_ascii_case(&fav.canonical_key))
            {
                self.state.settings.favorite_apps.push(fav.clone());
                restored += 1;
            }
        }
        self.state.rebuild_favorite_keys();
        for id in &prefs.ignored_packages {
            if !self
                .state
                .settings
                .ignored_packages
                .iter()
                .any(|p| p.eq_ignore_ascii_case(id))
            {
                self.state.settings.ignored_packages.push(id.clone());
                restored += 1;
            }
        }
        for (id, ver) in &prefs.skipped_versions {
            if !self
                .state
                .settings
                .skipped_versions
                .iter()
                .any(|(p, v)| p.eq_ignore_ascii_case(id) && v == ver)
            {
                self.state
                    .settings
                    .skipped_versions
                    .push((id.clone(), ver.clone()));
                restored += 1;
            }
        }
        for (k, repo) in &prefs.custom_github_repos {
            if !self.state.settings.custom_github_repos.contains_key(k) {
                self.state
                    .settings
                    .custom_github_repos
                    .insert(k.clone(), repo.clone());
                restored += 1;
            }
        }
        for (k, opts) in &prefs.package_options {
            if !self.state.settings.package_options.contains_key(k) {
                self.state
                    .settings
                    .package_options
                    .insert(k.clone(), opts.clone());
                restored += 1;
            }
        }
        for folder in &prefs.custom_scan_folders {
            if self.state.settings.add_custom_scan_folder(folder.clone()) {
                restored += 1;
            }
        }
        for custom_app in &prefs.custom_apps {
            if self.state.settings.upsert_custom_app(custom_app.clone()) {
                restored += 1;
            }
        }
        if self.state.settings.portable_custom_root.is_none()
            && let Some(ref root) = prefs.portable_custom_root
            && altair_core::AltairSettings::is_valid_custom_path_syntax(root)
        {
            self.state.settings.portable_custom_root =
                altair_core::AltairSettings::normalize_location_path(root);
            restored += 1;
        }
        if let Some(mode) = prefs.drive_scan_mode
            && self.state.settings.drive_scan_mode != mode
        {
            self.state.settings.drive_scan_mode = mode;
            restored += 1;
        }
        for d in &prefs.scanned_drives {
            if !self
                .state
                .settings
                .scanned_drives
                .iter()
                .any(|x| x.eq_ignore_ascii_case(d))
            {
                self.state.settings.scanned_drives.push(d.clone());
                restored += 1;
            }
        }
        for d in &prefs.excluded_drives {
            if !self
                .state
                .settings
                .excluded_drives
                .iter()
                .any(|x| x.eq_ignore_ascii_case(d))
            {
                self.state.settings.excluded_drives.push(d.clone());
                restored += 1;
            }
        }
        for pat in &prefs.scan_exclude_patterns {
            if !self
                .state
                .settings
                .scan_exclude_patterns
                .iter()
                .any(|x| x.eq_ignore_ascii_case(pat))
            {
                self.state.settings.scan_exclude_patterns.push(pat.clone());
                restored += 1;
            }
        }
        if restored > 0 {
            self.state.sync_installed_flags();
            self.state.save_settings();
        }
        restored
    }

    /// Triggers an automatic local + optional Secret Gist backup when due per settings schedule.
    pub fn maybe_run_scheduled_backup(&mut self, cx: &mut Context<Self>) {
        if self.state.backing_up_now {
            return;
        }
        let on_startup = self.state.discover_refresh_seed <= 2;
        if altair_core::is_backup_due(&self.state.settings, Utc::now(), on_startup) {
            self.run_backup_now(false, true, cx);
        }
    }

    /// Writes a local installed-package backup immediately and optionally syncs it to Secret Gist.
    pub fn run_backup_now(
        &mut self,
        manual: bool,
        allow_gist_if_enabled: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.backing_up_now {
            return;
        }
        if self.state.installed.is_empty() {
            if manual {
                self.push_toast(
                    None,
                    "Inventory is empty — wait for the package scan to finish first.",
                    Some(ToastLevel::Info),
                    cx,
                );
            }
            return;
        }
        self.state.backing_up_now = true;
        let also_gist = allow_gist_if_enabled
            && self.state.settings.backup_gist_enabled
            && self.state.is_effective_online();
        if also_gist {
            self.state.uploading_backup_gist = true;
        }
        cx.notify();

        let rt = self.state.runtime.clone();
        let settings_snap = self.state.settings.clone();
        let data_dir = self.state.paths.data_dir.clone();
        let installed_snap = self.state.installed.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let local_res = tokio::task::spawn_blocking(move || {
                altair_core::execute_local_backup(&settings_snap, &data_dir, &installed_snap)
            })
            .await
            .map_err(|e| anyhow::anyhow!("Backup worker panicked: {e}"))
            .and_then(|r| r.map_err(anyhow::Error::from));
            let _ = tx.send(local_res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(outcome) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.backing_up_now = false;
                app.state.uploading_backup_gist = false;
                match outcome {
                    Ok(out) => {
                        app.state.settings.backup_last_run_utc = Some(Utc::now().to_rfc3339());
                        app.state.save_settings();
                        let count = out.total_apps + out.total_dev_tools;
                        let files_desc = out
                            .written_files
                            .iter()
                            .map(|p| p.display().to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        app.log_audit(
                            AuditCategory::System,
                            AuditLevel::Success,
                            if manual {
                                "Manual Package Backup"
                            } else {
                                "Scheduled Package Backup"
                            },
                            None,
                            &format!("Saved {count} package(s) -> {files_desc}"),
                        );
                        if also_gist {
                            app.upload_backup_to_secret_gist(manual, cx);
                        } else if manual {
                            app.push_toast(
                                Some("Backup Saved"),
                                format!("Backed up {count} package(s) to {files_desc}"),
                                Some(ToastLevel::Success),
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        app.log_audit(
                            AuditCategory::Errors,
                            AuditLevel::Error,
                            "Package Backup Failed",
                            None,
                            &err.to_string(),
                        );
                        if manual {
                            app.push_toast(
                                Some("Backup Error"),
                                format!("Failed to save backup: {err}"),
                                Some(ToastLevel::Error),
                                cx,
                            );
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn build_backup_files(&self) -> (usize, usize, Vec<(String, String)>) {
        let mut bundle =
            AltairBundle::from_installed("Installed Packages Backup", &self.state.installed);
        if self.state.settings.backup_include_preferences {
            bundle = bundle.with_preferences_snapshot(&self.state.settings);
        }
        let app_count = bundle.apps.len();
        let dev_count = bundle.dev_tools.len();
        let mut files = Vec::new();
        let prefix = altair_core::sanitized_backup_prefix(&self.state.settings);
        if matches!(
            self.state.settings.backup_format,
            altair_core::BackupFormat::Toml | altair_core::BackupFormat::Both
        ) && let Ok(toml_body) = bundle.to_toml()
        {
            files.push((format!("{prefix}.toml"), toml_body));
        }
        if matches!(
            self.state.settings.backup_format,
            altair_core::BackupFormat::Ubundle | altair_core::BackupFormat::Both
        ) && let Ok(ub_body) = bundle.to_unigetui_ubundle_json()
        {
            files.push((format!("{prefix}.ubundle"), ub_body));
        }
        (app_count, dev_count, files)
    }

    /// Copies the serialized backup snapshot to clipboard and opens `gist.github.com` in the browser.
    pub fn copy_and_open_backup_in_browser_gist(&mut self, cx: &mut Context<Self>) {
        let (app_count, dev_count, files) = self.build_backup_files();
        let Some((filename, body)) = files.into_iter().next() else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(body));
        cx.open_url("https://gist.github.com/");
        self.push_toast(
            Some("Copied Backup for Browser Gist"),
            format!(
                "Copied {filename} ({app_count} apps, {dev_count} dev tools) to clipboard and opened gist.github.com — name the file {filename} and paste (Ctrl+V)."
            ),
            Some(ToastLevel::Info),
            cx,
        );
    }

    /// Uploads current installed-package snapshot (and optional preferences) to a Secret GitHub Gist.
    pub fn upload_backup_to_secret_gist(&mut self, manual: bool, cx: &mut Context<Self>) {
        if !self.state.is_effective_online() {
            if manual {
                self.push_toast(
                    None,
                    "Offline — internet connection required to upload Secret Gist backup.",
                    Some(ToastLevel::Warning),
                    cx,
                );
            }
            return;
        }
        if !altair_pm::has_backup_gist_token() {
            self.state.backup_gist_token_configured = false;
            if manual {
                self.push_toast(
                    Some("Backup Gist Token Required"),
                    "Save a dedicated GitHub Backup Gist token (Gist read/write scope) in Settings → Backup. Your read-only API token is never used for Gist uploads.",
                    Some(ToastLevel::Warning),
                    cx,
                );
            }
            return;
        }
        let (_, _, files) = self.build_backup_files();
        if files.is_empty() {
            return;
        }

        self.state.uploading_backup_gist = true;
        cx.notify();
        let rt = self.state.runtime.clone();
        let http = self.state.http.clone();
        let existing_id = self.state.settings.backup_gist_id.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let res = altair_pm::upload_backup_gist(
                &http,
                existing_id.as_deref(),
                "Altair App Store — Installed Packages Backup",
                files,
            )
            .await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.state.uploading_backup_gist = false;
                match res {
                    Ok(gist) => {
                        app.state.settings.backup_gist_id = Some(gist.id.clone());
                        app.state.save_settings();
                        app.log_audit(
                            AuditCategory::System,
                            AuditLevel::Success,
                            "Cloud Gist Backup",
                            Some(&gist.id),
                            &gist.html_url,
                        );
                        if manual {
                            cx.write_to_clipboard(ClipboardItem::new_string(gist.html_url.clone()));
                            app.push_toast(
                                Some("Secret Gist Synced"),
                                format!(
                                    "Backup synced to Secret Gist {} (URL copied to clipboard).",
                                    gist.id
                                ),
                                Some(ToastLevel::Success),
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        app.log_audit(
                            AuditCategory::Errors,
                            AuditLevel::Warning,
                            "Cloud Gist Backup Failed",
                            None,
                            &err.to_string(),
                        );
                        if manual {
                            app.push_toast(
                                Some("Secret Gist Upload Failed"),
                                format!("{err}"),
                                Some(ToastLevel::Error),
                                cx,
                            );
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn browse_backup_directory(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Installed Packages Backup Folder".into()),
        });
        cx.spawn_in(window, async move |this, window| {
            let Some(path) = rx.await.ok()?.ok()??.into_iter().next() else {
                return Some(());
            };
            let clean = path.to_string_lossy().into_owned();
            let _ = this.update_in(window, |app, _, cx| {
                app.state.settings.backup_dir = Some(clean.clone());
                app.state.save_settings();
                app.audit_setting_change("Backup Folder", &clean);
                app.push_toast(
                    None,
                    format!("Backup folder updated to {clean}"),
                    Some(ToastLevel::Success),
                    cx,
                );
                cx.notify();
            });
            Some(())
        })
        .detach();
    }

    pub fn clear_backup_directory(&mut self, cx: &mut Context<Self>) {
        self.state.settings.backup_dir = None;
        self.state.save_settings();
        self.audit_setting_change("Backup Folder", "Default (Documents\\AltairBackups)");
        cx.notify();
    }

    pub fn open_backup_directory(&mut self, cx: &mut Context<Self>) {
        let dir = altair_core::resolve_backup_dir(&self.state.settings, &self.state.paths.data_dir);
        let _ = std::fs::create_dir_all(&dir);
        cx.open_with_system(&dir);
    }

    /// Parses the newest local `.toml` or `.ubundle` backup file in the configured folder and
    /// reports package and saved-preference counts so users can verify restore readiness.
    pub fn verify_latest_local_backup(&mut self, cx: &mut Context<Self>) {
        let dir = altair_core::resolve_backup_dir(&self.state.settings, &self.state.paths.data_dir);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            let msg = format!("No backup folder found yet at {}.", dir.display());
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(Some("Verify Backup"), msg, Some(ToastLevel::Warning), cx);
            return;
        };

        let mut candidates: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                        e.eq_ignore_ascii_case("toml") || e.eq_ignore_ascii_case("ubundle")
                    })
            })
            .collect();
        candidates.sort_by(|a, b| {
            let ma = a.metadata().and_then(|m| m.modified()).ok();
            let mb = b.metadata().and_then(|m| m.modified()).ok();
            mb.cmp(&ma).then_with(|| b.file_name().cmp(&a.file_name()))
        });

        let Some(latest) = candidates.into_iter().next() else {
            let msg = format!(
                "No .toml or .ubundle backup files found in {}.",
                dir.display()
            );
            self.set_status_banner(msg.clone(), cx);
            self.push_toast(Some("No Backup Found"), msg, Some(ToastLevel::Warning), cx);
            return;
        };

        let file_label = latest
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("backup")
            .to_string();
        match AltairBundle::load_from_file(&latest) {
            Ok(bundle) => {
                let prefs_note = if let Some(prefs) = &bundle.preferences {
                    format!(
                        ", preferences saved ({} pinned, {} ignored)",
                        prefs.pinned_packages.len(),
                        prefs.ignored_packages.len()
                    )
                } else {
                    " (package list only)".to_string()
                };
                let msg = format!(
                    "Verified {file_label}: {} apps, {} dev tools{prefs_note}.",
                    bundle.apps.len(),
                    bundle.dev_tools.len()
                );
                self.set_status_banner(msg.clone(), cx);
                self.push_toast(Some("Backup Verified"), msg, Some(ToastLevel::Success), cx);
            }
            Err(err) => {
                let msg = format!("Backup verification failed for {file_label}: {err}");
                self.set_status_banner(msg.clone(), cx);
                self.push_toast(
                    Some("Backup Verification Failed"),
                    msg,
                    Some(ToastLevel::Error),
                    cx,
                );
            }
        }
    }

    pub fn save_backup_filename_prefix(&mut self, cx: &mut Context<Self>) {
        let raw = self.backup_prefix_input.read(cx).value().trim().to_string();
        self.state.settings.backup_filename_prefix = (!raw.is_empty()).then_some(raw.clone());
        self.state.save_settings();
        self.audit_setting_change(
            "Backup Filename Prefix",
            if raw.is_empty() {
                "Default (<COMPUTERNAME>-installed-packages)"
            } else {
                &raw
            },
        );
        self.push_toast(
            None,
            "Saved backup filename prefix.",
            Some(ToastLevel::Success),
            cx,
        );
        cx.notify();
    }
}
