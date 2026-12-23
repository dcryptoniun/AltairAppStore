use altair_core::{InstallScope, InstalledApp, PackageSourceKind};
use std::collections::HashMap;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

const UNINSTALL_SUBKEYS: &[(&str, &str, winreg::HKEY, bool)] = &[
    (
        "HKEY_LOCAL_MACHINE",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        HKEY_LOCAL_MACHINE,
        true,
    ),
    (
        "HKEY_LOCAL_MACHINE",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        HKEY_LOCAL_MACHINE,
        false,
    ),
    (
        "HKEY_CURRENT_USER",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        HKEY_CURRENT_USER,
        true,
    ),
    (
        "HKEY_CURRENT_USER",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        HKEY_CURRENT_USER,
        false,
    ),
];

/// Deduplicates ARP registry entries sharing `(normalized_name, install_scope, location_slot)`
/// by keeping the highest normalized version and filling in missing metadata from superseded entries.
/// Distinct install directories (e.g. a side-by-side manual install vs standard folder) stay separate.
pub fn dedup_registry_entries(raw: Vec<InstalledApp>) -> Vec<InstalledApp> {
    let mut index_by_key: HashMap<(String, Option<InstallScope>, Option<String>), usize> =
        HashMap::new();
    let mut apps: Vec<InstalledApp> = Vec::with_capacity(raw.len());

    for mut candidate in raw {
        if altair_core::is_placeholder_version(&candidate.installed_version) {
            candidate.installed_version.clear();
        }
        let loc_slot = crate::duplicates::normalize_install_location_cmp(
            candidate.install_location.as_deref(),
        );
        let norm_name = normalize_app_name(&candidate.name);
        let key = (norm_name.clone(), candidate.install_scope, loc_slot.clone());
        // If `candidate` has no InstallLocation yet, match an existing entry of the same (name, scope)
        // so WOW6432Node / fallback registry mirrors still merge cleanly.
        let existing_idx = index_by_key.get(&key).copied().or_else(|| {
            if loc_slot.is_none() {
                apps.iter().position(|existing| {
                    normalize_app_name(&existing.name) == norm_name
                        && existing.install_scope == candidate.install_scope
                })
            } else {
                apps.iter().position(|existing| {
                    normalize_app_name(&existing.name) == norm_name
                        && existing.install_scope == candidate.install_scope
                        && existing.install_location.is_none()
                })
            }
        });
        if let Some(idx) = existing_idx {
            let existing = &mut apps[idx];
            let winner = altair_core::prefer_higher_version(
                &existing.installed_version,
                &candidate.installed_version,
            );
            let candidate_wins = !candidate.installed_version.trim().is_empty()
                && winner == candidate.installed_version.trim()
                && !altair_core::versions_match_clean(
                    &existing.installed_version,
                    &candidate.installed_version,
                );
            if candidate_wins {
                let mut merged = candidate;
                if merged.install_location.is_none() {
                    merged.install_location = existing.install_location.clone();
                }
                if merged.uninstall_command.is_none() {
                    merged.uninstall_command = existing.uninstall_command.clone();
                }
                if merged.quiet_uninstall_command.is_none() {
                    merged.quiet_uninstall_command = existing.quiet_uninstall_command.clone();
                }
                if merged.registry_key_path.is_none() {
                    merged.registry_key_path = existing.registry_key_path.clone();
                }
                if merged.bundle_provider_key.is_none() {
                    merged.bundle_provider_key = existing.bundle_provider_key.clone();
                }
                merged.windows_installer |= existing.windows_installer;
                merged.no_remove |= existing.no_remove;
                merged.is_update |= existing.is_update;
                if merged.is_64bit.is_none() {
                    merged.is_64bit = existing.is_64bit;
                }
                if merged.publisher.trim().is_empty() {
                    merged.publisher = existing.publisher.clone();
                }
                if merged.estimated_size_kb.is_none() {
                    merged.estimated_size_kb = existing.estimated_size_kb;
                }
                if merged.install_date.is_none() {
                    merged.install_date = existing.install_date.clone();
                }
                *existing = merged;
            } else {
                if existing.install_location.is_none() {
                    existing.install_location = candidate.install_location;
                }
                if existing.uninstall_command.is_none() {
                    existing.uninstall_command = candidate.uninstall_command;
                }
                if existing.quiet_uninstall_command.is_none() {
                    existing.quiet_uninstall_command = candidate.quiet_uninstall_command;
                }
                if existing.registry_key_path.is_none() {
                    existing.registry_key_path = candidate.registry_key_path;
                }
                if existing.bundle_provider_key.is_none() {
                    existing.bundle_provider_key = candidate.bundle_provider_key;
                }
                existing.windows_installer |= candidate.windows_installer;
                existing.no_remove |= candidate.no_remove;
                existing.is_update |= candidate.is_update;
                if existing.is_64bit.is_none() {
                    existing.is_64bit = candidate.is_64bit;
                }
                if existing.publisher.trim().is_empty() {
                    existing.publisher = candidate.publisher;
                }
                if existing.estimated_size_kb.is_none() {
                    existing.estimated_size_kb = candidate.estimated_size_kb;
                }
                if existing.install_date.is_none() {
                    existing.install_date = candidate.install_date;
                }
            }
        } else {
            index_by_key.insert(key, apps.len());
            apps.push(candidate);
        }
    }

    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    apps
}

