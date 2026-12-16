use crate::error::Result;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

/// Maximum audit log entries retained on disk to keep startup reads snappy.
pub const MAX_AUDIT_ENTRIES: usize = 2000;

/// Replaces `dest` with `tmp` safely on Windows (including when `dest` already exists).
/// Both files should live in the same directory/volume, and `tmp` must already be flushed.
pub fn atomic_replace_file(tmp: &Path, dest: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;

        const MOVEFILE_REPLACE_EXISTING: u32 = 0x0000_0001;
        const MOVEFILE_WRITE_THROUGH: u32 = 0x0000_0008;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileExW(
                lp_existing_file_name: *const u16,
                lp_new_file_name: *const u16,
                dw_flags: u32,
            ) -> i32;
        }

        let src_w: Vec<u16> = tmp
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let dst_w: Vec<u16> = dest
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // SAFETY: `src_w` and `dst_w` are NUL-terminated UTF-16 buffers valid for the call duration.
        let ok = unsafe {
            MoveFileExW(
                src_w.as_ptr(),
                dst_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        Err(std::io::Error::last_os_error().into())
    }
    #[cfg(not(windows))]
    {
        fs::rename(tmp, dest)?;
        Ok(())
    }
}

fn write_and_replace_audit_entries(path: &Path, oldest_first: &[&str]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("jsonl.tmp");
    let content = if oldest_first.is_empty() {
        String::new()
    } else {
        format!("{}\n", oldest_first.join("\n"))
    };
    {
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
    }
    if let Err(err) = atomic_replace_file(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

/// Functional area of a persistent Altair audit event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuditCategory {
    Packages,
    Settings,
    Errors,
    System,
}

impl AuditCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Packages => "Packages",
            Self::Settings => "Settings",
            Self::Errors => "Errors",
            Self::System => "System",
        }
    }
}

/// Severity level of an audit event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuditLevel {
    Info,
    Success,
    Warning,
    Error,
}

impl AuditLevel {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Success => "Success",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }
}

/// Single persistent audit event stored in `<data_dir>/logs/audit.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: u64,
    pub timestamp: DateTime<Utc>,
    pub category: AuditCategory,
    pub level: AuditLevel,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub details: String,
}

/// Loads persisted audit log entries (newest first) from `path`.
pub fn load_audit_entries(path: &Path) -> Vec<AuditLogEntry> {
    let Ok(file) = fs::File::open(path) else {
        return Vec::new();
    };
    let reader = BufReader::new(file);
    let mut entries = Vec::new();
    for line in reader.lines().map_while(|r| r.ok()) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(entry) = serde_json::from_str::<AuditLogEntry>(trimmed) {
            entries.push(entry);
        }
    }
    entries.reverse();
    if entries.len() > MAX_AUDIT_ENTRIES {
        entries.truncate(MAX_AUDIT_ENTRIES);
    }
    entries
}

/// Appends an entry to `path` and compacts the file atomically when exceeding `max_entries`.
pub fn append_audit_entry(path: &Path, entry: &AuditLogEntry, max_entries: usize) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json_line = serde_json::to_string(entry)
        .map_err(|e| crate::error::AltairError::Config(format!("Serialize audit entry: {e}")))?;

    {
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(file, "{json_line}")?;
        file.flush()?;
    }

    // Approximate threshold before scanning the full log file on disk (~240 bytes avg per JSON line).
    let threshold = max_entries.saturating_add(200);
    let min_bytes_trigger = (threshold as u64).saturating_mul(64);
    let file_len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if max_entries > 0 && file_len >= min_bytes_trigger {
        compact_audit_log_if_needed(path, max_entries, 200)?;
    }
    Ok(())
}

/// Compacts `path` down to the newest `max_entries` valid lines when total non-empty lines exceed
/// `max_entries + hysteresis`.
pub fn compact_audit_log_if_needed(
    path: &Path,
    max_entries: usize,
    hysteresis: usize,
) -> Result<bool> {
    if max_entries == 0 || !path.exists() {
        return Ok(false);
    }
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let lines: Vec<String> = reader
        .lines()
        .map_while(|r| r.ok())
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() <= max_entries.saturating_add(hysteresis) {
        return Ok(false);
    }
    let start = lines.len().saturating_sub(max_entries);
    let keep: Vec<&str> = lines[start..].iter().map(String::as_str).collect();
    write_and_replace_audit_entries(path, &keep)?;
    Ok(true)
}

/// Removes persisted entries older than `retention_days` (0 = manual/keep forever) and returns the
/// retained entries in newest-first order. Rewrites the log file atomically only if entries were pruned.
pub fn prune_audit_log_by_age(path: &Path, retention_days: u16) -> Result<Vec<AuditLogEntry>> {
    prune_audit_log_by_age_at(path, retention_days, Utc::now())
}

fn prune_audit_log_by_age_at(
    path: &Path,
    retention_days: u16,
    now: DateTime<Utc>,
) -> Result<Vec<AuditLogEntry>> {
    let entries_newest_first = load_audit_entries(path);
    if retention_days == 0 || entries_newest_first.is_empty() {
        return Ok(entries_newest_first);
    }
    let cutoff = now - Duration::days(i64::from(retention_days));
    let before_len = entries_newest_first.len();
    let kept: Vec<AuditLogEntry> = entries_newest_first
        .into_iter()
        .filter(|e| e.timestamp >= cutoff)
        .collect();
    if kept.len() < before_len && path.exists() {
        let mut oldest_first: Vec<String> = Vec::with_capacity(kept.len());
        for entry in kept.iter().rev() {
            if let Ok(line) = serde_json::to_string(entry) {
                oldest_first.push(line);
            }
        }
        let refs: Vec<&str> = oldest_first.iter().map(String::as_str).collect();
        write_and_replace_audit_entries(path, &refs)?;
    }
    Ok(kept)
}

