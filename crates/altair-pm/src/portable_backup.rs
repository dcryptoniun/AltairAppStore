use altair_core::{AltairSettings, PortableUpdateBackupMode};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Schema version for `altair-backup-manifest.json`.
pub const BACKUP_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Filename written into every pre-update portable backup snapshot directory.
pub const BACKUP_MANIFEST_FILENAME: &str = "altair-backup-manifest.json";

/// Centralized safety limits for portable pre-update backups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupPolicy {
    pub max_files: usize,
    pub max_bytes: u64,
    pub max_dirs: usize,
    pub retention_keep: usize,
}

impl Default for BackupPolicy {
    fn default() -> Self {
        Self {
            max_files: 10_000,
            max_bytes: 500 * 1024 * 1024, // 500 MiB
            max_dirs: 4_000,
            retention_keep: 5,
        }
    }
}

impl BackupPolicy {
    pub fn with_retention(retention_keep: usize) -> Self {
        Self {
            retention_keep: retention_keep.clamp(1, 30),
            ..Self::default()
        }
    }
}

/// Versioned manifest written into every backup snapshot folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupManifest {
    pub schema_version: u32,
    pub app_folder: String,
    #[serde(default)]
    pub app_version: Option<String>,
    pub source_path: String,
    pub created_at_utc: String,
    pub mode: PortableUpdateBackupMode,
    pub complete: bool,
    pub truncated: bool,
    pub files_copied: usize,
    pub directories_visited: usize,
    pub bytes_copied: u64,
    pub skipped_files: usize,
    #[serde(default)]
    pub limit_hit: Option<String>,
    #[serde(default)]
    pub preserve_patterns: Vec<String>,
    /// Safe normalized forward-slash relative file paths contained inside this snapshot.
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// Structured completeness outcome returned by every portable backup operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupReport {
    pub backup_path: PathBuf,
    pub manifest_path: PathBuf,
    pub complete: bool,
    pub truncated: bool,
    pub files_copied: usize,
    pub directories_visited: usize,
    pub bytes_copied: u64,
    pub skipped_files: usize,
    pub limit_hit: Option<String>,
    pub warnings: Vec<String>,
}

impl BackupReport {
    /// Human-readable one-line status suitable for queue logs & diagnostics.
    pub fn status_summary(&self, mode: PortableUpdateBackupMode) -> String {
        let mb = self.bytes_copied as f64 / (1024.0 * 1024.0);
        if self.complete && !self.truncated {
            format!(
                "Created COMPLETE pre-update backup ({}, {} file(s), {mb:.2} MB) → {}",
                mode.display_label(),
                self.files_copied,
                self.backup_path.display()
            )
        } else {
            let reason = self
                .limit_hit
                .as_deref()
                .unwrap_or("one or more files could not be copied");
            format!(
                "Created PARTIAL/INCOMPLETE pre-update backup ({}, {} file(s), {mb:.2} MB, {} skipped; reason: {reason}) → {}",
                mode.display_label(),
                self.files_copied,
                self.skipped_files,
                self.backup_path.display()
            )
        }
    }
}

/// Outcome returned when restoring a validated backup snapshot directory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub files_restored: usize,
    pub bytes_restored: u64,
    pub warnings: Vec<String>,
}

/// Validates a relative path from a backup manifest (rejects absolute paths, drive prefixes,
/// backslashes with traversal, `..` components, empty segments, and control characters).
pub fn validate_manifest_relative_path(raw: &str) -> Result<PathBuf> {
    if raw.trim().is_empty() || raw.chars().any(char::is_control) {
        anyhow::bail!("Backup manifest contains an empty or control-character path.");
    }
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') || normalized.starts_with("//") {
        anyhow::bail!("Backup manifest contains an absolute path: {raw}");
    }
    // Reject Windows drive prefix like "C:foo" or "C:/foo".
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        anyhow::bail!("Backup manifest contains a drive-qualified path: {raw}");
    }
    let mut out = PathBuf::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            anyhow::bail!("Backup manifest contains path traversal ('..'): {raw}");
        }
        out.push(seg);
    }
    if out.as_os_str().is_empty() {
        anyhow::bail!("Backup manifest relative path resolved empty: {raw}");
    }
    Ok(out)
}

