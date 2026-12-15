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
            let uninstall_command: Option<String> = entry
                .get_value::<String, _>("UninstallString")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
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
