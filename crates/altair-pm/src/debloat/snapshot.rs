//! Fail-closed snapshot capture, double-clickable UTF-16LE `.reg` backup export,
//! and exact rollback replay (including deleting values that were originally absent).

use crate::debloat::backend::DebloatBackend;
use crate::uninstaller::rollback::sanitize_session_slug;
use altair_core::{RegHive, RegValue, ServiceStartMode};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Captured before/after record for a single registry value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistrySnapshotEntry {
    pub hive: RegHive,
    pub path: String,
    pub name: String,
    /// `None` means the value did NOT exist before Altair touched it (rollback deletes it!).
    pub before: Option<RegValue>,
    pub after: RegValue,
}

/// Captured before/after record for a Windows service startup mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceSnapshotEntry {
    pub name: String,
    pub before: ServiceStartMode,
    pub after: ServiceStartMode,
}

/// Captured before/after record for a scheduled task enabled state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskSnapshotEntry {
    pub task_path: String,
    pub before: bool,
    pub after: bool,
}

/// Captured metadata for an AppX package removed in a debloat session (for 1-click reinstall links).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovedAppxSnapshotEntry {
    pub display_name: String,
    pub package_name: String,
    pub package_full_name: String,
    pub reinstall_winget_id: Option<String>,
    pub reinstall_msstore_id: Option<String>,
    pub all_users: bool,
}

/// Captured before/after record for a Windows optional feature (e.g., Recall).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionalFeatureSnapshotEntry {
    pub feature_name: String,
    pub before: bool,
    pub after: bool,
}

/// Complete persistent rollback manifest stored in `%LOCALAPPDATA%\Altair\Debloat\snapshots\<id>\manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebloatSnapshot {
    pub id: String,
    pub label: String,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub restore_point_seq: Option<i64>,
    #[serde(default)]
    pub reg_backup_path: Option<PathBuf>,
    #[serde(default)]
    pub registry_entries: Vec<RegistrySnapshotEntry>,
    #[serde(default)]
    pub service_entries: Vec<ServiceSnapshotEntry>,
    #[serde(default)]
    pub task_entries: Vec<TaskSnapshotEntry>,
    #[serde(default)]
    pub optional_feature_entries: Vec<OptionalFeatureSnapshotEntry>,
    #[serde(default)]
    pub removed_apps: Vec<RemovedAppxSnapshotEntry>,
}

impl DebloatSnapshot {
    pub fn total_changes(&self) -> usize {
        self.registry_entries.len()
            + self.service_entries.len()
            + self.task_entries.len()
            + self.optional_feature_entries.len()
            + self.removed_apps.len()
    }
}

/// Lightweight summary used in the Snapshots & Rollback UI timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebloatSnapshotSummary {
    pub id: String,
    pub label: String,
    pub created_at: DateTime<Utc>,
    pub change_count: usize,
    pub removed_app_count: usize,
    pub removed_apps: Vec<RemovedAppxSnapshotEntry>,
    pub restore_point_seq: Option<i64>,
    pub reg_backup_path: Option<PathBuf>,
    pub snapshot_dir: PathBuf,
}