/// Reads and strictly validates `altair-backup-manifest.json` from a backup folder.
pub fn load_and_validate_backup_manifest(backup_dir: &Path) -> Result<BackupManifest> {
    let manifest_path = backup_dir.join(BACKUP_MANIFEST_FILENAME);
    if !manifest_path.is_file() {
        anyhow::bail!(
            "Backup manifest missing at {} (cannot verify completeness safely).",
            manifest_path.display()
        );
    }
    if is_symlink_or_reparse(backup_dir) || is_symlink_or_reparse(&manifest_path) {
        anyhow::bail!("Refusing to read backup manifest through a symlink or reparse point.");
    }
    let meta = fs::symlink_metadata(&manifest_path)?;
    if meta.len() > 16 * 1024 * 1024 {
        anyhow::bail!("Backup manifest exceeds 16 MB safety limit.");
    }
    let raw = fs::read_to_string(&manifest_path)
        .with_context(|| format!("Failed to read {}", manifest_path.display()))?;
    let manifest: BackupManifest = serde_json::from_str(&raw)
        .with_context(|| format!("Malformed backup manifest at {}", manifest_path.display()))?;
    if manifest.schema_version != BACKUP_MANIFEST_SCHEMA_VERSION {
        anyhow::bail!(
            "Unsupported backup manifest schema version {} (expected {}).",
            manifest.schema_version,
            BACKUP_MANIFEST_SCHEMA_VERSION
        );
    }
    for rel in &manifest.files {
        validate_manifest_relative_path(rel)?;
    }
    Ok(manifest)
}

