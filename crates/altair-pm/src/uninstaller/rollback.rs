use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A single registry entry captured for UTF-16LE `.reg` backup export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryBackupEntry {
    pub full_key_path: String,
    pub values: Vec<(String, RegistryBackupValue)>,
}

/// Supported registry value representations for portable `.reg` backup export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegistryBackupValue {
    Sz(String),
    Dword(u32),
    Qword(u64),
    MultiSz(Vec<String>),
    Binary(Vec<u8>),
}

/// A file or folder moved into Altair's Quarantine staging directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantineItem {
    pub original_path: PathBuf,
    pub quarantined_path: PathBuf,
    pub size_bytes: u64,
    pub is_dir: bool,
}

/// Persistent manifest stored inside `%LOCALAPPDATA%\Altair\Quarantine\<session_id>\manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantineManifest {
    pub session_id: String,
    pub app_name: String,
    pub created_at: DateTime<Utc>,
    pub retention_days: u32,
    pub reg_backup_path: Option<PathBuf>,
    pub items: Vec<QuarantineItem>,
}

/// Summary of an uninstall rollback session shown in `Settings → Backup & Data`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UninstallBackupSession {
    pub session_id: String,
    pub app_name: String,
    pub created_at: DateTime<Utc>,
    pub reg_backup_path: Option<PathBuf>,
    pub quarantine_dir: PathBuf,
    pub item_count: usize,
    pub total_bytes: u64,
}

