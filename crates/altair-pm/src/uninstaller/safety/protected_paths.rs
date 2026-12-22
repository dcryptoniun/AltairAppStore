use std::path::Path;

/// Critical directory basenames that must never be deleted directly (combining Altair's
/// existing `cleanup.rs` list with BCUninstaller's `DirectoryNameBlacklist`).
pub const PROTECTED_DIR_BASENAMES: &[&str] = &[
    "microsoft",
    "microsoft games",
    "windows",
    "windows nt",
    "windows photo viewer",
    "windows mail",
    "windows defender",
    "windows media player",
    "windowsapps",
    "system32",
    "syswow64",
    "winsxs",
    "drivers",
    "driverstore",
    "packages",
    "temp",
    "programs",
    "common",
    "common files",
    "clients",
    "downloads",
    "desktop",
    "documents",
    "internet explorer",
    "application data",
    "history",
    "uninstall information",
    "reference assemblies",
    "installshield installation information",
    "installer",
    "directx",
    "directxredist",
    "microsoft.net",
    "package cache",
    "com.dc.altair",
    "com.dc.altairdev",
    "altair app store",
    "altair",
];

/// Generic token stopwords — never match a leftover folder/key solely on one of these words.
pub const GENERIC_STOPWORDS: &[&str] = &[
    "app",
    "apps",
    "bin",
    "binaries",
    "client",
    "common",
    "config",
    "configuration",
    "core",
    "data",
    "desktop",
    "helper",
    "install",
    "installer",
    "launcher",
    "lib",
    "local",
    "manager",
    "media",
    "player",
    "portable",
    "pro",
    "program",
    "programs",
    "runtime",
    "server",
    "service",
    "settings",
    "setup",
    "shared",
    "software",
    "studio",
    "system",
    "temp",
    "tool",
    "tools",
    "update",
    "updater",
    "user",
    "users",
    "util",
    "utils",
    "windows",
];

/// Critical registry root keys that must NEVER be deleted as leftovers.
pub const PROTECTED_REGISTRY_ROOTS: &[&str] = &[
    r"hklm",
    r"hkcu",
    r"hkcr",
    r"hku",
    r"hkey_local_machine",
    r"hkey_current_user",
    r"hkey_classes_root",
    r"hkey_users",
    r"hkey_local_machine\software",
    r"hkey_local_machine\software\wow6432node",
    r"hkey_local_machine\software\microsoft",
    r"hkey_local_machine\software\wow6432node\microsoft",
    r"hkey_local_machine\software\microsoft\windows",
    r"hkey_local_machine\software\microsoft\windows\currentversion",
    r"hkey_local_machine\software\microsoft\windows\currentversion\uninstall",
    r"hkey_local_machine\software\wow6432node\microsoft\windows\currentversion\uninstall",
    r"hkey_local_machine\software\policies",
    r"hkey_local_machine\software\classes",
    r"hkey_local_machine\software\classes\clsid",
    r"hkey_local_machine\software\classes\typelib",
    r"hkey_local_machine\software\classes\interface",
    r"hkey_local_machine\software\classes\installer",
    r"hkey_local_machine\software\registeredapplications",
    r"hkey_local_machine\system",
    r"hkey_local_machine\system\currentcontrolset",
    r"hkey_local_machine\system\currentcontrolset\services",
    r"hkey_local_machine\system\currentcontrolset\services\eventlog",
    r"hkey_local_machine\system\currentcontrolset\services\eventlog\application",
    r"hkey_local_machine\system\currentcontrolset\services\sharedaccess\parameters\firewallpolicy\firewallrules",
    r"hkey_current_user\software",
    r"hkey_current_user\software\wow6432node",
    r"hkey_current_user\software\microsoft",
    r"hkey_current_user\software\microsoft\windows",
    r"hkey_current_user\software\microsoft\windows\currentversion",
    r"hkey_current_user\software\microsoft\windows\currentversion\uninstall",
    r"hkey_current_user\software\wow6432node\microsoft\windows\currentversion\uninstall",
    r"hkey_current_user\software\classes",
    r"hkey_current_user\software\classes\clsid",
    r"hkey_current_user\software\registeredapplications",
    r"hkey_current_user\software\policies",
];

/// Container registry key names stepped over (never deleted directly) when scanning `SOFTWARE`.
pub const PROTECTED_REG_KEY_NAMES: &[&str] = &[
    "microsoft",
    "wow6432node",
    "windows",
    "classes",
    "clients",
    "registeredapplications",
    "policies",
    "com.dc.altair",
    "com.dc.altairdev",
    "altair",
    "altair app store",
];

/// Normalizes a Windows/POSIX path string for case-insensitive containment checks.
pub fn normalize_path_str(raw: &str) -> String {
    let mut s = raw.trim().trim_matches('"').replace('/', "\\");
    if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
        s = format!(r"\\{unc}");
    } else if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped.to_string();
    }
    while s.ends_with('\\') && s.len() > 3 {
        s.pop();
    }
    s.to_ascii_lowercase()
}

