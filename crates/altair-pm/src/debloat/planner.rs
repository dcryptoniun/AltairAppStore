//! Debloat planner, live state evaluator, health scorer, drift detector, and fail-closed
//! snapshot-first executor (with verify-after-apply!).

use crate::debloat::backend::{DebloatBackend, InstalledAppxPackage};
use crate::debloat::env::SystemEnvironment;
use crate::debloat::safety::{
    check_tweak_compatibility, validate_appx_package_name, validate_tweak_for_execution,
};
use crate::debloat::snapshot::{
    DebloatSnapshot, OptionalFeatureSnapshotEntry, RegistrySnapshotEntry, RemovedAppxSnapshotEntry,
    ServiceSnapshotEntry, TaskSnapshotEntry, make_snapshot_id, prune_old_snapshots, save_snapshot,
};
use altair_core::{
    AppClassification, BloatAppRule, DebloatPreset, DebloatTweakDef, HardwareWarningTag, RegHive,
    RegUndoSpec, RegValue, RiskLevel, ServiceStartMode, TweakAction, TweakCategory, TweakState,
};
use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

/// Single evaluated AppX/MSIX package enriched with Altair's 3-way classification rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluatedAppxApp {
    pub package: InstalledAppxPackage,
    pub display_name: String,
    pub publisher_label: String,
    pub classification: AppClassification,
    pub risk: RiskLevel,
    pub summary: String,
    pub reinstall_winget_id: Option<String>,
    pub reinstall_msstore_id: Option<String>,
    pub is_protected: bool,
    pub default_checked_in_preset: bool,
}

/// Live evaluated state of a single tweak plus per-action before-value snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluatedTweak {
    pub def: DebloatTweakDef,
    pub state: TweakState,
    pub current_values: Vec<(String, String)>,
}

/// Aggregate dashboard summary displayed on the Debloater Overview tab.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DebloatHealthSummary {
    pub total_tweaks: usize,
    pub applied_tweaks: usize,
    pub safe_pending: usize,
    pub privacy_telemetry_applied: usize,
    pub privacy_telemetry_total: usize,
    pub ai_suppressed: usize,
    pub ai_total: usize,
    pub ads_suppressed: usize,
    pub ads_total: usize,
    pub bloat_candidates_installed: usize,
    pub cleanliness_score: u8,
}

/// A tweak that was previously applied by the user but silently reverted (e.g. by Windows Update).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftItem {
    pub tweak_id: String,
    pub title: String,
    pub risk: RiskLevel,
    pub current_state: TweakState,
}

/// Human-readable preview row shown inside the Pre-Apply Diff modal and `debloat plan`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffItem {
    pub label: String,
    pub target: String,
    pub before: String,
    pub after: String,
    pub risk: RiskLevel,
    pub requires_admin: bool,
}

/// Concrete typed operation dispatched by the executor (user-scope directly, admin-scope batched).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannedOp {
    WriteRegistry {
        tweak_id: String,
        hive: RegHive,
        path: String,
        name: String,
        before: Option<RegValue>,
        after: RegValue,
    },
    SetService {
        tweak_id: String,
        name: String,
        before: ServiceStartMode,
        after: ServiceStartMode,
    },
    SetTask {
        tweak_id: String,
        task_path: String,
        before: bool,
        after: bool,
    },
    SetOptionalFeature {
        tweak_id: String,
        feature_name: String,
        before: bool,
        after: bool,
    },
    RemoveAppx {
        display_name: String,
        package_name: String,
        package_full_name: String,
        package_family_name: String,
        reinstall_winget_id: Option<String>,
        reinstall_msstore_id: Option<String>,
        all_users: bool,
    },
}

impl PlannedOp {
    pub fn requires_admin(&self) -> bool {
        match self {
            Self::WriteRegistry { hive, .. } => matches!(hive, RegHive::Hklm),
            Self::SetService { .. } | Self::SetTask { .. } | Self::SetOptionalFeature { .. } => {
                true
            }
            Self::RemoveAppx { all_users, .. } => *all_users,
        }
    }
}

