use altair_core::{InstallScope, InstalledApp, PackageSourceKind};
use std::collections::HashSet;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

const UNINSTALL_SUBKEYS: &[(&str, winreg::HKEY)] = &[
    (
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        HKEY_LOCAL_MACHINE,
    ),
    (
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        HKEY_LOCAL_MACHINE,
    ),
    (
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        HKEY_CURRENT_USER,
    ),
];

/// Scans Windows Registry Uninstall (ARP) keys for fast startup inventory.
pub fn scan_registry_installed_apps() -> Vec<InstalledApp> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();

    for &(subkey_path, hive) in UNINSTALL_SUBKEYS {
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
            if entry.get_value::<String, _>("ParentKeyName").is_ok() {
                continue;
            }

            let Ok(name) = entry.get_value::<String, _>("DisplayName") else {
                continue;
            };
            let name = name.trim().to_string();
            if name.is_empty() {
                continue;
            }

            let version: String = entry
                .get_value::<String, _>("DisplayVersion")
                .unwrap_or_default()
                .trim()
                .to_string();
            let publisher: String = entry
                .get_value::<String, _>("Publisher")
                .unwrap_or_default()
                .trim()
                .to_string();

            let dedup_key = format!(
                "{}|{}",
                name.to_ascii_lowercase(),
                version.to_ascii_lowercase()
            );
            if !seen.insert(dedup_key) {
                continue;
            }

            let install_location: Option<String> = entry
                .get_value::<String, _>("InstallLocation")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let quiet_uninstall: Option<String> = entry
                .get_value::<String, _>("QuietUninstallString")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let uninstall_command: Option<String> = quiet_uninstall.or_else(|| {
                entry
                    .get_value::<String, _>("UninstallString")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            });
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
                winget_id: None,
                catalog_slug: None,
                install_location,
                uninstall_command,
                install_scope,
                is_pinned: false,
                is_ignored: false,
                is_self_updating: false,
                estimated_size_kb,
                install_date,
            });
        }
    }

    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    apps
}

/// Scans ARP Registry `URLInfoAbout` and `HelpLink` fields for GitHub repository URLs
/// (`https://github.com/owner/repo`), keyed by lowercase ARP key and normalized app name.
pub fn scan_registry_github_hints() -> std::collections::HashMap<String, String> {
    let mut hints = std::collections::HashMap::new();
    for &(subkey_path, hive) in UNINSTALL_SUBKEYS {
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
            if let Some(rest) = arg.strip_prefix("/I").or_else(|| arg.strip_prefix("/i")) {
                *arg = format!("/X{rest}");
            } else if arg.eq_ignore_ascii_case("/I") {
                *arg = "/X".to_string();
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
}