/// Formats registry entries as standard `Windows Registry Editor Version 5.00` text
/// encoded as UTF-16LE with BOM so users can double-click `.reg` files to restore outside Altair.
pub fn format_reg_export_utf16le(entries: &[RegistryBackupEntry]) -> Vec<u8> {
    let mut text = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    for entry in entries {
        let key = entry.full_key_path.trim().replace('/', "\\");
        if key.is_empty()
            || key
                .chars()
                .any(|c| matches!(c, '\r' | '\n' | '[' | ']' | '\0') || c.is_control())
        {
            continue;
        }
        let normalized_header = if let Some(rest) = key.strip_prefix("HKLM\\") {
            format!(r"HKEY_LOCAL_MACHINE\{rest}")
        } else if let Some(rest) = key.strip_prefix("HKCU\\") {
            format!(r"HKEY_CURRENT_USER\{rest}")
        } else if let Some(rest) = key.strip_prefix("HKCR\\") {
            format!(r"HKEY_CLASSES_ROOT\{rest}")
        } else {
            key
        };
        text.push('[');
        text.push_str(&normalized_header);
        text.push_str("]\r\n");
        for (name, value) in &entry.values {
            if name
                .chars()
                .any(|c| matches!(c, '\r' | '\n' | '\0') || c.is_control())
            {
                continue;
            }
            if name.is_empty() {
                text.push('@');
            } else {
                text.push('"');
                text.push_str(&escape_reg_string(name));
                text.push('"');
            }
            text.push('=');
            match value {
                RegistryBackupValue::Sz(s) => {
                    if s.chars()
                        .any(|c| matches!(c, '\r' | '\n' | '\0') || c.is_control())
                    {
                        let mut bytes = Vec::new();
                        for u in s.encode_utf16().chain(std::iter::once(0)) {
                            bytes.extend_from_slice(&u.to_le_bytes());
                        }
                        let hex_list = bytes
                            .iter()
                            .map(|b| format!("{b:02x}"))
                            .collect::<Vec<_>>()
                            .join(",");
                        text.push_str(&format!("hex(1):{hex_list}"));
                    } else {
                        text.push('"');
                        text.push_str(&escape_reg_string(s));
                        text.push('"');
                    }
                }
                RegistryBackupValue::Dword(v) => {
                    text.push_str(&format!("dword:{v:08x}"));
                }
                RegistryBackupValue::Qword(v) => {
                    let bytes = v.to_le_bytes();
                    let hex_list = bytes
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<Vec<_>>()
                        .join(",");
                    text.push_str(&format!("hex(b):{hex_list}"));
                }
                RegistryBackupValue::MultiSz(lines) => {
                    let mut utf16_bytes = Vec::new();
                    for line in lines {
                        for u in line.encode_utf16() {
                            utf16_bytes.extend_from_slice(&u.to_le_bytes());
                        }
                        utf16_bytes.extend_from_slice(&[0, 0]);
                    }
                    utf16_bytes.extend_from_slice(&[0, 0]);
                    let hex_list = utf16_bytes
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<Vec<_>>()
                        .join(",");
                    text.push_str(&format!("hex(7):{hex_list}"));
                }
                RegistryBackupValue::Binary(bytes) => {
                    let hex_list = bytes
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<Vec<_>>()
                        .join(",");
                    text.push_str(&format!("hex:{hex_list}"));
                }
            }
            text.push_str("\r\n");
        }
        text.push_str("\r\n");
    }

    let mut out = Vec::with_capacity(2 + text.len() * 2);
    out.extend_from_slice(&[0xFF, 0xFE]); // UTF-16LE BOM
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

fn escape_reg_string(s: &str) -> String {
    s.replace('\\', r"\\").replace('"', r#"\""#)
}

/// Writes a `.reg` backup file to `backup_dir/registry_backup.reg`.
pub fn write_reg_backup_file(
    backup_dir: &Path,
    entries: &[RegistryBackupEntry],
) -> Result<PathBuf> {
    std::fs::create_dir_all(backup_dir)
        .with_context(|| format!("Failed to create backup dir {}", backup_dir.display()))?;
    let path = backup_dir.join("registry_backup.reg");
    let bytes = format_reg_export_utf16le(entries);
    std::fs::write(&path, bytes).with_context(|| format!("Failed to write {}", path.display()))?;
    Ok(path)
}

/// Sanitizes a session slug for safe filesystem directory naming.
pub fn sanitize_session_slug(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = s.trim_matches('_');
    if trimmed.is_empty() {
        "app".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Moves `source` into Altair's Quarantine directory (never following symlinks/junctions)
/// and records the mapping so the user can 1-click restore later.
pub fn stage_path_to_quarantine(
    source: &Path,
    quarantine_session_dir: &Path,
    index: usize,
) -> Result<QuarantineItem> {
    let meta = std::fs::symlink_metadata(source)
        .with_context(|| format!("Source unavailable for quarantine: {}", source.display()))?;
    if meta.file_type().is_symlink() {
        return Err(anyhow!(
            "Refusing to quarantine symlink: {}",
            source.display()
        ));
    }
    std::fs::create_dir_all(quarantine_session_dir)?;
    let base_name = source
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("item");
    let dest =
        quarantine_session_dir.join(format!("{index:04}_{}", sanitize_session_slug(base_name)));
    let is_dir = meta.is_dir();
    let size_bytes = if is_dir {
        dir_size_quick(source)
    } else {
        meta.len()
    };

    if std::fs::rename(source, &dest).is_err() {
        // Cross-volume fallback: copy then remove original.
        if is_dir {
            copy_dir_recursive(source, &dest)?;
            std::fs::remove_dir_all(source)?;
        } else {
            std::fs::copy(source, &dest)?;
            std::fs::remove_file(source)?;
        }
    }

    Ok(QuarantineItem {
        original_path: source.to_path_buf(),
        quarantined_path: dest,
        size_bytes,
        is_dir,
    })
}

fn dir_size_quick(dir: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = 0usize;
    while let Some(cur) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(cur) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > 4096 {
                return total;
            }
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let src_p = entry.path();
        let meta = std::fs::symlink_metadata(&src_p)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let dst_p = dst.join(entry.file_name());
        if meta.is_dir() {
            copy_dir_recursive(&src_p, &dst_p)?;
        } else {
            std::fs::copy(&src_p, &dst_p)?;
        }
    }
    Ok(())
}

/// Saves a [`QuarantineManifest`] as `manifest.json` inside `session_dir`.
pub fn save_quarantine_manifest(
    session_dir: &Path,
    manifest: &QuarantineManifest,
) -> Result<PathBuf> {
    std::fs::create_dir_all(session_dir)?;
    let path = session_dir.join("manifest.json");
    let json = serde_json::to_string_pretty(manifest)?;
    std::fs::write(&path, json)?;
    Ok(path)
}

/// Restores all quarantined items from a session back to their original paths (only if absent).
pub fn restore_quarantine_session(manifest: &QuarantineManifest) -> Result<usize> {
    let mut restored = 0usize;
    for item in &manifest.items {
        let Ok(src_meta) = std::fs::symlink_metadata(&item.quarantined_path) else {
            continue;
        };
        if src_meta.file_type().is_symlink() {
            continue;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt as _;
            if (src_meta.file_attributes() & 0x0400) != 0 {
                continue;
            }
        }
        if crate::uninstaller::is_protected_path(&item.original_path) {
            continue;
        }
        // Use symlink_metadata so dangling symlinks at destination are NOT overwritten.
        if std::fs::symlink_metadata(&item.original_path).is_ok() {
            continue;
        }
        if let Some(parent) = item.original_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if std::fs::rename(&item.quarantined_path, &item.original_path).is_err() {
            if item.is_dir {
                copy_dir_recursive(&item.quarantined_path, &item.original_path)?;
                std::fs::remove_dir_all(&item.quarantined_path)?;
            } else {
                std::fs::copy(&item.quarantined_path, &item.original_path)?;
                std::fs::remove_file(&item.quarantined_path)?;
            }
        }
        restored += 1;
    }
    Ok(restored)
}

/// Lists all quarantine sessions currently stored under `quarantine_root`.
pub fn list_backup_sessions(quarantine_root: &Path) -> Vec<UninstallBackupSession> {
    let Ok(entries) = std::fs::read_dir(quarantine_root) else {
        return Vec::new();
    };
    let mut sessions = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        let manifest_path = dir.join("manifest.json");
        let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<QuarantineManifest>(&raw) else {
            continue;
        };
        let total_bytes = manifest.items.iter().map(|i| i.size_bytes).sum();
        sessions.push(UninstallBackupSession {
            session_id: manifest.session_id,
            app_name: manifest.app_name,
            created_at: manifest.created_at,
            reg_backup_path: manifest.reg_backup_path,
            quarantine_dir: dir,
            item_count: manifest.items.len(),
            total_bytes,
        });
    }
    sessions.sort_by_key(|a| std::cmp::Reverse(a.created_at));
    sessions
}

/// Purges quarantine sessions older than `retention_days` (default 14 days).
pub fn purge_expired_quarantine(
    quarantine_root: &Path,
    now: DateTime<Utc>,
    retention_days: u32,
) -> usize {
    let Ok(entries) = std::fs::read_dir(quarantine_root) else {
        return 0;
    };
    let mut purged = 0usize;
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&dir) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt as _;
            if (meta.file_attributes() & 0x0400) != 0 {
                continue;
            }
        }
        let manifest_path = dir.join("manifest.json");
        let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<QuarantineManifest>(&raw) else {
            continue;
        };
        let effective_days = i64::from(retention_days.max(1));
        if now.signed_duration_since(manifest.created_at) >= ChronoDuration::days(effective_days)
            && std::fs::remove_dir_all(&dir).is_ok()
        {
            purged += 1;
        }
    }
    purged
}

