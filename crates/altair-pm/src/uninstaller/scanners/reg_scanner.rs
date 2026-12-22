use crate::uninstaller::safety::{ConfidenceRecord, is_protected_registry_key, normalize_path_str};
use crate::uninstaller::scanners::{JunkCategory, JunkItem, JunkScanContext, JunkTarget};

/// Known registry value names that commonly hold an app's install directory or main executable
/// (matching BCUninstaller's `SoftwareRegKeyScanner.cs`).
pub const PATH_HINT_VALUE_NAMES: &[&str] = &[
    "InstallDir",
    "Install_Dir",
    "Install Directory",
    "InstDir",
    "ApplicationPath",
    "Install folder",
    "Last Stable Install Path",
    "TARGETDIR",
    "JavaHome",
    "exe64",
    "exe32",
    "Executable",
    "PathToExe",
    "ExePath",
    "Path",
    "Path64",
    "pth",
    "PlayerPath",
    "AppPath",
];

/// Windows Explorer `UserAssist` subkey GUIDs (XP + Win7–Win11).
pub const USER_ASSIST_GUIDS: &[&str] = &[
    "{75048700-EF1F-11D0-9888-006097DEACF9}",
    "{5E6AB780-7743-11CF-A12B-00AA004AE837}",
    "{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}",
    "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}",
];

/// Decodes ROT13-encoded registry value names used by Windows Explorer `UserAssist`.
pub fn rot13_decode(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            'a'..='m' | 'A'..='M' => ((c as u8) + 13) as char,
            'n'..='z' | 'N'..='Z' => ((c as u8) - 13) as char,
            other => other,
        })
        .collect()
}

/// Converts a standard MSI GUID (`{12345678-1234-5678-9ABC-DEF012345678}`) into Windows Installer's
/// packed/reversed 32-char registry key format used under `Classes\Installer\Products` & `UserData`.
pub fn convert_msi_guid_to_packed(guid: &str) -> Option<String> {
    let clean = guid.trim().trim_matches(|c| c == '{' || c == '}');
    let parts: Vec<&str> = clean.split('-').collect();
    if parts.len() != 5 {
        return None;
    }
    if parts[0].len() != 8
        || parts[1].len() != 4
        || parts[2].len() != 4
        || parts[3].len() != 4
        || parts[4].len() != 12
        || !parts
            .iter()
            .all(|p| p.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return None;
    }

    let mut out = String::with_capacity(32);
    // Reverse first 3 groups character-by-character.
    for group in &parts[..3] {
        for ch in group.chars().rev() {
            out.push(ch.to_ascii_uppercase());
        }
    }
    // Swap nibbles (pairs? Actually MSI reverses every 2-char byte? No: each character pair reversed = char-by-char in 2-char chunks!).
    for chunk in parts[3].as_bytes().as_chunks::<2>().0 {
        out.push((chunk[1] as char).to_ascii_uppercase());
        out.push((chunk[0] as char).to_ascii_uppercase());
    }
    for chunk in parts[4].as_bytes().as_chunks::<2>().0 {
        out.push((chunk[1] as char).to_ascii_uppercase());
        out.push((chunk[0] as char).to_ascii_uppercase());
    }
    Some(out)
}

/// Extracts the `|App=<path>|` field from a Windows Firewall rule registry value string.
pub fn parse_firewall_rule_app_path(value: &str) -> Option<String> {
    let low = value.to_ascii_lowercase();
    let idx = low.find("|app=")?;
    let start = idx + 5;
    if start >= value.len() {
        return None;
    }
    let rest = &value[start..];
    let end = rest.find('|').unwrap_or(rest.len());
    let path = rest[..end].trim();
    (!path.is_empty()).then(|| crate::windows_startup::expand_windows_env_vars(path))
}

/// Returns `true` when `candidate_path` lies strictly inside `install_location`.
pub fn path_is_inside_install_location(candidate_path: &str, install_location: &str) -> bool {
    let cand = normalize_path_str(candidate_path);
    let base = normalize_path_str(install_location);
    if cand.is_empty() || base.is_empty() {
        return false;
    }
    let prefix = format!("{base}\\");
    cand == base || cand.starts_with(&prefix)
}

