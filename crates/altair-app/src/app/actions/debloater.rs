use super::super::*;
use altair_core::{
    AuditCategory, AuditLevel, DebloatProfile, load_embedded_bloat_rules, load_embedded_presets,
    load_embedded_tweaks,
};
use altair_pm::debloat::{
    BatchedWindowsDebloatBackend, DebloatApplyReport, DebloatBackend, OptionalFeatureSnapshotEntry,
    RegistrySnapshotEntry, RemovedAppxSnapshotEntry, ServiceSnapshotEntry, TaskSnapshotEntry,
    WindowsDebloatBackend, build_execution_plan, delete_snapshot, detect_profile_drift,
    list_snapshots, load_snapshot, make_snapshot_id, parse_restore_point_sequence,
    planned_op_to_elevated, prune_old_snapshots, restart_windows_explorer,
    rollback_snapshot_with_backend, save_snapshot, scan_debloat_state, stage_preset,
    update_snapshot_restore_point_seq, verify_single_op,
};

impl AltairApp {
    /// Performs a read-only live scan of OS build, MDM status, tweaks, AppX packages, drift, and snapshots.
    pub fn refresh_debloat_scan(&mut self, cx: &mut Context<Self>) {
        if self.state.debloat.scanning {
            return;
        }
        self.state.debloat.scanning = true;
        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let snaps_root = self.state.paths.debloat_snapshots_dir();
        let saved_ids = self.state.settings.debloat_last_applied_tweak_ids.clone();
        let rx = altair_pm::spawn_low_priority_blocking("altair-debloat-scan", move || {
            let tweaks = load_embedded_tweaks().unwrap_or_default();
            let rules = load_embedded_bloat_rules().unwrap_or_default();
            let mut task_paths = Vec::new();
            let mut feature_names = Vec::new();
            for t in &tweaks {
                for act in &t.actions {
                    match act {
                        altair_core::TweakAction::ScheduledTask { task_path, .. }
                            if !task_paths
                                .iter()
                                .any(|p: &String| p.eq_ignore_ascii_case(task_path)) =>
                        {
                            task_paths.push(task_path.clone());
                        }
                        altair_core::TweakAction::OptionalFeature { feature_name, .. }
                            if !feature_names
                                .iter()
                                .any(|f: &String| f.eq_ignore_ascii_case(feature_name)) =>
                        {
                            feature_names.push(feature_name.clone());
                        }
                        _ => {}
                    }
                }
            }
            let backend =
                BatchedWindowsDebloatBackend::prefetch(prefer_pwsh7, &task_paths, &feature_names);
            let scan = scan_debloat_state(&tweaks, &rules, &backend);
            let snapshots = list_snapshots(&snaps_root);
            let drift = detect_profile_drift(&saved_ids, &scan.tweaks);
            (scan, snapshots, drift)
        });

        cx.spawn(async move |this, cx| {
            if let Ok((scan, snapshots, drift)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.debloat.scanning = false;
                    app.state.debloat.scan = Some(scan);
                    app.state.debloat.snapshots = snapshots;
                    app.state.debloat.drift_items = drift;
                    cx.notify();
                });
            } else {
                let _ = this.update(cx, |app, cx| {
                    app.state.debloat.scanning = false;
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub fn stage_debloat_preset(&mut self, preset_id: &str, cx: &mut Context<Self>) {
        let Some(scan) = self.state.debloat.scan.as_ref() else {
            self.push_toast(
                Some("Debloater"),
                "Wait for the system scan to finish first.",
                Some(ToastLevel::Info),
                cx,
            );
            return;
        };
        let presets = load_embedded_presets().unwrap_or_default();
        let Some(preset) = presets.iter().find(|p| p.id == preset_id) else {
            return;
        };
        let (staged_tweaks, staged_apps) = stage_preset(preset, scan);
        let total = staged_tweaks.len() + staged_apps.len();
        self.state.debloat.staged_tweaks = staged_tweaks;
        self.state.debloat.staged_appx_full_names = staged_apps;
        self.state.debloat.active_preset_label = Some(preset.name.clone());
        if total == 0 {
            self.push_toast(
                Some("Debloater"),
                format!("Your system already matches '{}'.", preset.name),
                Some(ToastLevel::Success),
                cx,
            );
        } else {
            self.push_toast(
                Some("Debloater"),
                format!(
                    "Staged {total} change(s) from '{}'. Review diff to apply.",
                    preset.name
                ),
                Some(ToastLevel::Info),
                cx,
            );
            self.open_debloat_preview(cx);
        }
        cx.notify();
    }

    pub fn stage_debloat_drift_reapply(&mut self, cx: &mut Context<Self>) {
        let drift_ids: Vec<String> = self
            .state
            .debloat
            .drift_items
            .iter()
            .map(|d| d.tweak_id.clone())
            .collect();
        if drift_ids.is_empty() {
            return;
        }
        for id in drift_ids {
            self.state.debloat.staged_tweaks.insert(id, true);
        }
        self.state.debloat.active_preset_label = Some("Re-apply Drifted Settings".into());
        self.open_debloat_preview(cx);
    }

    pub fn toggle_staged_debloat_tweak(
        &mut self,
        tweak_id: String,
        target_enable: bool,
        cx: &mut Context<Self>,
    ) {
        let current_applied = self
            .state
            .debloat
            .scan
            .as_ref()
            .and_then(|s| s.tweaks.iter().find(|t| t.def.id == tweak_id))
            .is_some_and(|t| t.state.is_applied());
        if current_applied == target_enable {
            self.state.debloat.staged_tweaks.remove(&tweak_id);
        } else {
            self.state
                .debloat
                .staged_tweaks
                .insert(tweak_id, target_enable);
        }
        cx.notify();
    }

    pub fn toggle_staged_debloat_app(&mut self, package_full_name: String, cx: &mut Context<Self>) {
        if !self
            .state
            .debloat
            .staged_appx_full_names
            .remove(&package_full_name)
        {
            self.state
                .debloat
                .staged_appx_full_names
                .insert(package_full_name);
        }
        cx.notify();
    }

    pub fn discard_debloat_staged(&mut self, cx: &mut Context<Self>) {
        self.state.debloat.staged_tweaks.clear();
        self.state.debloat.staged_appx_full_names.clear();
        self.state.debloat.preview_plan = None;
        self.state.debloat.advanced_ack = false;
        self.state.debloat.active_preset_label = None;
        cx.notify();
    }

    pub fn open_debloat_preview(&mut self, cx: &mut Context<Self>) {
        let tweaks = load_embedded_tweaks().unwrap_or_default();
        let appx_apps = self
            .state
            .debloat
            .scan
            .as_ref()
            .map(|s| s.appx_apps.as_slice())
            .unwrap_or(&[]);
        let label = self
            .state
            .debloat
            .active_preset_label
            .clone()
            .unwrap_or_else(|| "Custom Debloat Changes".into());
        let backend = WindowsDebloatBackend::new(self.state.settings.prefer_pwsh7);
        let plan = build_execution_plan(
            &label,
            &tweaks,
            &self.state.debloat.staged_tweaks,
            appx_apps,
            &self.state.debloat.staged_appx_full_names,
            self.state.debloat.remove_all_users,
            &backend,
        );
        self.state.debloat.advanced_ack = false;
        self.state.debloat.preview_plan = Some(plan);
        cx.notify();
    }

    pub fn confirm_apply_debloat_plan(&mut self, cx: &mut Context<Self>) {
        let Some(plan) = self.state.debloat.preview_plan.take() else {
            return;
        };
        if plan.requires_advanced_confirm && !self.state.debloat.advanced_ack {
            self.state.debloat.preview_plan = Some(plan);
            return;
        }
        if plan.is_empty() || self.state.debloat.applying {
            return;
        }

        self.state.debloat.applying = true;
        let create_rp = self.state.debloat.create_restore_point;
        let snaps_root = self.state.paths.debloat_snapshots_dir();
        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let is_elevated = altair_pm::is_running_elevated();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let result =
                execute_live_debloat_plan(plan, snaps_root, create_rp, prefer_pwsh7, is_elevated)
                    .await;
            let _ = tx.send(result);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.debloat.applying = false;
                    match res {
                        Ok(report) => {
                            let ok_count = report.succeeded;
                            let fail_count = report.failed.len();
                            if !report.applied_tweak_ids.is_empty() {
                                for tid in &report.applied_tweak_ids {
                                    if !app
                                        .state
                                        .settings
                                        .debloat_last_applied_tweak_ids
                                        .contains(tid)
                                    {
                                        app.state
                                            .settings
                                            .debloat_last_applied_tweak_ids
                                            .push(tid.clone());
                                    }
                                }
                                app.state.save_settings();
                            }
                            if report.restart_explorer {
                                app.state.debloat.explorer_restart_needed = true;
                            }
                            app.state.debloat.staged_tweaks.clear();
                            app.state.debloat.staged_appx_full_names.clear();
                            app.state.debloat.active_preset_label = None;
                            app.state.debloat.last_report = Some(report.clone());
                            app.state.debloat.show_result_modal = true;
                            app.log_audit(
                                AuditCategory::System,
                                if fail_count == 0 {
                                    AuditLevel::Success
                                } else {
                                    AuditLevel::Warning
                                },
                                "Debloater Changes Applied",
                                report.snapshot_id.as_deref(),
                                &format!("{ok_count} succeeded, {fail_count} failed"),
                            );
                            app.push_toast(
                                Some("Debloater"),
                                format!("Applied {ok_count} change(s) ({fail_count} failed). Snapshot saved."),
                                Some(if fail_count == 0 {
                                    ToastLevel::Success
                                } else {
                                    ToastLevel::Warning
                                }),
                                cx,
                            );
                            app.refresh_debloat_scan(cx);
                        }
                        Err(err) => {
                            app.push_toast(
                                Some("Debloater"),
                                format!("Apply failed safely (no changes made): {err}"),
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
        cx.notify();
    }

    pub fn rollback_debloat_snapshot(&mut self, snapshot_id: String, cx: &mut Context<Self>) {
        if self.state.debloat.rolling_back_id.is_some() {
            return;
        }
        self.state.debloat.rolling_back_id = Some(snapshot_id.clone());
        let snaps_root = self.state.paths.debloat_snapshots_dir();
        let prefer_pwsh7 = self.state.settings.prefer_pwsh7;
        let is_elevated = altair_pm::is_running_elevated();
        let rt = self.state.runtime.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        rt.spawn(async move {
            let res: anyhow::Result<(usize, usize)> = async {
                let snap = load_snapshot(&snaps_root, &snapshot_id)?;
                if is_elevated {
                    let backend = WindowsDebloatBackend::new(prefer_pwsh7);
                    let rb = rollback_snapshot_with_backend(&snap, &backend);
                    return Ok((rb.reverted, rb.failed.len()));
                }
                let mut user_reverted = 0usize;
                let mut failures = 0usize;
                let mut elev_ops = Vec::new();
                let backend = WindowsDebloatBackend::new(prefer_pwsh7);

                for entry in &snap.registry_entries {
                    match entry.hive {
                        altair_core::RegHive::Hkcu => {
                            let r = match &entry.before {
                                None | Some(altair_core::RegValue::DeleteValue) => backend
                                    .delete_registry_value(entry.hive, &entry.path, &entry.name),
                                Some(prev) => backend.write_registry(
                                    entry.hive,
                                    &entry.path,
                                    &entry.name,
                                    prev,
                                ),
                            };
                            if r.is_ok() {
                                user_reverted += 1;
                            } else {
                                failures += 1;
                            }
                        }
                        altair_core::RegHive::Hklm => {
                            elev_ops.push(match &entry.before {
                                None | Some(altair_core::RegValue::DeleteValue) => {
                                    altair_pm::ElevatedDebloatOp::DeleteRegistryValue {
                                        hive: entry.hive,
                                        path: entry.path.clone(),
                                        name: entry.name.clone(),
                                    }
                                }
                                Some(prev) => altair_pm::ElevatedDebloatOp::SetRegistryValue {
                                    hive: entry.hive,
                                    path: entry.path.clone(),
                                    name: entry.name.clone(),
                                    value: prev.clone(),
                                },
                            });
                        }
                    }
                }
                for svc in &snap.service_entries {
                    elev_ops.push(altair_pm::ElevatedDebloatOp::SetServiceStart {
                        name: svc.name.clone(),
                        mode: svc.before,
                    });
                }
                for task in &snap.task_entries {
                    elev_ops.push(altair_pm::ElevatedDebloatOp::SetScheduledTaskEnabled {
                        task_path: task.task_path.clone(),
                        enabled: task.before,
                    });
                }
                for feat in &snap.optional_feature_entries {
                    elev_ops.push(altair_pm::ElevatedDebloatOp::SetOptionalFeatureEnabled {
                        feature_name: feat.feature_name.clone(),
                        enabled: feat.before,
                    });
                }
                if !elev_ops.is_empty() {
                    let (_, elev_res) = altair_pm::run_elevated_debloat_ops(elev_ops, None).await;
                    for (_, r) in elev_res {
                        if r.is_ok() {
                            user_reverted += 1;
                        } else {
                            failures += 1;
                        }
                    }
                }
                Ok((user_reverted, failures))
            }
            .await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.debloat.rolling_back_id = None;
                    match res {
                        Ok((reverted, failed)) => {
                            app.state.debloat.explorer_restart_needed = true;
                            app.push_toast(
                                Some("Debloater"),
                                format!("Restored {reverted} setting(s) ({failed} failed)."),
                                Some(if failed == 0 {
                                    ToastLevel::Success
                                } else {
                                    ToastLevel::Warning
                                }),
                                cx,
                            );
                            app.log_audit(
                                AuditCategory::System,
                                AuditLevel::Info,
                                "Debloat Snapshot Rolled Back",
                                None,
                                &format!("{reverted} reverted, {failed} failed"),
                            );
                            app.refresh_debloat_scan(cx);
                        }
                        Err(err) => {
                            app.push_toast(
                                Some("Debloater"),
                                format!("Rollback failed: {err}"),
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
        cx.notify();
    }

    pub fn delete_debloat_snapshot(&mut self, snapshot_id: String, cx: &mut Context<Self>) {
        let snaps_root = self.state.paths.debloat_snapshots_dir();
        if let Err(err) = delete_snapshot(&snaps_root, &snapshot_id) {
            self.push_toast(
                Some("Debloater"),
                format!("Could not delete snapshot: {err}"),
                Some(ToastLevel::Error),
                cx,
            );
        } else {
            self.state.debloat.snapshots = list_snapshots(&snaps_root);
            self.push_toast(
                Some("Debloater"),
                "Deleted debloat snapshot.",
                Some(ToastLevel::Info),
                cx,
            );
        }
        cx.notify();
    }

    pub fn restart_explorer_now(&mut self, cx: &mut Context<Self>) {
        self.state.debloat.explorer_restart_needed = false;
        let rt = self.state.runtime.clone();
        rt.spawn(async move {
            let _ = tokio::task::spawn_blocking(restart_windows_explorer).await;
        });
        self.push_toast(
            Some("Debloater"),
            "Restarting Windows Explorer to refresh taskbar and menus…",
            Some(ToastLevel::Info),
            cx,
        );
        cx.notify();
    }

    pub fn export_debloat_profile(&mut self, cx: &mut Context<Self>) {
        let enabled_ids: Vec<String> = self
            .state
            .debloat
            .scan
            .as_ref()
            .map(|s| {
                s.tweaks
                    .iter()
                    .filter(|t| t.state.is_applied())
                    .map(|t| t.def.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let profile = DebloatProfile {
            schema_version: 1,
            name: "Altair Debloat Profile".into(),
            created_at_utc: chrono::Utc::now().to_rfc3339(),
            enabled_tweak_ids: enabled_ids,
            removed_app_patterns: Vec::new(),
            notes: Some("Exported from Altair App Store Debloater".into()),
        };
        let out_dir =
            altair_core::resolve_backup_dir(&self.state.settings, &self.state.paths.data_dir);
        let _ = std::fs::create_dir_all(&out_dir);
        let out_path = out_dir.join("altair-debloat-profile.toml");
        match profile
            .to_toml()
            .and_then(|s| std::fs::write(&out_path, s).map_err(altair_core::AltairError::Io))
        {
            Ok(()) => self.push_toast(
                Some("Debloater"),
                format!("Saved profile to {}", out_path.display()),
                Some(ToastLevel::Success),
                cx,
            ),
            Err(err) => self.push_toast(
                Some("Debloater"),
                format!("Profile export failed: {err}"),
                Some(ToastLevel::Error),
                cx,
            ),
        }
        cx.notify();
    }

    /// Loads `<backup_dir>/altair-debloat-profile.toml`, validates tweak IDs, stages them, and opens Diff Preview.
    pub fn import_debloat_profile(&mut self, cx: &mut Context<Self>) {
        let backup_dir =
            altair_core::resolve_backup_dir(&self.state.settings, &self.state.paths.data_dir);
        let profile_path = backup_dir.join("altair-debloat-profile.toml");
        let raw = match std::fs::read_to_string(&profile_path) {
            Ok(s) => s,
            Err(err) => {
                self.push_toast(
                    Some("Debloater"),
                    format!(
                        "Could not read {} ({err}). Export a profile first.",
                        profile_path.display()
                    ),
                    Some(ToastLevel::Warning),
                    cx,
                );
                return;
            }
        };
        let profile = match DebloatProfile::from_toml(&raw) {
            Ok(p) => p,
            Err(err) => {
                self.push_toast(
                    Some("Debloater"),
                    format!("Invalid profile TOML: {err}"),
                    Some(ToastLevel::Error),
                    cx,
                );
                return;
            }
        };
        let tweaks = load_embedded_tweaks().unwrap_or_default();
        let valid_ids: std::collections::HashSet<&str> =
            tweaks.iter().map(|t| t.id.as_str()).collect();
        let mut staged = 0usize;
        for tid in &profile.enabled_tweak_ids {
            if valid_ids.contains(tid.as_str()) {
                self.state.debloat.staged_tweaks.insert(tid.clone(), true);
                staged += 1;
            }
        }
        if staged == 0 {
            self.push_toast(
                Some("Debloater"),
                "Profile contained zero matching tweaks for this Altair build.",
                Some(ToastLevel::Warning),
                cx,
            );
            return;
        }
        self.state.debloat.active_preset_label = Some(format!("Imported: {}", profile.name));
        self.open_debloat_preview(cx);
    }

    /// Reinstalls a previously removed AppX/Store app through Altair's Browse / App Detail flow.
    pub fn reinstall_debloat_app(
        &mut self,
        display_name: String,
        winget_id: Option<String>,
        msstore_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if let Some(wg) = winget_id.as_deref()
            && let Some(app) = self.state.curated_apps.iter().find(|a| {
                a.sources
                    .winget
                    .as_deref()
                    .is_some_and(|w| w.eq_ignore_ascii_case(wg))
            })
        {
            let slug = app.slug.clone();
            self.open_app_detail(&slug, cx);
            return;
        }
        let query = winget_id
            .or(msstore_id)
            .unwrap_or_else(|| display_name.clone());
        self.state.search_text = query.clone();
        self.state.refresh_browse_results();
        self.navigate(Screen::Browse, cx);
        self.push_toast(
            Some("Reinstall"),
            format!("Searching Altair Store for '{display_name}' ({query})…"),
            Some(ToastLevel::Info),
            cx,
        );
    }
}

async fn execute_live_debloat_plan(
    plan: altair_pm::debloat::DebloatExecutionPlan,
    snaps_root: std::path::PathBuf,
    create_restore_point: bool,
    prefer_pwsh7: bool,
    is_elevated: bool,
) -> anyhow::Result<DebloatApplyReport> {
    let mut snapshot = altair_pm::debloat::DebloatSnapshot {
        id: make_snapshot_id(&plan.label),
        label: plan.label.clone(),
        created_at: chrono::Utc::now(),
        restore_point_seq: None,
        reg_backup_path: None,
        registry_entries: Vec::new(),
        service_entries: Vec::new(),
        task_entries: Vec::new(),
        optional_feature_entries: Vec::new(),
        removed_apps: Vec::new(),
    };

    for op in plan.user_ops.iter().chain(plan.admin_ops.iter()) {
        match op {
            altair_pm::debloat::PlannedOp::WriteRegistry {
                hive,
                path,
                name,
                before,
                after,
                ..
            } => snapshot.registry_entries.push(RegistrySnapshotEntry {
                hive: *hive,
                path: path.clone(),
                name: name.clone(),
                before: before.clone(),
                after: after.clone(),
            }),
            altair_pm::debloat::PlannedOp::SetService {
                name,
                before,
                after,
                ..
            } => snapshot.service_entries.push(ServiceSnapshotEntry {
                name: name.clone(),
                before: *before,
                after: *after,
            }),
            altair_pm::debloat::PlannedOp::SetTask {
                task_path,
                before,
                after,
                ..
            } => snapshot.task_entries.push(TaskSnapshotEntry {
                task_path: task_path.clone(),
                before: *before,
                after: *after,
            }),
            altair_pm::debloat::PlannedOp::SetOptionalFeature {
                feature_name,
                before,
                after,
                ..
            } => snapshot
                .optional_feature_entries
                .push(OptionalFeatureSnapshotEntry {
                    feature_name: feature_name.clone(),
                    before: *before,
                    after: *after,
                }),
            altair_pm::debloat::PlannedOp::RemoveAppx {
                display_name,
                package_name,
                package_full_name,
                reinstall_winget_id,
                reinstall_msstore_id,
                all_users,
                ..
            } => snapshot.removed_apps.push(RemovedAppxSnapshotEntry {
                display_name: display_name.clone(),
                package_name: package_name.clone(),
                package_full_name: package_full_name.clone(),
                reinstall_winget_id: reinstall_winget_id.clone(),
                reinstall_msstore_id: reinstall_msstore_id.clone(),
                all_users: *all_users,
            }),
        }
    }

    // FAIL-CLOSED: Save snapshot + UTF-16LE .reg backup BEFORE touching the OS!
    save_snapshot(&snaps_root, &mut snapshot)?;

    let mut report = DebloatApplyReport {
        snapshot_id: Some(snapshot.id.clone()),
        reg_backup_path: snapshot.reg_backup_path.clone(),
        restart_explorer: plan.restart_explorer,
        reboot_recommended: plan.reboot_recommended,
        applied_tweak_ids: plan.applied_tweak_ids.clone(),
        ..Default::default()
    };

    // 1. User-scope ops run directly with ZERO UAC!
    let backend = WindowsDebloatBackend::new(prefer_pwsh7);
    for op in &plan.user_ops {
        let res = match op {
            altair_pm::debloat::PlannedOp::WriteRegistry {
                hive,
                path,
                name,
                after,
                ..
            } => {
                if matches!(after, altair_core::RegValue::DeleteValue) {
                    backend.delete_registry_value(*hive, path, name)
                } else {
                    backend.write_registry(*hive, path, name, after)
                }
            }
            altair_pm::debloat::PlannedOp::RemoveAppx {
                package_full_name,
                package_family_name,
                all_users,
                ..
            } => backend.remove_appx_package(package_full_name, package_family_name, *all_users),
            _ => Ok(()),
        };
        if let Err(err) = res {
            report
                .failed
                .push(("User-scope op".into(), err.to_string()));
        } else {
            report.succeeded += 1;
            if let Some(mismatch) = verify_single_op(op, &backend) {
                report.verification_mismatches.push(mismatch);
            }
        }
    }

    // 2. Admin-scope ops execute inside ONE single UAC altair-elevator.exe invocation!
    if !plan.admin_ops.is_empty() {
        let rp_req = create_restore_point.then(|| altair_pm::uninstaller::RestorePointRequest {
            description: format!("Altair Debloater — {}", plan.label),
        });
        if is_elevated {
            if let Some(req) = rp_req {
                let outcome = tokio::task::spawn_blocking(move || {
                    altair_pm::uninstaller::create_restore_point(&req)
                })
                .await
                .ok();
                report.restore_point_message = outcome.map(|o| o.message);
            }
            for op in &plan.admin_ops {
                let res = match op {
                    altair_pm::debloat::PlannedOp::WriteRegistry {
                        hive,
                        path,
                        name,
                        after,
                        ..
                    } => {
                        if matches!(after, altair_core::RegValue::DeleteValue) {
                            backend.delete_registry_value(*hive, path, name)
                        } else {
                            backend.write_registry(*hive, path, name, after)
                        }
                    }
                    altair_pm::debloat::PlannedOp::SetService { name, after, .. } => {
                        backend.set_service_start(name, *after)
                    }
                    altair_pm::debloat::PlannedOp::SetTask {
                        task_path, after, ..
                    } => backend.set_scheduled_task_enabled(task_path, *after),
                    altair_pm::debloat::PlannedOp::SetOptionalFeature {
                        feature_name,
                        after,
                        ..
                    } => backend.set_optional_feature_enabled(feature_name, *after),
                    altair_pm::debloat::PlannedOp::RemoveAppx {
                        package_full_name,
                        package_family_name,
                        all_users,
                        ..
                    } => backend.remove_appx_package(
                        package_full_name,
                        package_family_name,
                        *all_users,
                    ),
                };
                if let Err(err) = res {
                    report.failed.push(("System op".into(), err.to_string()));
                } else {
                    report.succeeded += 1;
                    if let Some(mismatch) = verify_single_op(op, &backend) {
                        report.verification_mismatches.push(mismatch);
                    }
                }
            }
        } else {
            let mut elev_ops = Vec::with_capacity(plan.admin_ops.len());
            let mut elev_plan_indices = Vec::with_capacity(plan.admin_ops.len());
            for (plan_idx, op) in plan.admin_ops.iter().enumerate() {
                if let Some(eop) = planned_op_to_elevated(op) {
                    elev_ops.push(eop);
                    elev_plan_indices.push(plan_idx);
                }
            }
            let (rp_msg, outcomes) = altair_pm::run_elevated_debloat_ops(elev_ops, rp_req).await;
            report.restore_point_message = rp_msg;
            for (idx, r) in outcomes {
                match r {
                    Ok(()) => {
                        report.succeeded += 1;
                        if let Some(&plan_idx) = elev_plan_indices.get(idx)
                            && let Some(op) = plan.admin_ops.get(plan_idx)
                            && let Some(mismatch) = verify_single_op(op, &backend)
                        {
                            report.verification_mismatches.push(mismatch);
                        }
                    }
                    Err(err) => report
                        .failed
                        .push((format!("System op #{idx}"), err.to_string())),
                }
            }
        }
    }

    if let Some(ref msg) = report.restore_point_message
        && let Some(seq) = parse_restore_point_sequence(msg)
    {
        let _ = update_snapshot_restore_point_seq(&snaps_root, &snapshot.id, seq);
    }

    let _ = prune_old_snapshots(&snaps_root, 30);
    Ok(report)
}