/// Sends `target` to the Windows Recycle Bin via `SHFileOperationW` (`FOF_ALLOWUNDO`) and falls back
/// to Altair's Quarantine folder if Recycle Bin is unavailable or disabled.
#[cfg(windows)]
pub fn send_to_recycle_bin_or_quarantine(
    target: &Path,
    quarantine_session_dir: &Path,
    index: usize,
) -> Result<Option<QuarantineItem>> {
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };
    use windows::core::PCWSTR;

    // Double null-terminated UTF-16 path required by SHFileOperationW (strip `\\?\` prefix).
    let clean_target = altair_core::strip_verbatim_prefix(target);
    let mut wide: Vec<u16> = clean_target
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .collect();
    wide.push(0);
    wide.push(0);

    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        ..Default::default()
    };

    // SAFETY: `wide` is double-NUL terminated and lives for the duration of `SHFileOperationW`.
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc == 0 && !op.fAnyOperationsAborted.as_bool() && !target.exists() {
        return Ok(None);
    }

    // Fallback to Quarantine if Recycle Bin refused or volume lacks one.
    let item = stage_path_to_quarantine(target, quarantine_session_dir, index)?;
    Ok(Some(item))
}

#[cfg(not(windows))]
pub fn send_to_recycle_bin_or_quarantine(
    target: &Path,
    quarantine_session_dir: &Path,
    index: usize,
) -> Result<Option<QuarantineItem>> {
    let item = stage_path_to_quarantine(target, quarantine_session_dir, index)?;
    Ok(Some(item))
}