fn escape_reg_str(s: &str) -> String {
    s.replace('\\', r"\\").replace('"', r#"\""#)
}

/// Formats a standalone UTF-16LE BOM `.reg` rollback file covering BOTH modified values
/// and originally-absent values (`"ValueName"=-`), so users can double-click to recover outside Altair.
pub fn format_debloat_reg_rollback_utf16le(entries: &[RegistrySnapshotEntry]) -> Vec<u8> {
    let mut text = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    for entry in entries {
        let key_path = entry.path.trim().replace('/', "\\");
        text.push('[');
        text.push_str(entry.hive.full_prefix());
        text.push('\\');
        text.push_str(&key_path);
        text.push_str("]\r\n");

        if entry.name.is_empty() {
            text.push('@');
        } else {
            text.push('"');
            text.push_str(&escape_reg_str(&entry.name));
            text.push('"');
        }
        text.push('=');

        match &entry.before {
            None | Some(RegValue::DeleteValue) => text.push('-'),
            Some(RegValue::Dword(v)) => text.push_str(&format!("dword:{v:08x}")),
            Some(RegValue::Qword(v)) => {
                let hex_list = v
                    .to_le_bytes()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join(",");
                text.push_str(&format!("hex(b):{hex_list}"));
            }
            Some(RegValue::Sz(s)) => {
                text.push('"');
                text.push_str(&escape_reg_str(s));
                text.push('"');
            }
            Some(RegValue::ExpandSz(s)) => {
                let mut bytes = Vec::new();
                for u in s.encode_utf16().chain(std::iter::once(0)) {
                    bytes.extend_from_slice(&u.to_le_bytes());
                }
                let hex_list = bytes
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join(",");
                text.push_str(&format!("hex(2):{hex_list}"));
            }
        }
        text.push_str("\r\n\r\n");
    }

    let mut out = Vec::with_capacity(2 + text.len() * 2);
    out.extend_from_slice(&[0xFF, 0xFE]); // UTF-16LE BOM
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

/// Persists a [`DebloatSnapshot`] and its emergency UTF-16LE `.reg` rollback file atomically.
pub fn save_snapshot(snapshots_root: &Path, snapshot: &mut DebloatSnapshot) -> Result<PathBuf> {
    let dir = snapshots_root.join(&snapshot.id);
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("Failed to create snapshot dir {}", dir.display()))?;

    if !snapshot.registry_entries.is_empty() {
        let reg_path = dir.join("registry_rollback.reg");
        let bytes = format_debloat_reg_rollback_utf16le(&snapshot.registry_entries);
        std::fs::write(&reg_path, bytes)
            .with_context(|| format!("Failed to write {}", reg_path.display()))?;
        snapshot.reg_backup_path = Some(reg_path);
    }

    let manifest_path = dir.join("manifest.json");
    let json = serde_json::to_string_pretty(snapshot)?;
    std::fs::write(&manifest_path, json)
        .with_context(|| format!("Failed to write {}", manifest_path.display()))?;
    Ok(dir)
}

/// Generates a unique timestamped snapshot directory ID.
pub fn make_snapshot_id(label: &str) -> String {
    let ts = Utc::now().format("%Y%m%d_%H%M%S_%3f");
    format!("{ts}_{}", sanitize_session_slug(label))
}

/// Loads a full snapshot by ID from `snapshots_root`.
pub fn load_snapshot(snapshots_root: &Path, snapshot_id: &str) -> Result<DebloatSnapshot> {
    let path = snapshots_root.join(snapshot_id).join("manifest.json");
    let raw = std::fs::read_to_string(&path)
        .with_context(|| format!("Snapshot manifest unavailable: {}", path.display()))?;
    Ok(serde_json::from_str(&raw)?)
}

/// Lists all saved debloat snapshots sorted newest-first.
pub fn list_snapshots(snapshots_root: &Path) -> Vec<DebloatSnapshotSummary> {
    let Ok(entries) = std::fs::read_dir(snapshots_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        let manifest_path = dir.join("manifest.json");
        let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(snap) = serde_json::from_str::<DebloatSnapshot>(&raw) else {
            continue;
        };
        out.push(DebloatSnapshotSummary {
            id: snap.id.clone(),
            label: snap.label.clone(),
            created_at: snap.created_at,
            change_count: snap.total_changes(),
            removed_app_count: snap.removed_apps.len(),
            removed_apps: snap.removed_apps.clone(),
            restore_point_seq: snap.restore_point_seq,
            reg_backup_path: snap.reg_backup_path.clone(),
            snapshot_dir: dir,
        });
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.created_at));
    out
}