/// Full execution plan separated into zero-UAC user operations and batched admin operations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DebloatExecutionPlan {
    pub label: String,
    pub diffs: Vec<DiffItem>,
    pub user_ops: Vec<PlannedOp>,
    pub admin_ops: Vec<PlannedOp>,
    pub warnings: Vec<HardwareWarningTag>,
    pub requires_advanced_confirm: bool,
    pub restart_explorer: bool,
    pub reboot_recommended: bool,
    pub skipped: Vec<(String, String)>,
    pub applied_tweak_ids: Vec<String>,
}

impl DebloatExecutionPlan {
    pub fn is_empty(&self) -> bool {
        self.user_ops.is_empty() && self.admin_ops.is_empty()
    }

    pub fn requires_admin(&self) -> bool {
        !self.admin_ops.is_empty()
    }

    pub fn total_ops(&self) -> usize {
        self.user_ops.len() + self.admin_ops.len()
    }
}

/// Outcome returned after executing a [`DebloatExecutionPlan`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DebloatApplyReport {
    pub snapshot_id: Option<String>,
    pub reg_backup_path: Option<std::path::PathBuf>,
    pub restore_point_message: Option<String>,
    pub succeeded: usize,
    pub failed: Vec<(String, String)>,
    pub verification_mismatches: Vec<String>,
    pub restart_explorer: bool,
    pub reboot_recommended: bool,
    pub applied_tweak_ids: Vec<String>,
}

/// Complete live scan payload stored inside `AltairState`.
#[derive(Debug, Clone)]
pub struct DebloatScanResult {
    pub env: SystemEnvironment,
    pub tweaks: Vec<EvaluatedTweak>,
    pub appx_apps: Vec<EvaluatedAppxApp>,
    pub summary: DebloatHealthSummary,
}

fn values_match(current: Option<&RegValue>, expected: &RegValue) -> bool {
    match (current, expected) {
        (None, RegValue::DeleteValue) => true,
        (Some(a), b) => a == b,
        _ => false,
    }
}

fn format_opt_reg(val: Option<&RegValue>) -> String {
    match val {
        None | Some(RegValue::DeleteValue) => "(absent)".to_string(),
        Some(v) => v.display_short(),
    }
}

/// Evaluates all declarative tweaks against `backend` and detects `Applied` / `Default` / `Partial` / `Unsupported` / `Policy-Locked`.
pub fn evaluate_all_tweaks(
    tweaks: &[DebloatTweakDef],
    backend: &dyn DebloatBackend,
    env: &SystemEnvironment,
) -> Vec<EvaluatedTweak> {
    let mut out = Vec::with_capacity(tweaks.len());
    for def in tweaks {
        if let Err(reason) = check_tweak_compatibility(def, env) {
            out.push(EvaluatedTweak {
                def: def.clone(),
                state: TweakState::Unsupported(reason),
                current_values: Vec::new(),
            });
            continue;
        }
        if env.is_mdm_or_domain_managed
            && def.warnings.contains(&HardwareWarningTag::EnterprisePolicy)
        {
            out.push(EvaluatedTweak {
                def: def.clone(),
                state: TweakState::ManagedByPolicy,
                current_values: Vec::new(),
            });
            continue;
        }

        let mut matched = 0usize;
        let mut total = 0usize;
        let mut current_values = Vec::new();
        let mut any_error = false;

        for action in &def.actions {
            total += 1;
            match action {
                TweakAction::Registry {
                    hive,
                    path,
                    name,
                    apply,
                    ..
                } => match backend.read_registry(*hive, path, name) {
                    Ok(cur) => {
                        if values_match(cur.as_ref(), apply) {
                            matched += 1;
                        }
                        current_values
                            .push((action.display_target(), format_opt_reg(cur.as_ref())));
                    }
                    Err(_) => {
                        any_error = true;
                        current_values.push((action.display_target(), "unreadable".into()));
                    }
                },
                TweakAction::Service {
                    name, apply_start, ..
                } => match backend.read_service_start(name) {
                    Ok(Some(mode)) => {
                        if mode == *apply_start {
                            matched += 1;
                        }
                        current_values.push((action.display_target(), mode.label().to_string()));
                    }
                    Ok(None) => {
                        current_values.push((action.display_target(), "not installed".into()));
                    }
                    Err(_) => {
                        any_error = true;
                        current_values.push((action.display_target(), "unreadable".into()));
                    }
                },
                TweakAction::ScheduledTask {
                    task_path,
                    apply_enabled,
                    ..
                } => match backend.read_scheduled_task_enabled(task_path) {
                    Ok(Some(enabled)) => {
                        if enabled == *apply_enabled {
                            matched += 1;
                        }
                        current_values.push((
                            action.display_target(),
                            if enabled { "Enabled" } else { "Disabled" }.into(),
                        ));
                    }
                    Ok(None) => {
                        current_values.push((action.display_target(), "not present".into()));
                    }
                    Err(_) => {
                        any_error = true;
                        current_values.push((action.display_target(), "unreadable".into()));
                    }
                },
                TweakAction::OptionalFeature {
                    feature_name,
                    apply_enabled,
                } => match backend.read_optional_feature_enabled(feature_name) {
                    Ok(Some(enabled)) => {
                        if enabled == *apply_enabled {
                            matched += 1;
                        }
                        current_values.push((
                            action.display_target(),
                            if enabled { "Enabled" } else { "Disabled" }.into(),
                        ));
                    }
                    Ok(None) => {
                        current_values.push((action.display_target(), "not installed".into()));
                    }
                    Err(_) => {
                        any_error = true;
                        current_values.push((action.display_target(), "unreadable".into()));
                    }
                },
            }
        }

        let state = if any_error && matched == 0 {
            TweakState::Unknown
        } else if total > 0 && matched == total {
            TweakState::Applied
        } else if matched > 0 {
            TweakState::Partial
        } else {
            TweakState::Default
        };

        out.push(EvaluatedTweak {
            def: def.clone(),
            state,
            current_values,
        });
    }
    out
}