/// Scans Windows Registry Uninstall (ARP) keys for fast startup inventory.
pub fn scan_registry_installed_apps() -> Vec<InstalledApp> {
    let mut apps = Vec::new();

    for &(hive_name, subkey_path, hive, is_64bit) in UNINSTALL_SUBKEYS {
        let root = RegKey::predef(hive);
        let Ok(uninstall_key) = root.open_subkey_with_flags(subkey_path, KEY_READ) else {
            continue;
        };

        for key_name in uninstall_key.enum_keys().flatten() {
            let Ok(entry) = uninstall_key.open_subkey_with_flags(&key_name, KEY_READ) else {
                continue;
            };

            let system_component: u32 = entry.get_value("SystemComponent").unwrap_or(0);
            if system_component == 1 {
                continue;
            }
            let parent_key_name = entry
                .get_value::<String, _>("ParentKeyName")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if parent_key_name.is_some() {
                continue;
            }
            let release_type = entry
                .get_value::<String, _>("ReleaseType")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let is_update = release_type.contains("update") || release_type.contains("hotfix");

            let Ok(name) = entry.get_value::<String, _>("DisplayName") else {
                continue;
            };
            let name = name.trim().to_string();
            if name.is_empty() {
                continue;
            }

            let raw_version: String = entry
                .get_value::<String, _>("DisplayVersion")
                .unwrap_or_default()
                .trim()
                .to_string();
            let version = if altair_core::is_placeholder_version(&raw_version) {
                String::new()
            } else {
                raw_version
            };
            let publisher: String = entry
                .get_value::<String, _>("Publisher")
                .unwrap_or_default()
                .trim()
                .to_string();

            let install_location: Option<String> = entry
                .get_value::<String, _>("InstallLocation")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let quiet_uninstall_command: Option<String> = entry
                .get_value::<String, _>("QuietUninstallString")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            // Keep raw `UninstallString` distinct so Silent -> Interactive fallback never loses it.
            let uninstall_command: Option<String> = entry
                .get_value::<String, _>("UninstallString")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let windows_installer = entry.get_value::<u32, _>("WindowsInstaller").unwrap_or(0) != 0;
            let no_remove = entry.get_value::<u32, _>("NoRemove").unwrap_or(0) != 0;
            let bundle_provider_key: Option<String> = entry
                .get_value::<String, _>("BundleProviderKey")
                .ok()
                .and_then(|s| crate::uninstaller::fingerprint::extract_guid(&s))
                .or_else(|| crate::uninstaller::fingerprint::extract_guid(&key_name))
                .or_else(|| {
                    uninstall_command
                        .as_deref()
                        .and_then(crate::uninstaller::fingerprint::extract_guid)
                });
            let registry_key_path = Some(format!(r"{hive_name}\{subkey_path}\{key_name}"));
            let estimated_size_kb: Option<u64> = entry
                .get_value::<u32, _>("EstimatedSize")
                .ok()
                .map(|v| v as u64);
            let install_date: Option<String> = entry
                .get_value::<String, _>("InstallDate")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let is_user_path = install_location
                .as_deref()
                .is_some_and(|loc| loc.to_ascii_lowercase().contains("\\appdata\\local\\"));
            let install_scope = Some(if hive == HKEY_CURRENT_USER || is_user_path {
                InstallScope::User
            } else {
                InstallScope::Machine
            });

            apps.push(InstalledApp {
                id: key_name,
                name,
                publisher,
                installed_version: version,
                available_version: None,
                source: PackageSourceKind::Unknown,
                update_source: None,
                winget_id: None,
                catalog_slug: None,
                install_location,
                uninstall_command,
                quiet_uninstall_command,
                registry_key_path,
                bundle_provider_key,
                windows_installer,
                no_remove,
                is_update,
                is_64bit: Some(is_64bit),
                install_scope,
                is_pinned: false,
                is_ignored: false,
                is_self_updating: false,
                estimated_size_kb,
                install_date,
            });
        }
    }

    dedup_registry_entries(apps)
}

