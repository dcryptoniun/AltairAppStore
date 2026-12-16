use crate::bundle::AltairBundle;
use crate::error::Result;
use crate::models::InstalledApp;
use crate::settings::{AltairSettings, BackupFormat, BackupSchedule};
use chrono::{DateTime, Utc};
use std::fs;
use std::path::{Path, PathBuf};

/// Summary returned after writing a local installed-app backup snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalBackupOutcome {
    pub written_files: Vec<PathBuf>,
    pub pruned_files: usize,
    pub total_apps: usize,
    pub total_dev_tools: usize,
}

/// Resolves the default user-friendly backup folder (`Documents\AltairBackups`), falling back
/// cleanly inside `fallback_data_dir\backups` on headless/service environments without `Documents`.
pub fn default_backup_dir(fallback_data_dir: &Path) -> PathBuf {
    if let Some(user_dirs) = directories::UserDirs::new()
        && let Some(docs) = user_dirs.document_dir()
    {
        return docs.join("AltairBackups");
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(profile)
            .join("Documents")
            .join("AltairBackups");
    }
    fallback_data_dir.join("backups")
}

/// Resolves the active local backup directory from settings or default Documents folder.
pub fn resolve_backup_dir(settings: &AltairSettings, fallback_data_dir: &Path) -> PathBuf {
    settings
        .backup_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| default_backup_dir(fallback_data_dir))
}