/// Enriches discovered AppX packages with Altair's 3-way classification rules.
pub fn classify_appx_packages(
    packages: Vec<InstalledAppxPackage>,
    rules: &[BloatAppRule],
) -> Vec<EvaluatedAppxApp> {
    let mut out = Vec::with_capacity(packages.len());
    for pkg in packages {
        let matched = rules.iter().find(|r| r.matches_package_name(&pkg.name));
        let hard_protected = pkg.is_protected();
        let (
            classification,
            risk,
            display_name,
            publisher_label,
            summary,
            winget_id,
            msstore_id,
            default_checked,
        ) = if let Some(rule) = matched {
            let cls = if hard_protected {
                AppClassification::ProtectedSystem
            } else {
                rule.classification
            };
            (
                cls,
                rule.risk,
                rule.display_name.clone(),
                rule.publisher.clone(),
                rule.summary.clone(),
                rule.reinstall_winget_id.clone(),
                rule.reinstall_msstore_id.clone(),
                rule.default_checked_in_preset && cls == AppClassification::BloatCandidate,
            )
        } else if hard_protected {
            (
                AppClassification::ProtectedSystem,
                RiskLevel::Advanced,
                pkg.name.clone(),
                clean_publisher(&pkg.publisher),
                "Protected Windows framework or system component.".to_string(),
                None,
                None,
                false,
            )
        } else {
            (
                AppClassification::OptionalChoice,
                RiskLevel::Moderate,
                pkg.name.clone(),
                clean_publisher(&pkg.publisher),
                "Installed Microsoft Store / MSIX package (never auto-selected).".to_string(),
                None,
                None,
                false,
            )
        };

        let is_protected = hard_protected || classification == AppClassification::ProtectedSystem;
        out.push(EvaluatedAppxApp {
            package: pkg,
            display_name,
            publisher_label,
            classification,
            risk,
            summary,
            reinstall_winget_id: winget_id,
            reinstall_msstore_id: msstore_id,
            is_protected,
            default_checked_in_preset: default_checked && !is_protected,
        });
    }

    out.sort_by(|a, b| {
        let rank = |c: AppClassification| match c {
            AppClassification::BloatCandidate => 0u8,
            AppClassification::OptionalChoice => 1u8,
            AppClassification::GamingXbox => 2u8,
            AppClassification::ProtectedSystem => 3u8,
        };
        rank(a.classification)
            .cmp(&rank(b.classification))
            .then_with(|| {
                a.display_name
                    .to_ascii_lowercase()
                    .cmp(&b.display_name.to_ascii_lowercase())
            })
    });
    out
}

