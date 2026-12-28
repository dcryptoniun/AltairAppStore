//! Persistent local JSON cleanup receipts (`data_dir/cleaner_receipts/`).

use altair_core::{AppPaths, CleanerReceipt, atomic_replace_file, format_bytes};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const MAX_CLEANER_RECEIPTS: usize = 50;

static RECEIPT_SEQ: AtomicU64 = AtomicU64::new(1);

/// Generates a collision-free local cleaner receipt ID (`<prefix>-<millis>-<seq>`).
pub fn next_cleaner_receipt_id(prefix: &str) -> String {
    let seq = RECEIPT_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{}-{seq}", chrono::Utc::now().timestamp_millis())
}

pub fn cleaner_receipts_dir(paths: &AppPaths) -> PathBuf {
    paths.data_dir.join("cleaner_receipts")
}

/// Saves `receipt` atomically and prunes older receipts beyond [`MAX_CLEANER_RECEIPTS`].
pub fn save_cleaner_receipt(dir: &Path, receipt: &CleanerReceipt) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)
        .with_context(|| format!("Failed to create cleaner receipts dir {}", dir.display()))?;
    let safe_id: String = receipt
        .id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let file_name = format!(
        "{}-{safe_id}.json",
        receipt.timestamp.format("%Y%m%dT%H%M%SZ")
    );
    let target = dir.join(file_name);
    let tmp = dir.join(format!(".tmp-{safe_id}.json"));
    let json = serde_json::to_vec_pretty(receipt).context("Failed to serialize cleaner receipt")?;
    std::fs::write(&tmp, &json)
        .with_context(|| format!("Failed to write temp receipt {}", tmp.display()))?;
    if let Err(err) = atomic_replace_file(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err).context("Failed to finalize cleaner receipt");
    }
    prune_old_receipts(dir, MAX_CLEANER_RECEIPTS);
    Ok(target)
}

/// Loads all saved receipts ordered newest-first.
pub fn load_cleaner_receipts(dir: &Path) -> Vec<CleanerReceipt> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut receipts = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with(".tmp-"))
        {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&p)
            && let Ok(r) = serde_json::from_str::<CleanerReceipt>(&raw)
        {
            receipts.push(r);
        }
    }
    receipts.sort_by_key(|a| std::cmp::Reverse(a.timestamp));
    receipts
}

/// Deletes all saved local cleaner receipts.
pub fn clear_cleaner_receipts(dir: &Path) -> Result<()> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("json") {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(())
}

/// Formats a compact human-readable text summary of a receipt (for export/copying).
pub fn format_receipt_summary(r: &CleanerReceipt) -> String {
    let mut out = format!(
        "Altair Cleaner Receipt ({})\nReclaimed: {} | Deleted items: {} ({} files) | Skipped locked: {} | Skipped recent (<{}h): {} | Failed: {} | Elevated: {}\n",
        r.timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
        format_bytes(r.reclaimed_bytes),
        r.deleted_items,
        r.deleted_files,
        r.skipped_locked,
        r.age_filter_hours,
        r.skipped_recent,
        r.failed_count,
        if r.used_elevation { "yes" } else { "no" },
    );
    for e in &r.entries {
        out.push_str(&format!(
            "  - [{}] {} — {} ({} files, {} locked)\n",
            e.status,
            e.label,
            format_bytes(e.reclaimed_bytes),
            e.deleted_files,
            e.skipped_locked,
        ));
    }
    for err in &r.errors {
        out.push_str(&format!("  ! {err}\n"));
    }
    out
}

fn prune_old_receipts(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .filter(|p| {
            !p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(".tmp-"))
        })
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort();
    let remove_count = files.len() - keep;
    for old in files.into_iter().take(remove_count) {
        let _ = std::fs::remove_file(old);
    }
}