/// Normalizes a registry path prefix (`HKLM\` → `hkey_local_machine\`, `HKCU\` → `hkey_current_user\`).
pub fn normalize_registry_path(raw: &str) -> String {
    let cleaned = raw
        .trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    if let Some(rest) = cleaned.strip_prefix("hklm\\") {
        format!(r"hkey_local_machine\{rest}")
    } else if let Some(rest) = cleaned.strip_prefix("hkcu\\") {
        format!(r"hkey_current_user\{rest}")
    } else if let Some(rest) = cleaned.strip_prefix("hkcr\\") {
        format!(r"hkey_classes_root\{rest}")
    } else if let Some(rest) = cleaned.strip_prefix("hku\\") {
        format!(r"hkey_users\{rest}")
    } else {
        cleaned
    }
}

/// Returns `true` when `token` is a generic stopword or too short to safely match alone.
pub fn is_generic_token(token: &str) -> bool {
    let norm: String = token
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect();
    norm.len() < 3 || GENERIC_STOPWORDS.contains(&norm.as_str())
}

/// Returns `true` if `path` is a drive root, Windows OS/system/runtime path, user Known Folder root,
/// protected basename, or Altair App Store's own directory.
pub fn is_protected_path(path: &Path) -> bool {
    let norm = normalize_path_str(&path.to_string_lossy());
    if norm.is_empty() {
        return true;
    }

    // Drive roots: `c:`, `c:\`
    let b = norm.as_bytes();
    if (b.len() == 2 && b[1] == b':') || (b.len() == 3 && b[1] == b':' && b[2] == b'\\') {
        return true;
    }

    // Exact critical roots (relative to drive letter so tests work across C:\, D:\, etc.)
    let without_drive =
        if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' {
            &norm[3..]
        } else {
            norm.as_str()
        };

    if matches!(
        without_drive,
        "windows"
            | "windows\\system32"
            | "windows\\syswow64"
            | "windows\\winsxs"
            | "windows\\system32\\drivers"
            | "windows\\system32\\driverstore"
            | "program files"
            | "program files (x86)"
            | "program files\\common files"
            | "program files (x86)\\common files"
            | "program files\\windowsapps"
            | "program files\\microsoft.net"
            | "programdata"
            | "programdata\\package cache"
            | "users"
    ) {
        return true;
    }

    // Protect critical OS/runtime subtrees (never remove anything inside WinSxS/System32/DriverStore/WindowsApps).
    for prefix in [
        "windows\\system32\\",
        "windows\\syswow64\\",
        "windows\\winsxs\\",
        "program files\\windowsapps\\",
        "program files\\microsoft.net\\",
        "program files\\common files\\microsoft shared\\",
        "program files (x86)\\common files\\microsoft shared\\",
    ] {
        if without_drive.starts_with(prefix) {
            return true;
        }
    }

    // Protect `Users\<User>` top-level and standard profile roots (`AppData`, `Desktop`, `Documents`, etc.).
    if let Some(after_users) = without_drive.strip_prefix("users\\") {
        let parts: Vec<&str> = after_users.split('\\').collect();
        if parts.len() == 1 {
            return true;
        }
        if parts.len() == 2
            && matches!(
                parts[1],
                "appdata"
                    | "desktop"
                    | "documents"
                    | "downloads"
                    | "pictures"
                    | "music"
                    | "videos"
                    | "onedrive"
                    | "favorites"
                    | "links"
                    | "contacts"
                    | "saved games"
                    | "searches"
            )
        {
            return true;
        }
        if parts.len() == 3
            && parts[1] == "appdata"
            && matches!(parts[2], "local" | "locallow" | "roaming")
        {
            return true;
        }
    }

    // Protect Altair App Store's own install/config/data/backup/quarantine directories.
    if without_drive.contains("\\altair app store")
        || without_drive.contains("\\com.dc.altair")
        || without_drive.contains("\\altair\\backups\\")
        || without_drive.contains("\\altair\\quarantine\\")
    {
        return true;
    }

    // Check basename denylist (for top-level / direct matches).
    let basename = norm.rsplit('\\').next().unwrap_or_default();
    PROTECTED_DIR_BASENAMES.contains(&basename)
}