fn clean_publisher(raw: &str) -> String {
    for part in raw.split(',') {
        let trimmed = part.trim();
        if let Some(val) = trimmed.strip_prefix("CN=") {
            return val.trim_matches('"').to_string();
        }
    }
    raw.trim().to_string()
}

/// Computes high-level cleanliness metrics for the Debloater Overview dashboard.
pub fn compute_health_summary(
    tweaks: &[EvaluatedTweak],
    appx_apps: &[EvaluatedAppxApp],
) -> DebloatHealthSummary {
    let editable: Vec<&EvaluatedTweak> = tweaks.iter().filter(|t| t.state.is_editable()).collect();
    let total_tweaks = editable.len();
    let applied_tweaks = editable.iter().filter(|t| t.state.is_applied()).count();
    let safe_pending = editable
        .iter()
        .filter(|t| t.def.risk == RiskLevel::Safe && !t.state.is_applied())
        .count();

    let count_cat = |cat: TweakCategory| {
        let items: Vec<&&EvaluatedTweak> =
            editable.iter().filter(|t| t.def.category == cat).collect();
        let done = items.iter().filter(|t| t.state.is_applied()).count();
        (done, items.len())
    };
    let (privacy_telemetry_applied, privacy_telemetry_total) =
        count_cat(TweakCategory::PrivacyTelemetry);
    let (ai_suppressed, ai_total) = count_cat(TweakCategory::WindowsAi);
    let (ads_suppressed, ads_total) = count_cat(TweakCategory::AdsSuggestions);

    let bloat_candidates_installed = appx_apps
        .iter()
        .filter(|a| a.classification == AppClassification::BloatCandidate && !a.is_protected)
        .count();

    // Weighted cleanliness score (0..=100) emphasizing safe privacy/ad/AI defaults and zero promo bloat.
    let safe_total = editable
        .iter()
        .filter(|t| t.def.risk == RiskLevel::Safe)
        .count()
        .max(1);
    let safe_done = editable
        .iter()
        .filter(|t| t.def.risk == RiskLevel::Safe && t.state.is_applied())
        .count();
    let tweak_score = (safe_done as f32 / safe_total as f32) * 75.0;
    let bloat_penalty = (bloat_candidates_installed.min(10) as f32) * 2.5;
    let cleanliness_score = (tweak_score + (25.0 - bloat_penalty))
        .clamp(0.0, 100.0)
        .round() as u8;

    DebloatHealthSummary {
        total_tweaks,
        applied_tweaks,
        safe_pending,
        privacy_telemetry_applied,
        privacy_telemetry_total,
        ai_suppressed,
        ai_total,
        ads_suppressed,
        ads_total,
        bloat_candidates_installed,
        cleanliness_score,
    }
}

/// Runs a complete read-only scan of the system environment, tweaks, and installed AppX packages.
pub fn scan_debloat_state(
    tweaks: &[DebloatTweakDef],
    bloat_rules: &[BloatAppRule],
    backend: &dyn DebloatBackend,
) -> DebloatScanResult {
    let mut env = backend.system_environment();
    let raw_appx = backend.list_appx_packages().unwrap_or_default();
    let appx_apps = classify_appx_packages(raw_appx, bloat_rules);
    env.has_xbox_apps = appx_apps
        .iter()
        .any(|a| a.classification == AppClassification::GamingXbox);
    let evaluated_tweaks = evaluate_all_tweaks(tweaks, backend, &env);
    let summary = compute_health_summary(&evaluated_tweaks, &appx_apps);
    DebloatScanResult {
        env,
        tweaks: evaluated_tweaks,
        appx_apps,
        summary,
    }
}

/// Detects tweaks that the user previously applied but Windows Update silently reverted.
pub fn detect_profile_drift(
    saved_tweak_ids: &[String],
    evaluated: &[EvaluatedTweak],
) -> Vec<DriftItem> {
    let saved: HashSet<&str> = saved_tweak_ids.iter().map(String::as_str).collect();
    evaluated
        .iter()
        .filter(|t| {
            saved.contains(t.def.id.as_str()) && t.state.is_editable() && !t.state.is_applied()
        })
        .map(|t| DriftItem {
            tweak_id: t.def.id.clone(),
            title: t.def.title.clone(),
            risk: t.def.risk,
            current_state: t.state.clone(),
        })
        .collect()
}