/// Clears all entries from the persistent audit log file.
pub fn clear_audit_log(path: &Path) -> Result<()> {
    if path.exists() {
        write_and_replace_audit_entries(path, &[])?;
    }
    Ok(())
}

/// Removes local rolling diagnostic log files (`altair-diag-YYYY-MM-DD.log` or `.log.*`)
/// older than `retention_days` (`0` = manual/keep forever), returning how many files were pruned.
pub fn prune_diagnostic_logs_by_age(logs_dir: &Path, retention_days: u16) -> usize {
    prune_diagnostic_logs_by_age_at(logs_dir, retention_days, Utc::now().date_naive())
}

fn prune_diagnostic_logs_by_age_at(
    logs_dir: &Path,
    retention_days: u16,
    today: chrono::NaiveDate,
) -> usize {
    if retention_days == 0 || !logs_dir.is_dir() {
        return 0;
    }
    let cutoff = today - Duration::days(i64::from(retention_days));
    let Ok(read_dir) = fs::read_dir(logs_dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in read_dir.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(rest) = name.strip_prefix("altair-diag-")
            && let Some(date_part) = rest.strip_suffix(".log")
            && let Ok(file_date) = chrono::NaiveDate::parse_from_str(date_part, "%Y-%m-%d")
            && file_date < cutoff
            && fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

/// Formats audit entries as human-readable lines for clipboard/file export.
pub fn format_audit_export_text(entries: &[AuditLogEntry]) -> String {
    entries
        .iter()
        .map(|e| {
            let tgt = e
                .target
                .as_deref()
                .map(|t| format!(" [{t}]"))
                .unwrap_or_default();
            format!(
                "{} | {:<8} | {:<7} | {}{} — {}",
                e.timestamp.format("%Y-%m-%d %H:%M:%S"),
                e.category.label(),
                e.level.label(),
                e.action,
                tgt,
                e.details
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u64, ts: DateTime<Utc>) -> AuditLogEntry {
        AuditLogEntry {
            id,
            timestamp: ts,
            category: AuditCategory::Packages,
            level: AuditLevel::Info,
            action: format!("Action {id}"),
            target: Some("Demo.App".to_string()),
            details: "ok".to_string(),
        }
    }

    #[test]
    fn windows_safe_compaction_replaces_existing_file_and_keeps_newest() {
        let dir = std::env::temp_dir().join(format!(
            "altair_audit_compact_{}_{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let log_path = dir.join("audit.jsonl");
        let now = Utc::now();

        for i in 1..=205u64 {
            append_audit_entry(&log_path, &entry(i, now), 4).unwrap();
        }

        let loaded = load_audit_entries(&log_path);
        assert_eq!(loaded.len(), 4);
        assert_eq!(loaded.first().map(|e| e.id), Some(205));
        assert_eq!(loaded.last().map(|e| e.id), Some(202));
        assert!(!log_path.with_extension("jsonl.tmp").exists());

        // max_entries == 0 must not compact
        append_audit_entry(&log_path, &entry(206, now), 0).unwrap();
        assert_eq!(load_audit_entries(&log_path).len(), 5);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handles_malformed_lines_thresholds_and_age_retention() {
        let dir = std::env::temp_dir().join(format!(
            "altair_audit_age_{}_{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir_all(&dir).unwrap();
        let log_path = dir.join("audit.jsonl");
        let now = Utc::now();

        let e_old = serde_json::to_string(&entry(1, now - Duration::days(20))).unwrap();
        let e_recent = serde_json::to_string(&entry(2, now - Duration::days(5))).unwrap();
        fs::write(&log_path, format!("{e_old}\nnot-json\n\n{e_recent}\n")).unwrap();

        // Exact threshold does not compact
        assert!(!compact_audit_log_if_needed(&log_path, 2, 1).unwrap());
        // Manual (0) keeps everything valid
        assert_eq!(
            prune_audit_log_by_age_at(&log_path, 0, now).unwrap().len(),
            2
        );
        // 15-day retention removes the 20-day entry and preserves the 5-day entry
        let retained = prune_audit_log_by_age_at(&log_path, 15, now).unwrap();
        assert_eq!(retained.len(), 1);
        assert_eq!(retained[0].id, 2);
        assert_eq!(load_audit_entries(&log_path).len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn diagnostic_log_rotation_prunes_stale_daily_files_only() {
        let dir = std::env::temp_dir().join(format!(
            "altair_diag_prune_{}_{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir_all(&dir).unwrap();
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
        let stale = dir.join("altair-diag-2026-11-25.log");
        let recent = dir.join("altair-diag-2026-12-10.log");
        let today_file = dir.join("altair-diag-2026-12-16.log");
        let unrelated = dir.join("audit.jsonl");

        fs::write(&stale, "old").unwrap();
        fs::write(&recent, "recent").unwrap();
        fs::write(&today_file, "today").unwrap();
        fs::write(&unrelated, "{}").unwrap();

        assert_eq!(prune_diagnostic_logs_by_age_at(&dir, 0, today), 0);
        assert_eq!(prune_diagnostic_logs_by_age_at(&dir, 14, today), 1);
        assert!(!stale.exists());
        assert!(recent.exists());
        assert!(today_file.exists());
        assert!(unrelated.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
