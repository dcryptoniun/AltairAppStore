use super::super::*;
use crate::state::CleanerTab;
use altair_core::{CleanerCategoryId, CleanerTier, format_bytes};
use altair_pm::InstalledComponentRef;

impl AltairApp {
    /// Triggers a **manual**, read-only preview scan of all Cleaner tiers.
    /// Altair never auto-cleans after scanning.
    pub fn scan_cleaner_targets(&mut self, cx: &mut Context<Self>) {
        if self.state.cleaner.scanning || self.state.cleaner.cleaning {
            return;
        }
        self.state.cleaner.scanning = true;
        self.state.cleaner.confirm_modal_open = false;
        cx.notify();

        let paths = self.state.paths.clone();
        let age_hours = self.state.cleaner.effective_age_hours();
        let installed_refs: Vec<InstalledComponentRef> = self
            .state
            .installed
            .iter()
            .map(|inst| InstalledComponentRef {
                name: inst.name.clone(),
                publisher: inst.publisher.clone(),
                install_location: inst.install_location.clone(),
            })
            .collect();

        let rx = altair_pm::spawn_low_priority_blocking("altair-cleaner-scan", move || {
            altair_pm::scan_all_cleaner_targets(&paths, &installed_refs, age_hours)
        });

        cx.spawn(async move |this, cx| {
            if let Ok(report) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let reclaim = format_bytes(report.total_reclaimable_bytes());
                    let ms = report.scan_duration_ms;
                    app.state.cleaner.scan = Some(report);
                    app.state.cleaner.scanning = false;
                    app.set_status_banner(
                        format!("Cleaner scan finished in {ms} ms — {reclaim} reclaimable (review before cleaning)."),
                        cx,
                    );
                    cx.notify();
                });
            } else {
                let _ = this.update(cx, |app, cx| {
                    app.state.cleaner.scanning = false;
                    app.push_toast(
                        Some("Cleaner Scan Failed"),
                        "Could not complete storage maintenance scan.",
                        Some(ToastLevel::Error),
                        cx,
                    );
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn set_cleaner_tab(&mut self, tab: CleanerTab, cx: &mut Context<Self>) {
        self.state.cleaner.active_tab = tab;
        if tab == CleanerTab::Receipts {
            self.refresh_cleaner_receipts(cx);
        }
        cx.notify();
    }

    pub fn toggle_cleaner_category_expanded(
        &mut self,
        id: CleanerCategoryId,
        cx: &mut Context<Self>,
    ) {
        if !self.state.cleaner.expanded_categories.remove(&id) {
            self.state.cleaner.expanded_categories.insert(id);
        }
        cx.notify();
    }

    pub fn toggle_cleaner_category_selected(
        &mut self,
        id: CleanerCategoryId,
        cx: &mut Context<Self>,
    ) {
        if let Some(scan) = &mut self.state.cleaner.scan {
            scan.toggle_category(id);
            cx.notify();
        }
    }

    pub fn set_cleaner_category_selected(
        &mut self,
        id: CleanerCategoryId,
        selected: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(scan) = &mut self.state.cleaner.scan
            && let Some(cat) = scan.category_mut(id)
        {
            cat.set_all_selected(selected);
            cx.notify();
        }
    }

    pub fn toggle_cleaner_item_selected(
        &mut self,
        id: CleanerCategoryId,
        item_id: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(scan) = &mut self.state.cleaner.scan {
            scan.toggle_item(id, &item_id);
            cx.notify();
        }
    }

    pub fn select_all_cleaner_items(&mut self, selected: bool, cx: &mut Context<Self>) {
        if let Some(scan) = &mut self.state.cleaner.scan {
            scan.select_all(selected);
            cx.notify();
        }
    }

    pub fn select_cleaner_tier(
        &mut self,
        tier: CleanerTier,
        selected: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(scan) = &mut self.state.cleaner.scan {
            scan.select_tier(tier, selected);
            cx.notify();
        }
    }

    pub fn select_cleaner_safe_defaults(&mut self, cx: &mut Context<Self>) {
        if let Some(scan) = &mut self.state.cleaner.scan {
            scan.select_safe_defaults();
            cx.notify();
        }
    }

    pub fn open_cleaner_confirm_modal(&mut self, cx: &mut Context<Self>) {
        let has_selected = self
            .state
            .cleaner
            .scan
            .as_ref()
            .is_some_and(|s| s.selected_item_count() > 0);
        if has_selected && !self.state.cleaner.cleaning && !self.state.cleaner.scanning {
            self.state.cleaner.confirm_modal_open = true;
            cx.notify();
        }
    }

    pub fn dismiss_cleaner_modals(&mut self, cx: &mut Context<Self>) {
        self.state.cleaner.confirm_modal_open = false;
        self.state.cleaner.show_result_modal = false;
        cx.notify();
    }

    /// Executes the user-confirmed Cleaner selection (never called automatically).
    pub fn confirm_execute_cleaner(&mut self, cx: &mut Context<Self>) {
        if self.state.cleaner.cleaning {
            return;
        }
        let Some(scan) = &self.state.cleaner.scan else {
            return;
        };
        let selected = scan.selected_items();
        if selected.is_empty() {
            self.state.cleaner.confirm_modal_open = false;
            cx.notify();
            return;
        }
        let age_hours = scan.age_filter_hours;
        let use_recycle_bin = self.state.settings.cleaner_use_recycle_bin;
        let paths = self.state.paths.clone();
        self.state.cleaner.confirm_modal_open = false;
        self.state.cleaner.cleaning = true;
        cx.notify();

        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let outcome =
                altair_pm::execute_cleaner_plan(selected, &paths, age_hours, use_recycle_bin).await;
            let _ = tx.send(outcome);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(outcome) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let r = &outcome.receipt;
                    let reclaimed_str = format_bytes(r.reclaimed_bytes);
                    let mode = if r.used_recycle_bin {
                        "Recycle Bin"
                    } else {
                        "Permanent"
                    };
                    app.log_audit(
                        AuditCategory::System,
                        if r.failed_count > 0
                            || r.failed_access_denied > 0
                            || r.failed_io > 0
                            || r.blocked_safety > 0
                        {
                            AuditLevel::Warning
                        } else {
                            AuditLevel::Success
                        },
                        "Storage Cleaner Run",
                        None,
                        &format!(
                            "Reclaimed {reclaimed_str} [{mode}] ({} files, {} locked, {} recent, {} denied, {} blocked, {} failed)",
                            r.deleted_files,
                            r.skipped_locked,
                            r.skipped_recent,
                            r.failed_access_denied,
                            r.blocked_safety,
                            r.failed_count
                        ),
                    );
                    app.state.cleaner.last_receipt = Some(outcome.receipt);
                    app.state.cleaner.last_receipt_path = outcome.receipt_path;
                    app.state.cleaner.cleaning = false;
                    app.state.cleaner.show_result_modal = true;
                    app.state.cleaner.scan = None; // Clear stale sizes so next run requires fresh review
                    // Invalidate cached footprints whose cache paths were touched by Storage Cleaner.
                    if let Some(ref receipt) = app.state.cleaner.last_receipt {
                        let cleaned_media_or_browser = receipt.entries.iter().any(|e| {
                            e.deleted_files > 0
                                && matches!(
                                    e.category,
                                    CleanerCategoryId::AppMediaCaches
                                        | CleanerCategoryId::BrowserCaches
                                )
                        });
                        if cleaned_media_or_browser {
                            let norm_key = |raw: &str| -> String {
                                raw.replace('/', "\\")
                                    .trim_end_matches('\\')
                                    .to_ascii_lowercase()
                            };
                            let same_or_under = |a: &str, b: &str| -> bool {
                                a == b
                                    || a.strip_prefix(b).is_some_and(|rest| rest.starts_with('\\'))
                            };
                            let touched_paths: Vec<String> = receipt
                                .entries
                                .iter()
                                .filter(|e| e.deleted_files > 0)
                                .filter_map(|e| e.path.as_ref())
                                .map(|p| norm_key(&p.to_string_lossy()))
                                .filter(|p| !p.is_empty())
                                .collect();
                            let stale_keys: Vec<String> = app
                                .state
                                .footprint_cache
                                .iter()
                                .filter(|(_, fp)| {
                                    fp.cache_paths().iter().any(|cp| {
                                        let cp_key = norm_key(cp);
                                        !cp_key.is_empty()
                                            && touched_paths.iter().any(|tp| {
                                                same_or_under(&cp_key, tp)
                                                    || same_or_under(tp, &cp_key)
                                            })
                                    })
                                })
                                .map(|(k, _)| k.clone())
                                .collect();
                            for k in &stale_keys {
                                app.state.footprint_cache.remove(k);
                                if let Ok(guard) = app.state.db.lock() {
                                    let _ = guard.delete_footprint(k);
                                }
                            }
                        }
                    }
                    app.refresh_cleaner_receipts(cx);
                    let (toast_title, toast_msg, toast_level) =
                        if let Some(ref r) = app.state.cleaner.last_receipt {
                            if r.failed_count > 0 {
                                (
                                    "Cleanup Finished with Issues",
                                    format!(
                                        "Reclaimed {reclaimed_str} ({} failed, {} locked skipped).",
                                        r.failed_count, r.skipped_locked
                                    ),
                                    ToastLevel::Warning,
                                )
                            } else if r.deleted_files == 0 && r.skipped_locked > 0 {
                                (
                                    "Files In Use",
                                    format!(
                                        "No files deleted — {} file(s) were locked or in use.",
                                        r.skipped_locked
                                    ),
                                    ToastLevel::Warning,
                                )
                            } else {
                                (
                                    "Cleanup Complete",
                                    format!("Reclaimed {reclaimed_str}."),
                                    ToastLevel::Success,
                                )
                            }
                        } else {
                            (
                                "Cleanup Complete",
                                format!("Reclaimed {reclaimed_str}."),
                                ToastLevel::Success,
                            )
                        };
                    app.push_toast(
                        Some(toast_title),
                        toast_msg,
                        Some(toast_level),
                        cx,
                    );
                    cx.notify();
                });
            } else {
                let _ = this.update(cx, |app, cx| {
                    app.state.cleaner.cleaning = false;
                    app.push_toast(
                        Some("Cleanup Failed"),
                        "Cleaner task exited unexpectedly.",
                        Some(ToastLevel::Error),
                        cx,
                    );
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn refresh_cleaner_receipts(&mut self, cx: &mut Context<Self>) {
        let dir = altair_pm::cleaner_receipts_dir(&self.state.paths);
        let rx = altair_pm::spawn_low_priority_blocking("altair-cleaner-receipts", move || {
            altair_pm::load_cleaner_receipts(&dir)
        });
        cx.spawn(async move |this, cx| {
            if let Ok(receipts) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.cleaner.receipts = receipts;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn toggle_cleaner_receipt_expanded(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.state.cleaner.expanded_receipt_ids.remove(&id) {
            self.state.cleaner.expanded_receipt_ids.insert(id);
        }
        cx.notify();
    }

    pub fn clear_all_cleaner_receipts(&mut self, cx: &mut Context<Self>) {
        let dir = altair_pm::cleaner_receipts_dir(&self.state.paths);
        if let Err(err) = altair_pm::clear_cleaner_receipts(&dir) {
            self.push_toast(
                Some("Receipt Clear Failed"),
                format!("{err}"),
                Some(ToastLevel::Error),
                cx,
            );
            return;
        }
        self.state.cleaner.receipts.clear();
        self.state.cleaner.expanded_receipt_ids.clear();
        self.set_status_banner("Cleared saved cleaner receipts.", cx);
        cx.notify();
    }

    pub fn open_cleaner_receipts_folder(&mut self, cx: &mut Context<Self>) {
        let dir = altair_pm::cleaner_receipts_dir(&self.state.paths);
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.push_toast(
                Some("Folder Error"),
                format!("{err}"),
                Some(ToastLevel::Error),
                cx,
            );
            return;
        }
        if let Err(err) = std::process::Command::new("explorer.exe").arg(&dir).spawn() {
            self.push_toast(
                Some("Folder Error"),
                format!("{err}"),
                Some(ToastLevel::Error),
                cx,
            );
        }
    }
}