/// Computes staged tweak & AppX selections for a preset (never auto-selects Protected/Optional/Gaming apps!).
pub fn stage_preset(
    preset: &DebloatPreset,
    scan: &DebloatScanResult,
) -> (BTreeMap<String, bool>, BTreeSet<String>) {
    let mut staged_tweaks = BTreeMap::new();
    let mut staged_apps = BTreeSet::new();

    if preset.id == "windows-defaults" {
        for t in &scan.tweaks {
            if t.state.is_editable() && matches!(t.state, TweakState::Applied | TweakState::Partial)
            {
                staged_tweaks.insert(t.def.id.clone(), false);
            }
        }
        return (staged_tweaks, staged_apps);
    }

    let wanted: HashSet<&str> = preset.tweak_ids.iter().map(String::as_str).collect();
    for t in &scan.tweaks {
        if wanted.contains(t.def.id.as_str()) && t.state.is_editable() && !t.state.is_applied() {
            staged_tweaks.insert(t.def.id.clone(), true);
        }
    }

    for app in &scan.appx_apps {
        if app.is_protected || app.classification != AppClassification::BloatCandidate {
            continue;
        }
        let matches_preset = preset.bloat_app_patterns.iter().any(|pat| {
            let p = pat.to_ascii_lowercase();
            let n = app.package.name.to_ascii_lowercase();
            if p.ends_with('.') {
                n.starts_with(&p)
            } else {
                n == p
            }
        });
        if matches_preset {
            staged_apps.insert(app.package.package_full_name.clone());
        }
    }

    (staged_tweaks, staged_apps)
}

