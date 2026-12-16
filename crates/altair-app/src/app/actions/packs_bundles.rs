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
                        if auto_install {
                            app.install_bundle_apps(&bundle, false, win, cx);
                        } else {
                            let total = bundle.apps.len() + bundle.dev_tools.len();
                            app.push_toast(
                                None,
                                format!(
                                    "Imported '{}' ({total} packages) — ready to install in one click.",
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
            self.push_toast(
                None,
                format!("Queued {queued} app(s) from '{}'.", bundle.meta.name),
                Some(ToastLevel::Info),
                cx,
            );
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
}