/// Returns `true` if deleting `reg_path` would touch a critical Windows root, protected key,
/// or Altair App Store's own registry settings.
pub fn is_protected_registry_key(reg_path: &str) -> bool {
    let norm = normalize_registry_path(reg_path);
    if norm.is_empty() {
        return true;
    }
    if PROTECTED_REGISTRY_ROOTS.contains(&norm.as_str()) {
        return true;
    }
    // Never delete Windows core subtrees directly under HKLM\SOFTWARE\Microsoft\Windows or Policies.
    if norm.starts_with(r"hkey_local_machine\software\microsoft\windows\")
        && !norm.contains(r"\uninstall\")
        && !norm.contains(r"\app paths\")
        && !norm.contains(r"\compatibility assistant\")
        && !norm.contains(r"\appcompatflags\")
    {
        return true;
    }
    if norm.starts_with(r"hkey_local_machine\software\policies\")
        || norm.starts_with(r"hkey_current_user\software\policies\")
    {
        return true;
    }
    // Self-protection.
    if norm.contains(r"\altair app store") || norm.contains(r"\com.dc.altair") {
        return true;
    }
    // Single-component vendor keys that are Windows/OS-reserved.
    let parts: Vec<&str> = norm.split('\\').collect();
    parts.len() == 3 && parts[1] == "software" && PROTECTED_REG_KEY_NAMES.contains(&parts[2])
}

/// Returns `true` if an installed package looks like a shared Windows runtime/driver that warrants
/// an explicit confirmation warning before uninstalling.
pub fn is_shared_runtime_package(name: &str, publisher: &str) -> bool {
    let low = format!(
        "{} {}",
        name.to_ascii_lowercase(),
        publisher.to_ascii_lowercase()
    );
    const RUNTIME_PATTERNS: &[&str] = &[
        "visual c++",
        "vcredist",
        "microsoft .net",
        ".net runtime",
        ".net desktop runtime",
        ".net sdk",
        "windows desktop runtime",
        "directx",
        "webview2",
        "edge webview2",
        "windows sdk",
        "windows app runtime",
        "openal",
        "vulkan runtime",
        "nvidia driver",
        "nvidia graphics driver",
        "amd software",
        "amd chipset",
        "intel graphics",
        "realtek audio",
        "java",
        "openjdk",
        "temurin",
        "python 3",
        "node.js",
    ];
    RUNTIME_PATTERNS.iter().any(|pat| low.contains(pat))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_os_known_folders_runtimes_and_self_paths() {
        for blocked in [
            r"C:\",
            r"C:\Windows",
            r"C:\Windows\System32\drivers",
            r"C:\Program Files",
            r"C:\Program Files (x86)\Common Files",
            r"C:\Program Files\WindowsApps\Foo",
            r"C:\Program Files\Microsoft.NET",
            r"C:\ProgramData\Package Cache",
            r"C:\Users\Alice",
            r"C:\Users\Alice\Documents",
            r"C:\Users\Alice\AppData\Local",
            r"C:\Users\Alice\AppData\Roaming\Microsoft",
            r"C:\Users\Alice\AppData\Local\Altair\Backups\session1",
            r"C:\Users\Alice\AppData\Local\com.dc.altair",
        ] {
            assert!(
                is_protected_path(Path::new(blocked)),
                "should block: {blocked}"
            );
        }

        assert!(!is_protected_path(Path::new(
            r"C:\Users\Alice\AppData\Roaming\AcmeEditor"
        )));
        assert!(!is_protected_path(Path::new(
            r"C:\Program Files\AcmeCorp\AcmeEditor"
        )));
    }

    #[test]
    fn blocks_critical_registry_roots_and_allows_app_keys() {
        assert!(is_protected_registry_key(r"HKLM\SOFTWARE"));
        assert!(is_protected_registry_key(r"HKCU\SOFTWARE\Microsoft"));
        assert!(is_protected_registry_key(
            r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"
        ));
        assert!(is_protected_registry_key(
            r"HKLM\SYSTEM\CurrentControlSet\Services"
        ));
        assert!(is_protected_registry_key(r"HKCU\SOFTWARE\Classes\CLSID"));
        assert!(is_protected_registry_key(
            r"HKLM\SOFTWARE\Policies\Microsoft"
        ));
        assert!(is_protected_registry_key(r"HKCU\SOFTWARE\com.dc.altair"));

        assert!(!is_protected_registry_key(
            r"HKCU\SOFTWARE\AcmeCorp\AcmeEditor"
        ));
        assert!(!is_protected_registry_key(
            r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\AcmeEditor"
        ));
    }

    #[test]
    fn detects_generic_stopwords_and_shared_runtimes() {
        assert!(is_generic_token("App"));
        assert!(is_generic_token("Tools"));
        assert!(is_generic_token("ab"));
        assert!(!is_generic_token("Obsidian"));
        assert!(is_shared_runtime_package(
            "Microsoft Visual C++ 2015-2022 Redistributable (x64)",
            "Microsoft Corporation"
        ));
        assert!(is_shared_runtime_package(
            "Microsoft Edge WebView2 Runtime",
            "Microsoft"
        ));
        assert!(!is_shared_runtime_package("VLC Media Player", "VideoLAN"));
    }
}
