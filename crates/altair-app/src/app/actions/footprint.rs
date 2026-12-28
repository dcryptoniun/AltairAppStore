use super::super::*;
use altair_core::{InstalledApp, format_bytes};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

impl AltairApp {
    /// Starts a non-blocking, **viewport-first** background footprint scan for installed apps
    /// whose cached SQLite row is missing or older than 24 hours (or all apps when `force` is set).
    pub fn start_footprint_scan(
        &mut self,
        force: bool,
        viewport_first_keys: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if self.state.footprint_scanning || self.state.installed.is_empty() {
            return;
        }
        let now = Utc::now().timestamp();
        let priority_set: std::collections::HashSet<String> = viewport_first_keys
            .into_iter()
            .map(|k| k.to_ascii_lowercase())
            .collect();

        let mut prioritized: Vec<InstalledApp> = Vec::new();
        let mut rest: Vec<InstalledApp> = Vec::new();
        for app in &self.state.installed {
            let key = app.effective_package_id().to_ascii_lowercase();
            let needs_scan = force
                || self
                    .state
                    .footprint_cache
                    .get(&key)
                    .is_none_or(|fp| fp.is_stale(now));
            if !needs_scan {
                continue;
            }
            if priority_set.contains(&key) {
                prioritized.push(app.clone());
            } else {
                rest.push(app.clone());
            }
        }
        prioritized.extend(rest);
        if prioritized.is_empty() {
            return;
        }

        let total = prioritized.len();
        self.state.footprint_scanning = true;
        self.state.footprint_progress = (0, total);
        self.state.footprint_auto_started = true;
        cx.notify();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let rt = self.state.runtime.clone();
        let db = self.state.db.clone();
        rt.spawn(async move {
            let _ = tokio::task::spawn_blocking(move || {
                altair_pm::scan_footprints_batch(prioritized, tx, cancel);
            })
            .await;
        });

        cx.spawn(async move |this, cx| {
            let mut done = 0usize;
            while let Some(fp) = rx.recv().await {
                done += 1;
                if let Ok(guard) = db.lock() {
                    let _ = guard.upsert_footprint(&fp);
                }
                let key = fp.app_id.to_ascii_lowercase();
                let updated = this.update(cx, |app, cx| {
                    app.state.footprint_cache.insert(key, fp);
                    app.state.footprint_progress = (done, total);
                    // Refresh every row for viewport-first responsiveness, keeping frame cost low.
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }
            let _ = this.update(cx, |app, cx| {
                app.state.footprint_scanning = false;
                app.state.footprint_progress = (done, total);
                cx.notify();
            });
        })
        .detach();
    }

    /// Invalidates a single app's cached footprint and rescans it immediately in the background
    /// (called after Install, Update, Uninstall, or Clean Cache).
    pub fn invalidate_and_rescan_footprint(&mut self, app_id: &str, cx: &mut Context<Self>) {
        let key = app_id.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        self.state.footprint_cache.remove(&key);
        if let Ok(guard) = self.state.db.lock() {
            let _ = guard.delete_footprint(&key);
        }
        let target = self
            .state
            .installed
            .iter()
            .find(|a| {
                a.effective_package_id().eq_ignore_ascii_case(&key)
                    || a.id.eq_ignore_ascii_case(&key)
            })
            .cloned();
        let Some(app) = target else {
            cx.notify();
            return;
        };

        let db = self.state.db.clone();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let fp = tokio::task::spawn_blocking(move || {
                let env = altair_pm::CleanerEnv::from_system();
                altair_pm::compute_app_footprint(&app, &env)
            })
            .await
            .ok();
            if let Some(ref f) = fp
                && let Ok(guard) = db.lock()
            {
                let _ = guard.upsert_footprint(f);
            }
            let _ = tx.send(fp);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(Some(fp)) = rx.await {
                let k = fp.app_id.to_ascii_lowercase();
                let _ = this.update(cx, |app, cx| {
                    app.state.footprint_cache.insert(k, fp);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn open_footprint_drawer(&mut self, app_id: String, cx: &mut Context<Self>) {
        let key = app_id.to_ascii_lowercase();
        if self.state.footprint_drawer_app_id.as_deref() == Some(key.as_str()) {
            self.state.footprint_drawer_app_id = None;
        } else {
            self.state.footprint_drawer_app_id = Some(key.clone());
            if !self.state.footprint_cache.contains_key(&key) {
                self.invalidate_and_rescan_footprint(&key, cx);
            }
        }
        cx.notify();
    }

    pub fn close_footprint_drawer(&mut self, cx: &mut Context<Self>) {
        if self.state.footprint_drawer_app_id.take().is_some() {
            cx.notify();
        }
    }

    /// Cleans strictly the attributed `Cache` bucket for one app and immediately refreshes its
    /// storage footprint snapshot.
    pub fn clean_app_cache_for_footprint(&mut self, app_id: String, cx: &mut Context<Self>) {
        if self.state.footprint_cleaning_app_id.is_some() {
            return;
        }
        let key = app_id.to_ascii_lowercase();
        let Some(fp) = self.state.footprint_cache.get(&key) else {
            return;
        };
        let cache_paths = fp.cache_paths();
        if cache_paths.is_empty() {
            return;
        }
        let app_name = self
            .state
            .installed
            .iter()
            .find(|a| a.effective_package_id().eq_ignore_ascii_case(&key))
            .map(|a| a.name.clone())
            .unwrap_or_else(|| app_id.clone());

        self.state.footprint_cleaning_app_id = Some(key.clone());
        cx.notify();

        let paths = self.state.paths.clone();
        let name_bg = app_name.clone();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        rt.spawn(async move {
            let outcome = tokio::task::spawn_blocking(move || {
                altair_pm::clean_app_cache_paths(&name_bg, &cache_paths, &paths)
            })
            .await
            .ok();
            let _ = tx.send(outcome);
        });

        cx.spawn(async move |this, cx| {
            let res = rx.await.ok().flatten();
            let _ = this.update(cx, |app, cx| {
                app.state.footprint_cleaning_app_id = None;
                if let Some(outcome) = res {
                    let r = &outcome.receipt;
                    let reclaimed_str = format_bytes(r.reclaimed_bytes);
                    app.log_audit(
                        AuditCategory::System,
                        if r.failed_count > 0 {
                            AuditLevel::Warning
                        } else {
                            AuditLevel::Success
                        },
                        "App Cache Cleaned",
                        Some(&app_name),
                        &format!(
                            "Reclaimed {reclaimed_str} ({} files deleted, {} locked skipped)",
                            r.deleted_files, r.skipped_locked
                        ),
                    );
                    let (toast_title, toast_msg, toast_level) = if r.failed_count > 0 {
                        (
                            "Cache Cleanup Finished with Issues",
                            format!(
                                "{app_name}: reclaimed {reclaimed_str} ({} failed, {} locked).",
                                r.failed_count, r.skipped_locked
                            ),
                            ToastLevel::Warning,
                        )
                    } else if r.deleted_files == 0 && r.skipped_locked > 0 {
                        (
                            "Cache Files In Use",
                            format!(
                                "{app_name}: {} file(s) locked — close the app and retry.",
                                r.skipped_locked
                            ),
                            ToastLevel::Warning,
                        )
                    } else {
                        (
                            "App Cache Cleaned",
                            format!("{app_name}: reclaimed {reclaimed_str}."),
                            ToastLevel::Success,
                        )
                    };
                    app.push_toast(Some(toast_title), toast_msg, Some(toast_level), cx);
                    app.refresh_cleaner_receipts(cx);
                    app.invalidate_and_rescan_footprint(&key, cx);
                } else {
                    app.push_toast(
                        Some("Cleanup Failed"),
                        format!("Could not clean cache for {app_name}."),
                        Some(ToastLevel::Error),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }
}