/// Schedules deletion of a locked file/empty folder on next Windows reboot (`MOVEFILE_DELAY_UNTIL_REBOOT`).
#[cfg(windows)]
pub fn schedule_delete_on_reboot(path: &Path) -> Result<()> {
    use windows::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
    use windows::core::PCWSTR;

    let clean_path = altair_core::strip_verbatim_prefix(path);
    let wide: Vec<u16> = clean_path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: Valid null-terminated UTF-16 path.
    unsafe {
        MoveFileExW(
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            MOVEFILE_DELAY_UNTIL_REBOOT,
        )
        .map_err(|e| anyhow!("MoveFileExW failed for {}: {e}", path.display()))
    }
}

#[cfg(not(windows))]
pub fn schedule_delete_on_reboot(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_valid_utf16le_reg_export_with_bom() {
        let entries = vec![RegistryBackupEntry {
            full_key_path: r"HKCU\SOFTWARE\AcmeCorp\DemoApp".into(),
            values: vec![
                ("".into(), RegistryBackupValue::Sz("Demo".into())),
                (
                    "InstallDir".into(),
                    RegistryBackupValue::Sz(r#"C:\Apps\"Demo""#.into()),
                ),
                ("Flags".into(), RegistryBackupValue::Dword(0x2A)),
            ],
        }];
        let bytes = format_reg_export_utf16le(&entries);
        assert_eq!(&bytes[..2], &[0xFF, 0xFE]);
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16(&units).unwrap();
        assert!(text.starts_with("Windows Registry Editor Version 5.00\r\n"));
        assert!(text.contains(r"[HKEY_CURRENT_USER\SOFTWARE\AcmeCorp\DemoApp]"));
        assert!(text.contains(r#"@="Demo""#));
        assert!(text.contains(r#""InstallDir"="C:\\Apps\\\"Demo\"""#));
        assert!(text.contains(r#""Flags"=dword:0000002a"#));
    }

    #[test]
    fn quarantine_stage_restore_and_expiry_purge_roundtrip() {
        let base =
            std::env::temp_dir().join(format!("altair_quarantine_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let q_root = base.join("Quarantine");
        let app_dir = base.join("DemoAppData");
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(app_dir.join("prefs.json"), b"{\"ok\":true}").unwrap();

        let session_dir = q_root.join("session_1");
        let item = stage_path_to_quarantine(&app_dir, &session_dir, 0).unwrap();
        assert!(!app_dir.exists());
        assert!(item.quarantined_path.exists());
        assert_eq!(item.size_bytes, 11);

        let manifest = QuarantineManifest {
            session_id: "session_1".into(),
            app_name: "DemoApp".into(),
            created_at: Utc::now() - ChronoDuration::days(20),
            retention_days: 14,
            reg_backup_path: None,
            items: vec![item],
        };
        save_quarantine_manifest(&session_dir, &manifest).unwrap();

        let sessions = list_backup_sessions(&q_root);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].app_name, "DemoApp");

        // Restore brings original directory back intact.
        assert_eq!(restore_quarantine_session(&manifest).unwrap(), 1);
        assert!(app_dir.join("prefs.json").exists());

        // Expired session (> 14 days) is purged.
        assert_eq!(purge_expired_quarantine(&q_root, Utc::now(), 14), 1);
        assert!(list_backup_sessions(&q_root).is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }
}