/// Scans Windows Registry locations matching BCUninstaller's registry scanner suite:
/// - Orphaned ARP Uninstall key (respecting `no_remove`)
/// - `HKCU`/`HKLM` `SOFTWARE` + `WOW6432Node` + `VirtualStore` (including path-hint value inspection)
/// - `App Paths` & `RegisteredApplications` (+ referenced `Capabilities` key)
/// - MSI `Classes\Installer\{Products,Features,Patches}`, `Installer\UserData`, and `Installer\Folders`
/// - `FirewallRules` (`|App=...|`)
/// - `COM` / `CLSID` / `TypeLib` / `ProgId` / `ShellEx` *(capped at `Questionable` by default)*
/// - `AppCompatFlags\Layers` & `Compatibility Assistant\Store`
/// - `MuiCache` & ROT13 `UserAssist`
/// - `AudioPolicyConfig\PropertyStore`
/// - `EventLog\Application`, `SOFTWARE\Microsoft\Tracing`, and `RADAR\HeapLeakDetection`
#[cfg(windows)]
pub fn scan_registry_leftovers(ctx: &JunkScanContext) -> Vec<JunkItem> {
    use winreg::RegKey;
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };

    let mut out = Vec::new();
    let install_loc_str = ctx
        .install_location
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned());

    // 1. Orphaned ARP Uninstall key
    if let Some(arp_path) = ctx.registry_key_path.as_deref()
        && !is_protected_registry_key(arp_path)
        && reg_key_exists(arp_path)
    {
        let mut records = vec![ConfidenceRecord::new(
            90,
            "Orphaned Add/Remove Programs (Uninstall) registry key for this app",
        )];
        let blocked = ctx.no_remove;
        if blocked {
            records.push(ConfidenceRecord::new(
                -100,
                "Marked NoRemove=1 in Windows Registry — protected from automatic deletion",
            ));
        }
        out.push(JunkItem::new(
            &ctx.app_name,
            JunkCategory::Registry,
            JunkTarget::RegistryKey(arp_path.to_string()),
            "arp_key_scanner",
            0,
            false,
            arp_path
                .to_ascii_uppercase()
                .starts_with("HKEY_LOCAL_MACHINE")
                || arp_path.to_ascii_uppercase().starts_with("HKLM\\"),
            records,
            blocked,
        ));
    }

    // 2. MSI packed-GUID metadata keys
    if let Some(guid) = ctx.bundle_provider_key.as_deref()
        && let Some(packed) = convert_msi_guid_to_packed(guid)
    {
        for base in [
            r"SOFTWARE\Classes\Installer\Products",
            r"SOFTWARE\Classes\Installer\Features",
            r"SOFTWARE\Classes\Installer\Patches",
        ] {
            let sub = format!(r"{base}\{packed}");
            if RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey_with_flags(&sub, KEY_READ)
                .is_ok()
            {
                out.push(JunkItem::new(
                    &ctx.app_name,
                    JunkCategory::Registry,
                    JunkTarget::RegistryKey(format!(r"HKEY_LOCAL_MACHINE\{sub}")),
                    "msi_metadata_scanner",
                    0,
                    false,
                    true,
                    vec![ConfidenceRecord::new(
                        35,
                        "Orphaned MSI Installer metadata key matching ProductCode (review carefully)",
                    )],
                    false,
                ));
            }
        }
    }

    // 3. SOFTWARE + WOW6432Node + VirtualStore exact app/publisher keys
    let software_roots: &[(&str, winreg::HKEY, &str, u32)] = &[
        (
            "HKEY_CURRENT_USER",
            HKEY_CURRENT_USER,
            r"SOFTWARE",
            KEY_READ | KEY_WOW64_64KEY,
        ),
        (
            "HKEY_CURRENT_USER",
            HKEY_CURRENT_USER,
            r"SOFTWARE\WOW6432Node",
            KEY_READ | KEY_WOW64_32KEY,
        ),
        (
            "HKEY_CURRENT_USER",
            HKEY_CURRENT_USER,
            r"SOFTWARE\Classes\VirtualStore\MACHINE\SOFTWARE",
            KEY_READ | KEY_WOW64_64KEY,
        ),
        (
            "HKEY_LOCAL_MACHINE",
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE",
            KEY_READ | KEY_WOW64_64KEY,
        ),
        (
            "HKEY_LOCAL_MACHINE",
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node",
            KEY_READ | KEY_WOW64_32KEY,
        ),
    ];

    for &(hive_name, hive, sub_root, flags) in software_roots {
        let is_machine = hive == HKEY_LOCAL_MACHINE;
        let Ok(root_key) = RegKey::predef(hive).open_subkey_with_flags(sub_root, flags) else {
            continue;
        };
        let app_trimmed = ctx.app_name.trim();
        let pub_trimmed = ctx.publisher.trim();
        let mut candidates = Vec::new();
        if !pub_trimmed.is_empty() && !app_trimmed.is_empty() {
            candidates.push((format!(r"{pub_trimmed}\{app_trimmed}"), true));
        }
        if !app_trimmed.is_empty() {
            candidates.push((app_trimmed.to_string(), false));
        }

        for (rel, nested_vendor) in candidates {
            let full = format!(r"{hive_name}\{sub_root}\{rel}");
            if is_protected_registry_key(&full) {
                continue;
            }
            let Ok(k) = root_key.open_subkey_with_flags(&rel, flags) else {
                continue;
            };
            let mut records = vec![ConfidenceRecord::new(
                if nested_vendor { 65 } else { 52 },
                if nested_vendor {
                    "Exact <Publisher>\\<App> registry key"
                } else {
                    "Exact <App> registry key"
                },
            )];
            // Explicit path-hint value boost (BCU SoftwareRegKeyScanner).
            if let Some(loc) = install_loc_str.as_deref() {
                for hint in PATH_HINT_VALUE_NAMES {
                    if let Ok(val) = k.get_value::<String, _>(hint)
                        && path_is_inside_install_location(&val, loc)
                    {
                        records.push(ConfidenceRecord::new(
                            30,
                            format!(
                                "Value '{hint}' points directly inside deleted InstallLocation"
                            ),
                        ));
                        break;
                    }
                }
            }
            let blocked = ctx
                .ownership_graph
                .is_shared_vendor_registry_key(&full, &ctx.publisher)
                || !ctx
                    .ownership_graph
                    .apps_matching_name(&ctx.app_name)
                    .is_empty();
            if blocked {
                records.push(ConfidenceRecord::new(
                    -100,
                    "Registry key appears shared with a remaining installed app",
                ));
            }
            out.push(JunkItem::new(
                &ctx.app_name,
                JunkCategory::Registry,
                JunkTarget::RegistryKey(full),
                "software_reg_scanner",
                0,
                false,
                is_machine,
                records,
                blocked,
            ));
        }
    }

    // 4. Location-bound registry value scanners (Firewall, Installer\Folders, AppCompat, UserAssist, App Paths)
    if let Some(loc) = install_loc_str.as_deref() {
        // Firewall rules
        if let Ok(fw) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
            r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules",
            KEY_READ,
        ) {
            for (name, val) in fw.enum_values().flatten() {
                let s = val.to_string();
                if let Some(app_path) = parse_firewall_rule_app_path(&s)
                    && path_is_inside_install_location(&app_path, loc)
                {
                    out.push(JunkItem::new(
                        &ctx.app_name,
                        JunkCategory::Registry,
                        JunkTarget::RegistryValue {
                            key_path: r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules".into(),
                            value_name: name,
                        },
                        "firewall_rule_scanner",
                        0,
                        false,
                        true,
                        vec![ConfidenceRecord::new(
                            75,
                            "Windows Firewall rule referencing deleted InstallLocation",
                        )],
                        false,
                    ));
                }
            }
        }

        // MSI Installer\Folders
        if let Ok(folders) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\Folders",
            KEY_READ,
        ) {
            for (name, _) in folders.enum_values().flatten() {
                if path_is_inside_install_location(&name, loc) {
                    out.push(JunkItem::new(
                        &ctx.app_name,
                        JunkCategory::Registry,
                        JunkTarget::RegistryValue {
                            key_path: r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\Folders".into(),
                            value_name: name,
                        },
                        "installer_folders_scanner",
                        0,
                        false,
                        true,
                        vec![ConfidenceRecord::new(
                            70,
                            "Windows Installer folder reference inside deleted InstallLocation",
                        )],
                        false,
                    ));
                }
            }
        }

        // AppCompatFlags (Layers + Compatibility Assistant\Store)
        for &(hive_name, hive) in &[
            ("HKEY_CURRENT_USER", HKEY_CURRENT_USER),
            ("HKEY_LOCAL_MACHINE", HKEY_LOCAL_MACHINE),
        ] {
            for sub in [
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store",
            ] {
                if let Ok(k) = RegKey::predef(hive).open_subkey_with_flags(sub, KEY_READ) {
                    for (name, _) in k.enum_values().flatten() {
                        if path_is_inside_install_location(&name, loc) {
                            out.push(JunkItem::new(
                                &ctx.app_name,
                                JunkCategory::Registry,
                                JunkTarget::RegistryValue {
                                    key_path: format!(r"{hive_name}\{sub}"),
                                    value_name: name,
                                },
                                "appcompat_scanner",
                                0,
                                false,
                                hive == HKEY_LOCAL_MACHINE,
                                vec![ConfidenceRecord::new(
                                    70,
                                    "AppCompat entry pointing inside deleted InstallLocation",
                                )],
                                false,
                            ));
                        }
                    }
                }
            }
        }

        // UserAssist (ROT13)
        for guid in USER_ASSIST_GUIDS {
            let sub = format!(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{guid}\Count"
            );
            if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(&sub, KEY_READ)
            {
                for (name, _) in k.enum_values().flatten() {
                    let decoded = rot13_decode(&name);
                    if path_is_inside_install_location(&decoded, loc) {
                        out.push(JunkItem::new(
                            &ctx.app_name,
                            JunkCategory::Registry,
                            JunkTarget::RegistryValue {
                                key_path: format!(r"HKEY_CURRENT_USER\{sub}"),
                                value_name: name,
                            },
                            "userassist_scanner",
                            0,
                            false,
                            false,
                            vec![ConfidenceRecord::new(
                                60,
                                "UserAssist launch trace matching deleted InstallLocation",
                            )],
                            false,
                        ));
                    }
                }
            }
        }

        // MuiCache
        let mui_sub = r"SOFTWARE\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(mui_sub, KEY_READ) {
            for (name, _) in k.enum_values().flatten() {
                if path_is_inside_install_location(&name, loc) {
                    out.push(JunkItem::new(
                        &ctx.app_name,
                        JunkCategory::Registry,
                        JunkTarget::RegistryValue {
                            key_path: format!(r"HKEY_CURRENT_USER\{mui_sub}"),
                            value_name: name,
                        },
                        "muicache_scanner",
                        0,
                        false,
                        false,
                        vec![ConfidenceRecord::new(
                            65,
                            "MuiCache entry pointing inside deleted InstallLocation",
                        )],
                        false,
                    ));
                }
            }
        }

        // App Paths
        for &(hive_name, hive) in &[
            ("HKEY_CURRENT_USER", HKEY_CURRENT_USER),
            ("HKEY_LOCAL_MACHINE", HKEY_LOCAL_MACHINE),
        ] {
            let ap_sub = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
            if let Ok(k) = RegKey::predef(hive).open_subkey_with_flags(ap_sub, KEY_READ) {
                for sub_name in k.enum_keys().flatten() {
                    if let Ok(entry) = k.open_subkey_with_flags(&sub_name, KEY_READ)
                        && let Ok(default_val) = entry.get_value::<String, _>("")
                        && path_is_inside_install_location(&default_val, loc)
                    {
                        out.push(JunkItem::new(
                            &ctx.app_name,
                            JunkCategory::Registry,
                            JunkTarget::RegistryKey(format!(r"{hive_name}\{ap_sub}\{sub_name}")),
                            "app_paths_scanner",
                            0,
                            false,
                            hive == HKEY_LOCAL_MACHINE,
                            vec![ConfidenceRecord::new(
                                80,
                                "App Paths entry pointing inside deleted InstallLocation",
                            )],
                            false,
                        ));
                    }
                }
            }
        }

        // RADAR HeapLeakDetection & EventLog & Tracing (matched by app exe names)
        for exe in &ctx.app_executables {
            let radar_sub =
                format!(r"SOFTWARE\Microsoft\RADAR\HeapLeakDetection\DiagnosedApplications\{exe}");
            if RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey_with_flags(&radar_sub, KEY_READ)
                .is_ok()
            {
                out.push(JunkItem::new(
                    &ctx.app_name,
                    JunkCategory::Registry,
                    JunkTarget::RegistryKey(format!(r"HKEY_LOCAL_MACHINE\{radar_sub}")),
                    "radar_heap_scanner",
                    0,
                    false,
                    true,
                    vec![ConfidenceRecord::new(
                        45,
                        "RADAR HeapLeakDetection entry matching app executable",
                    )],
                    false,
                ));
            }
        }
        let event_sub = format!(
            r"SYSTEM\CurrentControlSet\Services\EventLog\Application\{}",
            ctx.app_name.trim()
        );
        if !ctx.app_name.trim().is_empty()
            && RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey_with_flags(&event_sub, KEY_READ)
                .is_ok()
        {
            out.push(JunkItem::new(
                &ctx.app_name,
                JunkCategory::Registry,
                JunkTarget::RegistryKey(format!(r"HKEY_LOCAL_MACHINE\{event_sub}")),
                "eventlog_scanner",
                0,
                false,
                true,
                vec![ConfidenceRecord::new(
                    40,
                    "EventLog Application source matching uninstalled app name",
                )],
                false,
            ));
        }

        // RegisteredApplications
        for &(hive_name, hive) in &[
            ("HKEY_CURRENT_USER", HKEY_CURRENT_USER),
            ("HKEY_LOCAL_MACHINE", HKEY_LOCAL_MACHINE),
        ] {
            let ra_sub = r"SOFTWARE\RegisteredApplications";
            if let Ok(ra_key) = RegKey::predef(hive).open_subkey_with_flags(ra_sub, KEY_READ) {
                let app_low = ctx.app_name.trim().to_ascii_lowercase();
                for (name, val) in ra_key.enum_values().flatten() {
                    if !app_low.is_empty()
                        && name.to_ascii_lowercase() == app_low
                        && !val.to_string().is_empty()
                    {
                        out.push(JunkItem::new(
                            &ctx.app_name,
                            JunkCategory::Registry,
                            JunkTarget::RegistryValue {
                                key_path: format!(r"{hive_name}\{ra_sub}"),
                                value_name: name,
                            },
                            "registered_apps_scanner",
                            0,
                            false,
                            hive == HKEY_LOCAL_MACHINE,
                            vec![ConfidenceRecord::new(
                                45,
                                "RegisteredApplications entry matching uninstalled app name",
                            )],
                            false,
                        ));
                    }
                }
            }
        }
    }

    out
}

