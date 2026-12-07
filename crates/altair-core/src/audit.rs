use crate::error::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

/// Maximum audit log entries retained on disk to keep startup reads snappy.
pub const MAX_AUDIT_ENTRIES: usize = 2000;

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

/// Appends an entry to `path` and compacts the file when exceeding `max_entries`.
pub fn append_audit_entry(path: &Path, entry: &AuditLogEntry, max_entries: usize) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json_line = serde_json::to_string(entry)
        .map_err(|e| crate::error::AltairError::Config(format!("Serialize audit entry: {e}")))?;

    {
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(file, "{json_line}")?;
    }

    if max_entries > 0
        && let Ok(raw) = fs::read_to_string(path)
    {
        let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
        if lines.len() > max_entries + 200 {
            let start = lines.len() - max_entries;
            let compacted = format!("{}\n", lines[start..].join("\n"));
            let tmp = path.with_extension("jsonl.tmp");
            fs::write(&tmp, compacted)?;
            fs::rename(&tmp, path)?;
        }
    }
    Ok(())
}

/// Clears all entries from the persistent audit log file.
pub fn clear_audit_log(path: &Path) -> Result<()> {
    if path.exists() {
        fs::write(path, "")?;
    }
    Ok(())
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