/// Builds a strictly validated, previewable execution plan split into zero-UAC `user_ops`
/// and single-UAC batched `admin_ops`.
pub fn build_execution_plan(
    label: &str,
    tweaks: &[DebloatTweakDef],
    staged_tweaks: &BTreeMap<String, bool>,
    appx_apps: &[EvaluatedAppxApp],
    staged_appx_full_names: &BTreeSet<String>,
    remove_all_users: bool,
    backend: &dyn DebloatBackend,
) -> DebloatExecutionPlan {
    let env = backend.system_environment();
    let by_id: BTreeMap<&str, &DebloatTweakDef> =
        tweaks.iter().map(|t| (t.id.as_str(), t)).collect();
    let mut plan = DebloatExecutionPlan {
        label: label.to_string(),
        ..Default::default()
    };
    let mut warnings_set = BTreeSet::new();

    for (tweak_id, &enable) in staged_tweaks {
        let Some(def) = by_id.get(tweak_id.as_str()).copied() else {
            plan.skipped
                .push((tweak_id.clone(), "Unknown tweak ID".into()));
            continue;
        };
        if let Err(err) = validate_tweak_for_execution(def, &env) {
            plan.skipped.push((def.title.clone(), err.to_string()));
            continue;
        }
        if enable {
            plan.applied_tweak_ids.push(def.id.clone());
            if def.risk == RiskLevel::Advanced {
                plan.requires_advanced_confirm = true;
            }
            if def.restart_explorer {
                plan.restart_explorer = true;
            }
            if def.reboot_recommended {
                plan.reboot_recommended = true;
            }
            for w in &def.warnings {
                warnings_set.insert(*w);
            }
        }

        for action in &def.actions {
            match action {
                TweakAction::Registry {
                    hive,
                    path,
                    name,
                    apply,
                    undo,
                } => {
                    let before = backend.read_registry(*hive, path, name).ok().flatten();
                    let target_val = if enable {
                        apply.clone()
                    } else {
                        match undo {
                            RegUndoSpec::RestorePrevious | RegUndoSpec::DeleteValue => {
                                RegValue::DeleteValue
                            }
                            RegUndoSpec::Value(v) => v.clone(),
                        }
                    };
                    if values_match(before.as_ref(), &target_val) {
                        continue;
                    }
                    let op = PlannedOp::WriteRegistry {
                        tweak_id: def.id.clone(),
                        hive: *hive,
                        path: path.clone(),
                        name: name.clone(),
                        before: before.clone(),
                        after: target_val.clone(),
                    };
                    plan.diffs.push(DiffItem {
                        label: def.title.clone(),
                        target: action.display_target(),
                        before: format_opt_reg(before.as_ref()),
                        after: target_val.display_short(),
                        risk: def.risk,
                        requires_admin: op.requires_admin(),
                    });
                    if op.requires_admin() {
                        plan.admin_ops.push(op);
                    } else {
                        plan.user_ops.push(op);
                    }
                }
                TweakAction::Service {
                    name,
                    apply_start,
                    undo_start,
                } => {
                    let Some(before) = backend.read_service_start(name).ok().flatten() else {
                        continue;
                    };
                    let after = if enable { *apply_start } else { *undo_start };
                    if before == after {
                        continue;
                    }
                    let op = PlannedOp::SetService {
                        tweak_id: def.id.clone(),
                        name: name.clone(),
                        before,
                        after,
                    };
                    plan.diffs.push(DiffItem {
                        label: def.title.clone(),
                        target: action.display_target(),
                        before: before.label().to_string(),
                        after: after.label().to_string(),
                        risk: def.risk,
                        requires_admin: true,
                    });
                    plan.admin_ops.push(op);
                }
                TweakAction::ScheduledTask {
                    task_path,
                    apply_enabled,
                    undo_enabled,
                } => {
                    let Some(before) = backend
                        .read_scheduled_task_enabled(task_path)
                        .ok()
                        .flatten()
                    else {
                        continue;
                    };
                    let after = if enable {
                        *apply_enabled
                    } else {
                        *undo_enabled
                    };
                    if before == after {
                        continue;
                    }
                    let op = PlannedOp::SetTask {
                        tweak_id: def.id.clone(),
                        task_path: task_path.clone(),
                        before,
                        after,
                    };
                    plan.diffs.push(DiffItem {
                        label: def.title.clone(),
                        target: action.display_target(),
                        before: if before { "Enabled" } else { "Disabled" }.into(),
                        after: if after { "Enabled" } else { "Disabled" }.into(),
                        risk: def.risk,
                        requires_admin: true,
                    });
                    plan.admin_ops.push(op);
                }
                TweakAction::OptionalFeature {
                    feature_name,
                    apply_enabled,
                } => {
                    let Some(before) = backend
                        .read_optional_feature_enabled(feature_name)
                        .ok()
                        .flatten()
                    else {
                        continue;
                    };
                    let after = if enable {
                        *apply_enabled
                    } else {
                        !*apply_enabled
                    };
                    if before == after {
                        continue;
                    }
                    let op = PlannedOp::SetOptionalFeature {
                        tweak_id: def.id.clone(),
                        feature_name: feature_name.clone(),
                        before,
                        after,
                    };
                    plan.diffs.push(DiffItem {
                        label: def.title.clone(),
                        target: action.display_target(),
                        before: if before { "Enabled" } else { "Disabled" }.into(),
                        after: if after { "Enabled" } else { "Disabled" }.into(),
                        risk: def.risk,
                        requires_admin: true,
                    });
                    plan.admin_ops.push(op);
                }
            }
        }
    }

    for full_name in staged_appx_full_names {
        let Some(app) = appx_apps
            .iter()
            .find(|a| a.package.package_full_name == *full_name)
        else {
            continue;
        };
        if app.is_protected {
            plan.skipped.push((
                app.display_name.clone(),
                "Protected Windows component".into(),
            ));
            continue;
        }
        if let Err(err) = validate_appx_package_name(&app.package.package_full_name) {
            plan.skipped
                .push((app.display_name.clone(), err.to_string()));
            continue;
        }
        if remove_all_users || app.risk == RiskLevel::Advanced {
            plan.requires_advanced_confirm = true;
        }
        if app.classification == AppClassification::GamingXbox {
            warnings_set.insert(HardwareWarningTag::XboxGaming);
        }
        let op = PlannedOp::RemoveAppx {
            display_name: app.display_name.clone(),
            package_name: app.package.name.clone(),
            package_full_name: app.package.package_full_name.clone(),
            package_family_name: app.package.package_family_name.clone(),
            reinstall_winget_id: app.reinstall_winget_id.clone(),
            reinstall_msstore_id: app.reinstall_msstore_id.clone(),
            all_users: remove_all_users,
        };
        plan.diffs.push(DiffItem {
            label: format!("Remove {}", app.display_name),
            target: app.package.name.clone(),
            before: format!(
                "Installed ({})",
                if remove_all_users {
                    "All Users + Provisioned"
                } else {
                    "Current User"
                }
            ),
            after: "Removed".to_string(),
            risk: app.risk,
            requires_admin: remove_all_users,
        });
        if remove_all_users {
            plan.admin_ops.push(op);
        } else {
            plan.user_ops.push(op);
        }
    }

    plan.warnings = warnings_set.into_iter().collect();
    plan
}