/// Scans ARP Registry `URLInfoAbout` and `HelpLink` fields for GitHub repository URLs
/// (`https://github.com/owner/repo`), keyed by lowercase ARP key and normalized app name.
pub fn scan_registry_github_hints() -> std::collections::HashMap<String, String> {
    let mut hints = std::collections::HashMap::new();
    for &(_hive_name, subkey_path, hive, _is_64bit) in UNINSTALL_SUBKEYS {
        let root = RegKey::predef(hive);
        let Ok(uninstall_key) = root.open_subkey_with_flags(subkey_path, KEY_READ) else {
            continue;
        };
        for key_name in uninstall_key.enum_keys().flatten() {
            let Ok(entry) = uninstall_key.open_subkey_with_flags(&key_name, KEY_READ) else {
                continue;
            };
            let Ok(name) = entry.get_value::<String, _>("DisplayName") else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            for field in ["URLInfoAbout", "HelpLink", "URLUpdateInfo"] {
                if let Ok(raw_url) = entry.get_value::<String, _>(field)
                    && let Some(repo) =
                        altair_core::AltairSettings::parse_github_repo_slug(&raw_url)
                    && raw_url.to_ascii_lowercase().contains("github.com/")
                {
                    hints
                        .entry(key_name.to_ascii_lowercase())
                        .or_insert_with(|| repo.clone());
                    hints
                        .entry(normalize_app_name(name))
                        .or_insert_with(|| repo);
                    break;
                }
            }
        }
    }
    hints
}

/// Normalizes an application display name for fuzzy matching against curated entries.
pub fn normalize_app_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Splits a quote-aware CLI argument string without invoking a shell (`cmd /C`).
pub fn split_cli_args_safe(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = raw.trim().chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            '\\' if in_quotes && chars.peek() == Some(&'"') => {
                if let Some(next_q) = chars.next() {
                    current.push(next_q);
                }
            }
            other => current.push(other),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

/// Parses a Windows ARP `UninstallString` / `QuietUninstallString` into `(executable, args)`.
/// Handles quoted paths and unquoted paths with spaces ending in `.exe` without shell interpolation.
pub fn parse_windows_command_line(raw: &str) -> Option<(String, Vec<String>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end_q = rest.find('"')?;
        let exe = rest[..end_q].trim().to_string();
        if exe.is_empty() {
            return None;
        }
        let args = split_cli_args_safe(&rest[end_q + 1..]);
        return Some((exe, args));
    }

    let lower = trimmed.to_ascii_lowercase();
    if let Some(pos) = lower.find(".exe") {
        let after = pos + 4;
        if after == trimmed.len()
            || trimmed[after..]
                .chars()
                .next()
                .is_some_and(char::is_whitespace)
        {
            let exe = trimmed[..after].trim().to_string();
            let args = split_cli_args_safe(&trimmed[after..]);
            return Some((exe, args));
        }
    }

    let mut parts = split_cli_args_safe(trimmed);
    if parts.is_empty() {
        return None;
    }
    let exe = parts.remove(0);
    Some((exe, parts))
}

/// Normalizes an ARP uninstall command into `(program, args)` with unattended silent flags
/// when `!interactive` (supporting MSI `msiexec`, Inno Setup `unins0*.exe`, and NSIS).
pub fn build_quiet_arp_uninstall_command(
    raw_cmd: &str,
    interactive: bool,
) -> Option<(String, Vec<String>)> {
    let (exe, mut args) = parse_windows_command_line(raw_cmd)?;
    let exe_lower = std::path::Path::new(&exe)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&exe)
        .to_ascii_lowercase();

    if exe_lower == "msiexec" || exe_lower == "msiexec.exe" {
        for arg in &mut args {
            if arg.eq_ignore_ascii_case("/I") {
                *arg = "/X".to_string();
            } else if let Some(rest) = arg.strip_prefix("/I").or_else(|| arg.strip_prefix("/i"))
                && rest.starts_with('{')
            {
                *arg = format!("/X{rest}");
            }
        }
        let has_quiet = args.iter().any(|a| {
            let l = a.to_ascii_lowercase();
            l.starts_with("/q") || l == "/passive"
        });
        if !has_quiet {
            args.push(if interactive {
                "/passive".to_string()
            } else {
                "/qn".to_string()
            });
        }
        if !args.iter().any(|a| a.eq_ignore_ascii_case("/norestart")) {
            args.push("/norestart".to_string());
        }
        return Some((exe, args));
    }

    if !interactive {
        if exe_lower.starts_with("unins0") {
            for flag in ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"] {
                if !args.iter().any(|a| a.eq_ignore_ascii_case(flag)) {
                    args.push(flag.to_string());
                }
            }
        } else if (exe_lower.contains("uninstall") || exe_lower.contains("uninst"))
            && !args.iter().any(|a| {
                matches!(
                    a.to_ascii_lowercase().as_str(),
                    "/s" | "-s" | "--silent" | "/silent" | "/verysilent" | "/quiet"
                )
            })
        {
            args.push("/S".to_string());
        }
    }

    Some((exe, args))
}