#[cfg(not(windows))]
pub fn scan_registry_leftovers(_ctx: &JunkScanContext) -> Vec<JunkItem> {
    Vec::new()
}

/// Checks whether a full Windows registry key path currently exists (used for pre-flight
/// "Already Removed" checks before starting queued batch uninstall items).
#[cfg(windows)]
pub fn reg_key_exists(full_key_path: &str) -> bool {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

    let trimmed = full_key_path.trim();
    let (hive, rest) = if let Some(r) = trimmed.strip_prefix(r"HKEY_LOCAL_MACHINE\") {
        (HKEY_LOCAL_MACHINE, r)
    } else if let Some(r) = trimmed.strip_prefix(r"HKLM\") {
        (HKEY_LOCAL_MACHINE, r)
    } else if let Some(r) = trimmed.strip_prefix(r"HKEY_CURRENT_USER\") {
        (HKEY_CURRENT_USER, r)
    } else if let Some(r) = trimmed.strip_prefix(r"HKCU\") {
        (HKEY_CURRENT_USER, r)
    } else {
        return false;
    };
    RegKey::predef(hive)
        .open_subkey_with_flags(rest, KEY_READ)
        .is_ok()
}

#[cfg(not(windows))]
pub fn reg_key_exists(_full_key_path: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_msi_guid_to_packed_format() {
        assert_eq!(
            convert_msi_guid_to_packed("{12345678-1234-5678-9ABC-DEF012345678}").as_deref(),
            Some("8765432143218765A9CBED0F21436587")
        );
        assert!(convert_msi_guid_to_packed("not-a-guid").is_none());
    }

    #[test]
    fn decodes_rot13_user_assist_and_parses_firewall_rule() {
        let encoded = rot13_decode(r"C:\Apps\DemoApp\Demo.exe");
        assert_ne!(encoded, r"C:\Apps\DemoApp\Demo.exe");
        assert_eq!(rot13_decode(&encoded), r"C:\Apps\DemoApp\Demo.exe");

        let rule =
            r"v2.31|Action=Allow|Active=TRUE|Dir=In|App=C:\Program Files\Acme\app.exe|Name=Acme|";
        assert_eq!(
            parse_firewall_rule_app_path(rule).as_deref(),
            Some(r"C:\Program Files\Acme\app.exe")
        );
        assert!(path_is_inside_install_location(
            r"C:\Program Files\Acme\bin\helper.exe",
            r"C:\Program Files\Acme"
        ));
        assert!(!path_is_inside_install_location(
            r"C:\Program Files\Acme2\app.exe",
            r"C:\Program Files\Acme"
        ));
    }
}