/// Captures a fail-closed snapshot before executing, runs operations via `backend`,
/// verifies live post-apply state, and returns a detailed [`DebloatApplyReport`].
pub fn execute_plan_with_backend(
    plan: &DebloatExecutionPlan,
    snapshots_root: &Path,
    backend: &dyn DebloatBackend,
) -> Result<DebloatApplyReport> {
    let mut report = DebloatApplyReport {
        restart_explorer: plan.restart_explorer,
        reboot_recommended: plan.reboot_recommended,
        applied_tweak_ids: plan.applied_tweak_ids.clone(),
        ..Default::default()
    };

    if plan.is_empty() {
        return Ok(report);
    }

    let mut snapshot = DebloatSnapshot {
        id: make_snapshot_id(&plan.label),
        label: plan.label.clone(),
        created_at: Utc::now(),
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
            PlannedOp::WriteRegistry {
                hive,
                path,
                name,
                before,
                after,
                ..
            } => {
                snapshot.registry_entries.push(RegistrySnapshotEntry {
                    hive: *hive,
                    path: path.clone(),
                    name: name.clone(),
                    before: before.clone(),
                    after: after.clone(),
                });
            }
            PlannedOp::SetService {
                name,
                before,
                after,
                ..
            } => {
                snapshot.service_entries.push(ServiceSnapshotEntry {
                    name: name.clone(),
                    before: *before,
                    after: *after,
                });
            }
            PlannedOp::SetTask {
                task_path,
                before,
                after,
                ..
            } => {
                snapshot.task_entries.push(TaskSnapshotEntry {
                    task_path: task_path.clone(),
                    before: *before,
                    after: *after,
                });
            }
            PlannedOp::RemoveAppx {
                display_name,
                package_name,
                package_full_name,
                reinstall_winget_id,
                reinstall_msstore_id,
                all_users,
                ..
            } => {
                snapshot.removed_apps.push(RemovedAppxSnapshotEntry {
                    display_name: display_name.clone(),
                    package_name: package_name.clone(),
                    package_full_name: package_full_name.clone(),
                    reinstall_winget_id: reinstall_winget_id.clone(),
                    reinstall_msstore_id: reinstall_msstore_id.clone(),
                    all_users: *all_users,
                });
            }
            PlannedOp::SetOptionalFeature {
                feature_name,
                before,
                after,
                ..
            } => {
                snapshot
                    .optional_feature_entries
                    .push(OptionalFeatureSnapshotEntry {
                        feature_name: feature_name.clone(),
                        before: *before,
                        after: *after,
                    });
            }
        }
    }

    // FAIL-CLOSED: Refuse to mutate the OS if snapshot persistence fails!
    save_snapshot(snapshots_root, &mut snapshot)?;
    report.snapshot_id = Some(snapshot.id.clone());
    report.reg_backup_path = snapshot.reg_backup_path.clone();

    for op in plan.user_ops.iter().chain(plan.admin_ops.iter()) {
        let (target_label, res) = apply_single_op(op, backend);
        match res {
            Ok(()) => {
                report.succeeded += 1;
                if let Some(mismatch) = verify_single_op(op, backend) {
                    report.verification_mismatches.push(mismatch);
                }
            }
            Err(err) => report.failed.push((target_label, err.to_string())),
        }
    }

    let _ = prune_old_snapshots(snapshots_root, 30);
    Ok(report)
}