/// Creates a timestamped backup snapshot with explicit completeness reporting and a versioned manifest.
/// Returns `Ok(None)` when backup mode is `Off`, `install_dir` is missing, or zero files matched.
pub fn backup_portable_dir_with_report(
    install_dir: &Path,
    backup_root: &Path,
    app_folder: &str,
    app_version: Option<&str>,
    mode: PortableUpdateBackupMode,
    data_patterns: &[String],
    policy: BackupPolicy,
) -> Result<Option<BackupReport>> {
    if mode == PortableUpdateBackupMode::Off || !install_dir.is_dir() {
        return Ok(None);
    }
    if is_symlink_or_reparse(install_dir) {
        anyhow::bail!("Refusing to back up symlink or reparse-point install directory.");
    }
    let canon_install_dir = fs::canonicalize(install_dir)
        .with_context(|| format!("Failed to resolve {}", install_dir.display()))?;

    let safe_app = crate::github::sanitize_portable_folder_name(app_folder);
    let app_backup_parent = backup_root.join("portable-pre-update").join(safe_app);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut dest_root = app_backup_parent.join(format!("backup-{stamp}"));
    let mut suffix = 1u32;
    while dest_root.exists() && suffix <= 99 {
        dest_root = app_backup_parent.join(format!("backup-{stamp}-{suffix}"));
        suffix += 1;
    }

    let mut copied_files = 0usize;
    let mut copied_bytes = 0u64;
    let mut scanned_dirs = 0usize;
    let mut skipped_files = 0usize;
    let mut created_dest = false;
    let mut truncated = false;
    let mut limit_hit: Option<String> = None;
    let mut warnings: Vec<String> = Vec::new();
    let mut manifest_files: Vec<String> = Vec::new();
    let mut stack = vec![install_dir.to_path_buf()];

    while let Some(cur) = stack.pop() {
        if scanned_dirs >= policy.max_dirs {
            truncated = true;
            if limit_hit.is_none() {
                limit_hit = Some(format!("directory limit ({})", policy.max_dirs));
            }
            warnings.push(format!(
                "Stopped traversing after reaching directory limit ({}).",
                policy.max_dirs
            ));
            break;
        }
        scanned_dirs += 1;
        let entries = match fs::read_dir(&cur) {
            Ok(e) => e,
            Err(err) => {
                skipped_files += 1;
                warnings.push(format!("Unreadable directory {}: {err}", cur.display()));
                continue;
            }
        };
        for entry_res in entries {
            let entry = match entry_res {
                Ok(e) => e,
                Err(err) => {
                    skipped_files += 1;
                    warnings.push(format!("Directory read error in {}: {err}", cur.display()));
                    continue;
                }
            };
            if copied_files >= policy.max_files {
                truncated = true;
                if limit_hit.is_none() {
                    limit_hit = Some(format!("file-count limit ({})", policy.max_files));
                }
                warnings.push(format!(
                    "Stopped copying after reaching file-count limit ({}).",
                    policy.max_files
                ));
                break;
            }
            let src = entry.path();
            let meta = match fs::symlink_metadata(&src) {
                Ok(m) => m,
                Err(err) => {
                    // File disappeared or permission denied mid-scan.
                    skipped_files += 1;
                    warnings.push(format!("Skipped {}: {err}", src.display()));
                    continue;
                }
            };
            if meta.file_type().is_symlink() || is_reparse_metadata(&meta) {
                skipped_files += 1;
                warnings.push(format!("Skipped symlink/reparse point: {}", src.display()));
                continue;
            }
            if meta.is_dir() {
                stack.push(src);
                continue;
            }
            let Ok(rel) = src.strip_prefix(install_dir) else {
                skipped_files += 1;
                continue;
            };
            let include = match mode {
                PortableUpdateBackupMode::Off => false,
                PortableUpdateBackupMode::FullSnapshot => true,
                PortableUpdateBackupMode::DataOnly => {
                    crate::drive_scanner::match_data_preserve_pattern(rel, data_patterns)
                }
            };
            if !include {
                continue;
            }
            let canon_ok = fs::canonicalize(&src)
                .ok()
                .is_some_and(|c| c.starts_with(&canon_install_dir));
            if !canon_ok {
                skipped_files += 1;
                warnings.push(format!(
                    "Skipped file escaping install root: {}",
                    src.display()
                ));
                continue;
            }
            let size = meta.len();
            if copied_bytes.saturating_add(size) > policy.max_bytes {
                truncated = true;
                if limit_hit.is_none() {
                    limit_hit = Some(format!("byte limit ({} bytes)", policy.max_bytes));
                }
                warnings.push(format!(
                    "Skipped {} because total backup would exceed byte limit ({} bytes).",
                    rel.display(),
                    policy.max_bytes
                ));
                continue;
            }
            let rel_norm = rel.to_string_lossy().replace('\\', "/");
            if let Err(err) = validate_manifest_relative_path(&rel_norm) {
                skipped_files += 1;
                warnings.push(format!("Skipped unsafe relative path {rel_norm}: {err}"));
                continue;
            }
            let dst = dest_root.join(rel);
            if let Some(parent) = dst.parent() {
                if let Err(err) = fs::create_dir_all(parent) {
                    if created_dest {
                        let _ = write_manifest(
                            &dest_root,
                            &BackupManifest {
                                schema_version: BACKUP_MANIFEST_SCHEMA_VERSION,
                                app_folder: app_folder.to_string(),
                                app_version: app_version.map(str::to_string),
                                source_path: AltairSettings::normalize_location_path(
                                    &install_dir.to_string_lossy(),
                                )
                                .unwrap_or_else(|| install_dir.to_string_lossy().into_owned()),
                                created_at_utc: chrono::Utc::now().to_rfc3339(),
                                mode,
                                complete: false,
                                truncated: true,
                                files_copied: copied_files,
                                directories_visited: scanned_dirs,
                                bytes_copied: copied_bytes,
                                skipped_files: skipped_files + 1,
                                limit_hit: Some("write error".to_string()),
                                preserve_patterns: data_patterns.to_vec(),
                                files: manifest_files,
                                warnings: {
                                    warnings.push(format!("Write error: {err}"));
                                    warnings
                                },
                            },
                        );
                    }
                    return Err(err).with_context(|| {
                        format!("Failed to create backup directory {}", parent.display())
                    });
                }
                created_dest = true;
            }
            match fs::copy(&src, &dst) {
                Ok(_) => {
                    copied_files += 1;
                    copied_bytes = copied_bytes.saturating_add(size);
                    manifest_files.push(rel_norm);
                }
                Err(err) => {
                    // Distinguish transient per-file permission/not-found errors from fatal disk errors.
                    let kind = err.kind();
                    if matches!(
                        kind,
                        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound
                    ) {
                        skipped_files += 1;
                        warnings.push(format!("Could not copy {}: {err}", src.display()));
                        continue;
                    }
                    warnings.push(format!("Fatal copy error for {}: {err}", src.display()));
                    if created_dest {
                        let _ = write_manifest(
                            &dest_root,
                            &BackupManifest {
                                schema_version: BACKUP_MANIFEST_SCHEMA_VERSION,
                                app_folder: app_folder.to_string(),
                                app_version: app_version.map(str::to_string),
                                source_path: AltairSettings::normalize_location_path(
                                    &install_dir.to_string_lossy(),
                                )
                                .unwrap_or_else(|| install_dir.to_string_lossy().into_owned()),
                                created_at_utc: chrono::Utc::now().to_rfc3339(),
                                mode,
                                complete: false,
                                truncated: true,
                                files_copied: copied_files,
                                directories_visited: scanned_dirs,
                                bytes_copied: copied_bytes,
                                skipped_files: skipped_files + 1,
                                limit_hit: Some(format!("write error: {kind:?}")),
                                preserve_patterns: data_patterns.to_vec(),
                                files: manifest_files,
                                warnings,
                            },
                        );
                    }
                    return Err(err).with_context(|| {
                        format!("Failed to back up {} before update", src.display())
                    });
                }
            }
        }
        if truncated
            && limit_hit
                .as_deref()
                .is_some_and(|l| l.starts_with("file-count"))
        {
            break;
        }
    }

    if copied_files == 0 && !truncated && warnings.is_empty() {
        if created_dest {
            let _ = fs::remove_dir_all(&dest_root);
        }
        return Ok(None);
    }

    fs::create_dir_all(&dest_root)?;
    let complete = !truncated && skipped_files == 0;
    let source_path = AltairSettings::normalize_location_path(&install_dir.to_string_lossy())
        .unwrap_or_else(|| install_dir.to_string_lossy().into_owned());
    let manifest = BackupManifest {
        schema_version: BACKUP_MANIFEST_SCHEMA_VERSION,
        app_folder: app_folder.to_string(),
        app_version: app_version.map(str::to_string),
        source_path,
        created_at_utc: chrono::Utc::now().to_rfc3339(),
        mode,
        complete,
        truncated,
        files_copied: copied_files,
        directories_visited: scanned_dirs,
        bytes_copied: copied_bytes,
        skipped_files,
        limit_hit: limit_hit.clone(),
        preserve_patterns: data_patterns.to_vec(),
        files: manifest_files,
        warnings: warnings.clone(),
    };
    let manifest_path = write_manifest(&dest_root, &manifest)?;

    // Prune older snapshots only when the new backup completed cleanly so a partial backup
    // never evicts the last known-good complete snapshot!
    if complete {
        let keep = policy.retention_keep.clamp(1, 30);
        if let Ok(entries) = fs::read_dir(&app_backup_parent) {
            let mut snaps: Vec<(String, PathBuf)> = entries
                .flatten()
                .filter_map(|e| {
                    let p = e.path();
                    if p.is_dir() {
                        let name = e.file_name().to_string_lossy().into_owned();
                        name.starts_with("backup-").then_some((name, p))
                    } else {
                        None
                    }
                })
                .collect();
            snaps.sort_by(|a, b| b.0.cmp(&a.0));
            for (_, old_dir) in snaps.into_iter().skip(keep) {
                let _ = fs::remove_dir_all(old_dir);
            }
        }
    }

    Ok(Some(BackupReport {
        backup_path: dest_root,
        manifest_path,
        complete,
        truncated,
        files_copied: copied_files,
        directories_visited: scanned_dirs,
        bytes_copied: copied_bytes,
        skipped_files,
        limit_hit,
        warnings,
    }))
}