/// Sanitizes custom backup filename prefix, falling back to `<COMPUTERNAME>-installed-packages`.
pub fn sanitized_backup_prefix(settings: &AltairSettings) -> String {
    let raw = settings
        .backup_filename_prefix
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            let host = std::env::var("COMPUTERNAME")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "windows".to_string());
            format!("{host}-installed-packages")
        });

    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = clean.trim_matches(['.', '-', '_']);
    if trimmed.is_empty() {
        "installed-packages".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Returns `true` when scheduled backup should run now given `settings` and current UTC clock.
pub fn is_backup_due(settings: &AltairSettings, now: DateTime<Utc>, on_startup: bool) -> bool {
    if !settings.backup_enabled {
        return false;
    }
    let last_ts = settings
        .backup_last_run_utc
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    match settings.backup_schedule {
        BackupSchedule::OnStartup => {
            if !on_startup {
                return false;
            }
            match last_ts {
                None => true,
                // Avoid double-writing if Altair restarts multiple times within 15 minutes
                Some(prev) => now.signed_duration_since(prev).num_minutes() >= 15,
            }
        }
        other => {
            let Some(secs) = other.interval_secs() else {
                return false;
            };
            match last_ts {
                None => true,
                Some(prev) => now.signed_duration_since(prev).num_seconds() >= secs as i64,
            }
        }
    }
}

/// Writes installed applications snapshot in `.toml` and/or `.ubundle` format and prunes
/// older timestamped files exceeding `settings.backup_retention_count`.
pub fn execute_local_backup(
    settings: &AltairSettings,
    fallback_data_dir: &Path,
    installed: &[InstalledApp],
) -> Result<LocalBackupOutcome> {
    let dir = resolve_backup_dir(settings, fallback_data_dir);
    fs::create_dir_all(&dir)?;

    let mut bundle = AltairBundle::from_installed("Installed Packages Backup", installed);
    if settings.backup_include_preferences {
        bundle = bundle.with_preferences_snapshot(settings);
    }

    let prefix = sanitized_backup_prefix(settings);
    let stem = if settings.backup_append_timestamp {
        format!("{prefix}-{}", Utc::now().format("%Y-%m-%d-%H-%M-%S"))
    } else {
        prefix.clone()
    };

    let mut written_files = Vec::new();
    let write_toml = matches!(
        settings.backup_format,
        BackupFormat::Toml | BackupFormat::Both
    );
    let write_ubundle = matches!(
        settings.backup_format,
        BackupFormat::Ubundle | BackupFormat::Both
    );

    let mut pruned_files = 0usize;
    if settings.backup_append_timestamp && settings.backup_retention_count > 0 {
        let keep_before_write = usize::from(settings.backup_retention_count).saturating_sub(1);
        if write_toml {
            pruned_files += prune_matching_backups(&dir, &prefix, "toml", keep_before_write);
        }
        if write_ubundle {
            pruned_files += prune_matching_backups(&dir, &prefix, "ubundle", keep_before_write);
        }
    }

    if write_toml {
        let p = dir.join(format!("{stem}.toml"));
        bundle.save_to_file(&p)?;
        written_files.push(p);
    }
    if write_ubundle {
        let p = dir.join(format!("{stem}.ubundle"));
        let json = bundle.to_unigetui_ubundle_json()?;
        fs::write(&p, json)?;
        written_files.push(p);
    }

    Ok(LocalBackupOutcome {
        written_files,
        pruned_files,
        total_apps: bundle.apps.len(),
        total_dev_tools: bundle.dev_tools.len(),
    })
}

fn prune_matching_backups(dir: &Path, prefix: &str, ext: &str, keep: usize) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let expected_prefix = format!("{prefix}-");
    let expected_suffix = format!(".{ext}");
    let mut matched: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name().and_then(|n| n.to_str()).is_some_and(|name| {
                    name.starts_with(&expected_prefix) && name.ends_with(&expected_suffix)
                })
        })
        .collect();

    if matched.len() <= keep {
        return 0;
    }

    // Filenames contain `YYYY-MM-DD-HH-MM-SS`, so descending lexicographical order keeps newest.
    matched.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    let mut removed = 0usize;
    for old_path in matched.into_iter().skip(keep) {
        if fs::remove_file(old_path).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InstallScope;
    use crate::models::PackageSourceKind;
    use chrono::Duration;

    fn sample_apps() -> Vec<InstalledApp> {
        vec![
            InstalledApp {
                id: "Git.Git".to_string(),
                name: "Git".to_string(),
                publisher: "The Git Development Community".to_string(),
                installed_version: "2.47.1".to_string(),
                available_version: None,
                source: PackageSourceKind::Winget,
                update_source: None,
                winget_id: Some("Git.Git".to_string()),
                catalog_slug: Some("git".to_string()),
                install_location: None,
                uninstall_command: None,
                install_scope: Some(InstallScope::Machine),
                is_pinned: true,
                is_ignored: false,
                is_self_updating: false,
                estimated_size_kb: None,
                install_date: None,
            },
            InstalledApp {
                id: "ripgrep".to_string(),
                name: "ripgrep".to_string(),
                publisher: "BurntSushi".to_string(),
                installed_version: "14.1.1".to_string(),
                available_version: None,
                source: PackageSourceKind::Cargo,
                update_source: None,
                winget_id: None,
                catalog_slug: None,
                install_location: None,
                uninstall_command: None,
                install_scope: Some(InstallScope::User),
                is_pinned: false,
                is_ignored: false,
                is_self_updating: false,
                estimated_size_kb: None,
                install_date: None,
            },
        ]
    }

    #[test]
    fn backup_writes_both_formats_with_preferences_and_prunes_retention() {
        let dir = std::env::temp_dir().join(format!(
            "altair_backup_test_{}_{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir_all(&dir).unwrap();

        let settings = AltairSettings {
            backup_dir: Some(dir.to_string_lossy().into_owned()),
            backup_format: BackupFormat::Both,
            backup_append_timestamp: true,
            backup_filename_prefix: Some("testpc".to_string()),
            backup_retention_count: 2,
            backup_include_preferences: true,
            pinned_packages: vec!["Git.Git".to_string()],
            ignored_packages: vec!["Discord.Discord".to_string()],
            ..AltairSettings::default()
        };

        // Seed 3 historical timestamped backups
        fs::write(dir.join("testpc-2026-12-01-01-00-00.toml"), "").unwrap();
        fs::write(dir.join("testpc-2026-12-02-01-00-00.toml"), "").unwrap();
        fs::write(dir.join("testpc-2026-12-03-01-00-00.toml"), "").unwrap();

        let outcome = execute_local_backup(&settings, &dir, &sample_apps()).unwrap();
        assert_eq!(outcome.total_apps, 1);
        assert_eq!(outcome.total_dev_tools, 1);
        assert_eq!(outcome.written_files.len(), 2);
        assert_eq!(outcome.pruned_files, 2);
        assert!(!dir.join("testpc-2026-12-01-01-00-00.toml").exists());
        assert!(!dir.join("testpc-2026-12-02-01-00-00.toml").exists());
        assert!(dir.join("testpc-2026-12-03-01-00-00.toml").exists());

        let defaults = AltairSettings::default();
        assert!(defaults.backup_append_timestamp);
        assert!(defaults.use_official_catalog);

        let toml_raw = fs::read_to_string(&outcome.written_files[0]).unwrap();
        let parsed = AltairBundle::from_toml(&toml_raw).unwrap();
        let prefs = parsed.preferences.expect("preferences included");
        assert_eq!(prefs.pinned_packages, vec!["Git.Git"]);
        assert_eq!(prefs.ignored_packages, vec!["Discord.Discord"]);

        let ub_raw = fs::read_to_string(&outcome.written_files[1]).unwrap();
        let ub_parsed = AltairBundle::from_unigetui_ubundle_json_or_bundle(&ub_raw);
        assert_eq!(ub_parsed.apps.len() + ub_parsed.dev_tools.len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_schedule_due_check_respects_interval_and_startup_debounce() {
        let now = Utc::now();
        let mut s = AltairSettings {
            backup_enabled: true,
            backup_schedule: BackupSchedule::Daily,
            ..AltairSettings::default()
        };
        assert!(is_backup_due(&s, now, false));

        s.backup_last_run_utc = Some((now - Duration::hours(12)).to_rfc3339());
        assert!(!is_backup_due(&s, now, false));

        s.backup_last_run_utc = Some((now - Duration::hours(25)).to_rfc3339());
        assert!(is_backup_due(&s, now, false));

        s.backup_schedule = BackupSchedule::OnStartup;
        s.backup_last_run_utc = Some((now - Duration::minutes(5)).to_rfc3339());
        assert!(!is_backup_due(&s, now, true));
        s.backup_last_run_utc = Some((now - Duration::minutes(20)).to_rfc3339());
        assert!(is_backup_due(&s, now, true));
    }
}