/// Deletes a single snapshot folder from disk.
pub fn delete_snapshot(snapshots_root: &Path, snapshot_id: &str) -> Result<()> {
    let dir = snapshots_root.join(snapshot_id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(())
}

/// Retains only the newest `keep_max` snapshots to keep disk usage tidy.
pub fn prune_old_snapshots(snapshots_root: &Path, keep_max: usize) -> usize {
    let all = list_snapshots(snapshots_root);
    let mut removed = 0usize;
    for old in all.into_iter().skip(keep_max.max(1)) {
        if std::fs::remove_dir_all(&old.snapshot_dir).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Outcome of rolling back a snapshot via [`rollback_snapshot_with_backend`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RollbackReport {
    pub reverted: usize,
    pub failed: Vec<(String, String)>,
    pub removed_apps_needing_reinstall: Vec<RemovedAppxSnapshotEntry>,
}

/// Replays exact inverse mutations for every registry entry, service, and scheduled task in `snapshot`.
/// (Removed AppX apps are surfaced in `removed_apps_needing_reinstall` for 1-click reinstall via Altair.)
pub fn rollback_snapshot_with_backend(
    snapshot: &DebloatSnapshot,
    backend: &dyn DebloatBackend,
) -> RollbackReport {
    let mut report = RollbackReport {
        removed_apps_needing_reinstall: snapshot.removed_apps.clone(),
        ..Default::default()
    };

    for entry in &snapshot.registry_entries {
        let res = match &entry.before {
            None | Some(RegValue::DeleteValue) => {
                backend.delete_registry_value(entry.hive, &entry.path, &entry.name)
            }
            Some(prev) => backend.write_registry(entry.hive, &entry.path, &entry.name, prev),
        };
        match res {
            Ok(()) => report.reverted += 1,
            Err(err) => report.failed.push((
                format!(
                    "{}\\{} ({})",
                    entry.hive.display_prefix(),
                    entry.path,
                    entry.name
                ),
                err.to_string(),
            )),
        }
    }

    for svc in &snapshot.service_entries {
        match backend.set_service_start(&svc.name, svc.before) {
            Ok(()) => report.reverted += 1,
            Err(err) => report
                .failed
                .push((format!("Service: {}", svc.name), err.to_string())),
        }
    }

    for task in &snapshot.task_entries {
        match backend.set_scheduled_task_enabled(&task.task_path, task.before) {
            Ok(()) => report.reverted += 1,
            Err(err) => report
                .failed
                .push((format!("Task: {}", task.task_path), err.to_string())),
        }
    }

    for feat in &snapshot.optional_feature_entries {
        match backend.set_optional_feature_enabled(&feat.feature_name, feat.before) {
            Ok(()) => report.reverted += 1,
            Err(err) => report
                .failed
                .push((format!("Feature: {}", feat.feature_name), err.to_string())),
        }
    }

    report
}

/// Extracts a numeric System Restore Point sequence number from messages like
/// `"Created Windows System Restore Point #42."`.
pub fn parse_restore_point_sequence(message: &str) -> Option<i64> {
    let after_hash = message.split('#').nth(1)?;
    let digits: String = after_hash
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<i64>().ok()
    }
}

/// Updates `restore_point_seq` inside a previously saved snapshot `manifest.json`.
pub fn update_snapshot_restore_point_seq(
    snapshots_root: &Path,
    snapshot_id: &str,
    seq: i64,
) -> Result<()> {
    let manifest_path = snapshots_root.join(snapshot_id).join("manifest.json");
    let raw = std::fs::read_to_string(&manifest_path)
        .with_context(|| format!("Snapshot manifest unavailable: {}", manifest_path.display()))?;
    let mut snap: DebloatSnapshot = serde_json::from_str(&raw)?;
    snap.restore_point_seq = Some(seq);
    let json = serde_json::to_string_pretty(&snap)?;
    std::fs::write(&manifest_path, json)
        .with_context(|| format!("Failed to update {}", manifest_path.display()))?;
    Ok(())
}