/// Restores a validated backup snapshot directory strictly inside `dest_dir`.
/// Rejects missing/malformed/unsupported manifests, symlinks, reparse points, and traversal paths.
pub fn restore_portable_backup_dir(backup_dir: &Path, dest_dir: &Path) -> Result<RestoreReport> {
    let manifest = load_and_validate_backup_manifest(backup_dir)?;
    if is_symlink_or_reparse(dest_dir) {
        anyhow::bail!("Refusing to restore into a symlink or reparse-point directory.");
    }
    fs::create_dir_all(dest_dir)?;
    let canon_backup = fs::canonicalize(backup_dir)?;
    let canon_dest = fs::canonicalize(dest_dir)?;

    let mut report = RestoreReport::default();
    for rel_str in &manifest.files {
        let rel = validate_manifest_relative_path(rel_str)?;
        let src = canon_backup.join(&rel);
        if !src.is_file() || is_symlink_or_reparse(&src) {
            report.warnings.push(format!(
                "Missing or unsafe source file in backup: {rel_str}"
            ));
            continue;
        }
        let canon_src = fs::canonicalize(&src)?;
        if !canon_src.starts_with(&canon_backup) {
            anyhow::bail!("Backup file escaped snapshot root: {rel_str}");
        }
        let dst = canon_dest.join(&rel);
        if let Some(parent) = dst.parent() {
            // Walk ancestors from canon_dest to ensure no pre-existing symlink/reparse escape.
            if let Ok(rel_parent) = parent.strip_prefix(&canon_dest) {
                let mut cur = canon_dest.clone();
                for comp in rel_parent.components() {
                    cur.push(comp);
                    if cur.exists() && is_symlink_or_reparse(&cur) {
                        anyhow::bail!(
                            "Refusing to restore through symlink/reparse ancestor: {}",
                            cur.display()
                        );
                    }
                }
            }
            fs::create_dir_all(parent)?;
        }
        if dst.exists() && is_symlink_or_reparse(&dst) {
            anyhow::bail!("Refusing to overwrite symlink/reparse target: {rel_str}");
        }
        let copied =
            fs::copy(&canon_src, &dst).with_context(|| format!("Failed to restore {rel_str}"))?;
        report.files_restored += 1;
        report.bytes_restored = report.bytes_restored.saturating_add(copied);
    }
    Ok(report)
}