/// Executes a Windows ARP Registry uninstall command directly (no `cmd /C`), automatically
/// falling back to UAC elevation if Windows returns `ERROR_ELEVATION_REQUIRED` (740).
pub async fn execute_arp_uninstall(
    raw_cmd: &str,
    interactive: bool,
    elevate: bool,
    tx: &tokio::sync::mpsc::Sender<crate::provider::ProgressEvent>,
) -> anyhow::Result<()> {
    use crate::process::CREATE_NO_WINDOW;
    use crate::provider::ProgressEvent;

    let (exe, args) = build_quiet_arp_uninstall_command(raw_cmd, interactive)
        .ok_or_else(|| anyhow::anyhow!("Invalid or empty Windows uninstall command."))?;

    let _ = tx
        .send(ProgressEvent::LogLine(format!(
            "[uninstall] Executing ARP uninstaller: {} {}",
            exe,
            args.join(" ")
        )))
        .await;
    let _ = tx
        .send(ProgressEvent::Status("Uninstalling package...".into()))
        .await;
    let _ = tx.send(ProgressEvent::bounded_progress(35.0, None)).await;

    let code = if elevate {
        crate::elevated::run_elevated_executable(std::path::Path::new(&exe), &args, interactive)
            .await?
    } else {
        let mut cmd = tokio::process::Command::new(&exe);
        cmd.args(&args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        match cmd.status().await {
            Ok(status) => status.code().unwrap_or(-1),
            Err(err) if err.raw_os_error() == Some(740) => {
                let _ = tx
                    .send(ProgressEvent::LogLine(
                        "[uninstall] Elevation required (740); requesting UAC permission..."
                            .to_string(),
                    ))
                    .await;
                crate::elevated::run_elevated_executable(
                    std::path::Path::new(&exe),
                    &args,
                    interactive,
                )
                .await?
            }
            Err(err) => return Err(err.into()),
        }
    };

    if code == 0 || code == 3010 {
        let _ = tx.send(ProgressEvent::bounded_progress(100.0, None)).await;
        return Ok(());
    }

    anyhow::bail!("Windows uninstaller exited with code {code}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_and_unquoted_windows_uninstall_commands() {
        let (exe, args) =
            parse_windows_command_line(r#""C:\Program Files\My App\unins000.exe" /LOG"#).unwrap();
        assert_eq!(exe, r"C:\Program Files\My App\unins000.exe");
        assert_eq!(args, vec!["/LOG"]);

        let (exe2, args2) =
            parse_windows_command_line(r"C:\Program Files\Demo App\uninstall.exe /S").unwrap();
        assert_eq!(exe2, r"C:\Program Files\Demo App\uninstall.exe");
        assert_eq!(args2, vec!["/S"]);

        let (msi_exe, msi_args) =
            build_quiet_arp_uninstall_command("MsiExec.exe /I{1234-ABCD}", false).unwrap();
        assert_eq!(msi_exe, "MsiExec.exe");
        assert_eq!(msi_args, vec!["/X{1234-ABCD}", "/qn", "/norestart"]);

        let (inno_exe, inno_args) = build_quiet_arp_uninstall_command(
            r#""C:\Users\me\AppData\Local\Programs\App\unins000.exe""#,
            false,
        )
        .unwrap();
        assert_eq!(
            inno_exe,
            r"C:\Users\me\AppData\Local\Programs\App\unins000.exe"
        );
        assert_eq!(
            inno_args,
            vec!["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]
        );
    }

    #[test]
    fn dedup_registry_entries_keeps_higher_version_and_merges_metadata() {
        let make = |id: &str, ver: &str, loc: Option<&str>| InstalledApp {
            id: id.into(),
            name: "Anything".into(),
            publisher: String::new(),
            installed_version: ver.into(),
            available_version: None,
            source: PackageSourceKind::Unknown,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: loc.map(str::to_string),
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: Some(InstallScope::User),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };
        let deduped = dedup_registry_entries(vec![
            make("Anything_old", "0.8.2", Some(r"C:\Users\me\Anything")),
            make("Anything_new", "v0.9.0", None),
        ]);
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].installed_version, "v0.9.0");
        assert_eq!(
            deduped[0].install_location.as_deref(),
            Some(r"C:\Users\me\Anything")
        );
    }
}