fn apply_single_op(op: &PlannedOp, backend: &dyn DebloatBackend) -> (String, Result<()>) {
    match op {
        PlannedOp::WriteRegistry {
            hive,
            path,
            name,
            after,
            ..
        } => {
            let lbl = format!("{}\\{path} → {name}", hive.display_prefix());
            let res = if matches!(after, RegValue::DeleteValue) {
                backend.delete_registry_value(*hive, path, name)
            } else {
                backend.write_registry(*hive, path, name, after)
            };
            (lbl, res)
        }
        PlannedOp::SetService { name, after, .. } => (
            format!("Service: {name}"),
            backend.set_service_start(name, *after),
        ),
        PlannedOp::SetTask {
            task_path, after, ..
        } => (
            format!("Task: {task_path}"),
            backend.set_scheduled_task_enabled(task_path, *after),
        ),
        PlannedOp::SetOptionalFeature {
            feature_name,
            after,
            ..
        } => (
            format!("Feature: {feature_name}"),
            backend.set_optional_feature_enabled(feature_name, *after),
        ),
        PlannedOp::RemoveAppx {
            display_name,
            package_full_name,
            package_family_name,
            all_users,
            ..
        } => (
            format!("App: {display_name}"),
            backend.remove_appx_package(package_full_name, package_family_name, *all_users),
        ),
    }
}

pub fn verify_single_op(op: &PlannedOp, backend: &dyn DebloatBackend) -> Option<String> {
    match op {
        PlannedOp::WriteRegistry {
            hive,
            path,
            name,
            after,
            ..
        } => {
            let actual = backend.read_registry(*hive, path, name).ok().flatten();
            if !values_match(actual.as_ref(), after) {
                return Some(format!(
                    "{}\\{path} → {name}: expected {}, got {}",
                    hive.display_prefix(),
                    after.display_short(),
                    format_opt_reg(actual.as_ref())
                ));
            }
            None
        }
        PlannedOp::SetService { name, after, .. } => {
            let actual = backend.read_service_start(name).ok().flatten();
            if actual != Some(*after) {
                return Some(format!(
                    "Service {name}: expected {}, got {:?}",
                    after.label(),
                    actual
                ));
            }
            None
        }
        PlannedOp::SetTask {
            task_path, after, ..
        } => {
            let actual = backend
                .read_scheduled_task_enabled(task_path)
                .ok()
                .flatten();
            if actual != Some(*after) {
                return Some(format!("Task {task_path}: verification mismatch"));
            }
            None
        }
        PlannedOp::SetOptionalFeature {
            feature_name,
            after,
            ..
        } => {
            let actual = backend
                .read_optional_feature_enabled(feature_name)
                .ok()
                .flatten();
            if actual != Some(*after) {
                return Some(format!("Feature {feature_name}: verification mismatch"));
            }
            None
        }
        PlannedOp::RemoveAppx { .. } => None,
    }
}

/// Converts an admin-scope [`PlannedOp`] into a strictly typed [`crate::elevated::ElevatedDebloatOp`]
/// executed under a single UAC prompt inside `altair-elevator.exe`.
pub fn planned_op_to_elevated(op: &PlannedOp) -> Option<crate::elevated::ElevatedDebloatOp> {
    use crate::elevated::ElevatedDebloatOp;
    match op {
        PlannedOp::WriteRegistry {
            hive,
            path,
            name,
            after,
            ..
        } => {
            if matches!(after, RegValue::DeleteValue) {
                Some(ElevatedDebloatOp::DeleteRegistryValue {
                    hive: *hive,
                    path: path.clone(),
                    name: name.clone(),
                })
            } else {
                Some(ElevatedDebloatOp::SetRegistryValue {
                    hive: *hive,
                    path: path.clone(),
                    name: name.clone(),
                    value: after.clone(),
                })
            }
        }
        PlannedOp::SetService { name, after, .. } => Some(ElevatedDebloatOp::SetServiceStart {
            name: name.clone(),
            mode: *after,
        }),
        PlannedOp::SetTask {
            task_path, after, ..
        } => Some(ElevatedDebloatOp::SetScheduledTaskEnabled {
            task_path: task_path.clone(),
            enabled: *after,
        }),
        PlannedOp::SetOptionalFeature {
            feature_name,
            after,
            ..
        } => Some(ElevatedDebloatOp::SetOptionalFeatureEnabled {
            feature_name: feature_name.clone(),
            enabled: *after,
        }),
        PlannedOp::RemoveAppx {
            package_full_name,
            package_family_name,
            all_users,
            ..
        } => Some(ElevatedDebloatOp::RemoveAppxPackage {
            full_name: package_full_name.clone(),
            family_name: package_family_name.clone(),
            all_users: *all_users,
        }),
    }
}