fn write_manifest(dest_root: &Path, manifest: &BackupManifest) -> Result<PathBuf> {
    let manifest_path = dest_root.join(BACKUP_MANIFEST_FILENAME);
    let tmp_path = dest_root.join(format!("{BACKUP_MANIFEST_FILENAME}.tmp"));
    let json = serde_json::to_string_pretty(manifest)?;
    fs::write(&tmp_path, json.as_bytes())
        .with_context(|| format!("Failed to write {}", tmp_path.display()))?;
    if let Err(err) = altair_core::atomic_replace_file(&tmp_path, &manifest_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("Failed to replace {}", manifest_path.display()));
    }
    Ok(manifest_path)
}

fn is_symlink_or_reparse(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    meta.file_type().is_symlink() || is_reparse_metadata(&meta)
}

#[cfg(windows)]
fn is_reparse_metadata(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

#[cfg(not(windows))]
fn is_reparse_metadata(_meta: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "altair_bkp_{tag}_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn backup_enforces_file_byte_and_dir_limits_and_marks_partial() {
        let root = temp_root("limits");
        let app_dir = root.join("app");
        let bkp_root = root.join("backups");
        fs::create_dir_all(app_dir.join("data")).unwrap();
        fs::create_dir_all(app_dir.join("profiles")).unwrap();
        fs::write(app_dir.join("data").join("a.json"), vec![b'x'; 200]).unwrap();
        fs::write(app_dir.join("data").join("b.json"), vec![b'y'; 200]).unwrap();
        fs::write(app_dir.join("profiles").join("c.ini"), vec![b'z'; 200]).unwrap();

        // 1. File-count limit
        let r_files = backup_portable_dir_with_report(
            &app_dir,
            &bkp_root,
            "myapp",
            Some("1.0.0"),
            PortableUpdateBackupMode::FullSnapshot,
            &[],
            BackupPolicy {
                max_files: 1,
                max_bytes: 1024 * 1024,
                max_dirs: 100,
                retention_keep: 2,
            },
        )
        .unwrap()
        .unwrap();
        assert!(!r_files.complete);
        assert!(r_files.truncated);
        assert_eq!(r_files.files_copied, 1);
        assert!(r_files.limit_hit.as_deref().unwrap().contains("file-count"));
        let manifest = load_and_validate_backup_manifest(&r_files.backup_path).unwrap();
        assert!(!manifest.complete && manifest.truncated);

        // 2. Byte limit
        let r_bytes = backup_portable_dir_with_report(
            &app_dir,
            &bkp_root,
            "myapp",
            Some("1.0.0"),
            PortableUpdateBackupMode::FullSnapshot,
            &[],
            BackupPolicy {
                max_files: 100,
                max_bytes: 250,
                max_dirs: 100,
                retention_keep: 2,
            },
        )
        .unwrap()
        .unwrap();
        assert!(!r_bytes.complete);
        assert!(r_bytes.truncated);
        assert!(r_bytes.limit_hit.as_deref().unwrap().contains("byte"));

        // 3. Directory limit
        let r_dirs = backup_portable_dir_with_report(
            &app_dir,
            &bkp_root,
            "myapp",
            Some("1.0.0"),
            PortableUpdateBackupMode::FullSnapshot,
            &[],
            BackupPolicy {
                max_files: 100,
                max_bytes: 1024 * 1024,
                max_dirs: 1,
                retention_keep: 2,
            },
        )
        .unwrap()
        .unwrap();
        assert!(!r_dirs.complete);
        assert!(r_dirs.truncated);
        assert!(r_dirs.limit_hit.as_deref().unwrap().contains("directory"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn backup_empty_folder_returns_none_and_restore_validates_manifest_and_traversal() {
        let root = temp_root("restore");
        let empty = root.join("empty");
        let bkp_root = root.join("backups");
        fs::create_dir_all(&empty).unwrap();
        assert!(
            backup_portable_dir_with_report(
                &empty,
                &bkp_root,
                "empty",
                None,
                PortableUpdateBackupMode::FullSnapshot,
                &[],
                BackupPolicy::default(),
            )
            .unwrap()
            .is_none()
        );

        // Complete backup & restore round-trip
        let app_dir = root.join("app");
        fs::create_dir_all(app_dir.join("data")).unwrap();
        fs::write(app_dir.join("data").join("prefs.json"), "{\"ok\":true}").unwrap();
        let rep = backup_portable_dir_with_report(
            &app_dir,
            &bkp_root,
            "app",
            Some("2.1.0"),
            PortableUpdateBackupMode::DataOnly,
            &altair_core::default_portable_preserve_patterns(),
            BackupPolicy::default(),
        )
        .unwrap()
        .unwrap();
        assert!(rep.complete && !rep.truncated);
        let dest = root.join("restored");
        let res = restore_portable_backup_dir(&rep.backup_path, &dest).unwrap();
        assert_eq!(res.files_restored, 1);
        assert_eq!(
            fs::read_to_string(dest.join("data").join("prefs.json")).unwrap(),
            "{\"ok\":true}"
        );

        // Unsupported manifest version fails closed
        let bad_ver = root.join("bad_ver");
        fs::create_dir_all(&bad_ver).unwrap();
        fs::write(
            bad_ver.join(BACKUP_MANIFEST_FILENAME),
            r#"{"schema_version":99,"app_folder":"a","source_path":"C:\\a","created_at_utc":"2026-01-01T00:00:00Z","mode":"data-only","complete":true,"truncated":false,"files_copied":0,"directories_visited":1,"bytes_copied":0,"skipped_files":0}"#,
        )
        .unwrap();
        assert!(load_and_validate_backup_manifest(&bad_ver).is_err());

        // Traversal path inside manifest fails closed
        assert!(validate_manifest_relative_path("../escape.txt").is_err());
        assert!(validate_manifest_relative_path("data/../../escape.txt").is_err());
        assert!(validate_manifest_relative_path("C:\\Windows\\system32").is_err());
        assert!(validate_manifest_relative_path("/etc/passwd").is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
