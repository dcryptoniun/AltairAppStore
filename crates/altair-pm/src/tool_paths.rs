use altair_core::ToolCustomPaths;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

/// Canonical package manager / runtime dependency identifiers resolved by Altair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolId {
    Winget,
    PowerShell7,
    Scoop,
    Chocolatey,
    Git,
    Node,
    Npm,
    Pipx,
    Uv,
    DotNet,
    Cargo,
    Bun,
    Pip,
    Vcpkg,
}

static CUSTOM_TOOL_PATHS: OnceLock<RwLock<ToolCustomPaths>> = OnceLock::new();

fn custom_store() -> &'static RwLock<ToolCustomPaths> {
    CUSTOM_TOOL_PATHS.get_or_init(|| RwLock::new(ToolCustomPaths::default()))
}

/// Updates process-wide custom executable overrides configured in `Settings`.
pub fn set_tool_custom_paths(paths: ToolCustomPaths) {
    if let Ok(mut guard) = custom_store().write() {
        *guard = paths;
    }
}

/// Returns the currently active custom executable overrides.
pub fn get_tool_custom_paths() -> ToolCustomPaths {
    custom_store().read().map(|g| g.clone()).unwrap_or_default()
}

/// Expands `%VAR%` placeholders using a case-insensitive environment map.
pub fn expand_env_vars_with_map(raw: &str, vars: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        let Some(end) = after_start.find('%') else {
            out.push('%');
            out.push_str(after_start);
            return out;
        };
        let key = &after_start[..end];
        if key.is_empty() {
            out.push_str("%%");
        } else if let Some(val) = vars.get(&key.to_ascii_uppercase()) {
            out.push_str(val);
        } else {
            out.push('%');
            out.push_str(key);
            out.push('%');
        }
        rest = &after_start[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(windows)]
fn read_reg_env_string(key: &winreg::RegKey, name: &str) -> Option<String> {
    let Ok(raw) = key.get_raw_value(name) else {
        return None;
    };
    if raw.bytes.len() >= 2 && raw.bytes.len().is_multiple_of(2) {
        let words: Vec<u16> = raw
            .bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .take_while(|&ch| ch != 0)
            .collect();
        let s = String::from_utf16_lossy(&words).trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    key.get_value::<String, _>(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Captures a fresh environment map combining current process env with Windows Registry
/// `HKLM` and `HKCU` Environment keys so tools installed after sign-in are immediately visible.
pub fn read_fresh_windows_env() -> HashMap<String, String> {
    let mut map: HashMap<String, String> = HashMap::new();
    for (k, v) in std::env::vars() {
        map.insert(k.to_ascii_uppercase(), v);
    }

    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

        let mut path_segments: Vec<String> = Vec::new();
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(sys_env) = hklm.open_subkey_with_flags(
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            KEY_READ,
        ) {
            if let Some(p) = read_reg_env_string(&sys_env, "Path") {
                path_segments.push(p);
            }
            for var in [
                "ChocolateyInstall",
                "SCOOP_GLOBAL",
                "ProgramFiles",
                "ProgramW6432",
            ] {
                if let Some(v) = read_reg_env_string(&sys_env, var) {
                    map.insert(var.to_ascii_uppercase(), v);
                }
            }
        }

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(user_env) = hkcu.open_subkey_with_flags("Environment", KEY_READ) {
            if let Some(p) = read_reg_env_string(&user_env, "Path") {
                path_segments.push(p);
            }
            if let Some(v) = read_reg_env_string(&user_env, "SCOOP") {
                map.insert("SCOOP".to_string(), v);
            }
            for var in ["SCOOP_GLOBAL", "ChocolateyInstall"] {
                let key = var.to_ascii_uppercase();
                if !map.contains_key(&key)
                    && let Some(v) = read_reg_env_string(&user_env, var)
                {
                    map.insert(key, v);
                }
            }
        }

        if let Some(proc_path) = map.get("PATH").cloned() {
            path_segments.push(proc_path);
        }

        let joined_raw = path_segments.join(";");
        let expanded_path = expand_env_vars_with_map(&joined_raw, &map);
        map.insert("PATH".to_string(), expanded_path);

        let mut keys: Vec<String> = map.keys().cloned().collect();
        keys.sort();
        for _pass in 0..2 {
            for k in &keys {
                if k == "PATH" {
                    continue;
                }
                if let Some(v) = map.get(k).cloned() {
                    map.insert(k.clone(), expand_env_vars_with_map(&v, &map));
                }
            }
        }
    }

    map
}

fn candidate_exists(path: &Path) -> bool {
    // Use `symlink_metadata` because WindowsApps UWP AppExecutionAliases (e.g. winget.exe) are
    // zero-byte reparse points where `Path::is_file()` can return false depending on permissions.
    std::fs::symlink_metadata(path).is_ok()
}

fn push_unique(out: &mut Vec<PathBuf>, seen: &mut HashSet<String>, path: PathBuf) {
    if !candidate_exists(&path) {
        return;
    }
    let key = path.to_string_lossy().to_ascii_lowercase();
    if seen.insert(key) {
        out.push(path);
    }
}

/// Returns candidate Scoop root directories (`SCOOP`, `%USERPROFILE%\scoop`, `SCOOP_GLOBAL`, `C:\ProgramData\scoop`).
pub fn resolve_scoop_roots(
    custom_scoop_path: Option<&str>,
    env: &HashMap<String, String>,
) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    let mut push_root = |p: PathBuf| {
        if p.exists() {
            let key = p.to_string_lossy().to_ascii_lowercase();
            if seen.insert(key) {
                roots.push(p);
            }
        }
    };

    if let Some(custom) = custom_scoop_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(expand_env_vars_with_map(custom, env));
        // Support pointing either at `<root>`, `<root>\shims\scoop.cmd`, or `<root>\apps\scoop\current\bin\scoop.ps1`
        if p.is_dir() {
            push_root(p);
        } else if let Some(parent) = p.parent() {
            if parent
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("shims"))
                && let Some(root) = parent.parent()
            {
                push_root(root.to_path_buf());
            } else if let Some(scoop_app_root) = p
                .ancestors()
                .find(|a| {
                    a.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.eq_ignore_ascii_case("apps"))
                })
                .and_then(|a| a.parent())
            {
                push_root(scoop_app_root.to_path_buf());
            }
        }
    }

    for var in ["SCOOP", "SCOOP_GLOBAL"] {
        if let Some(val) = env
            .get(var)
            .map(String::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            push_root(PathBuf::from(expand_env_vars_with_map(val, env)));
        }
    }
    if let Some(profile) = env.get("USERPROFILE").filter(|s| !s.trim().is_empty()) {
        push_root(PathBuf::from(profile).join("scoop"));
    }
    push_root(PathBuf::from(r"C:\ProgramData\scoop"));
    for drive in crate::drive_scanner::list_available_drives() {
        if !drive.is_removable {
            let cand = drive.root_path.join("scoop");
            if cand.join("apps").is_dir() {
                push_root(cand);
            }
        }
    }

    roots
}

/// Resolves ordered candidate executable/script paths for `tool` checking:
/// 1. Explicit custom override path (if configured)
/// 2. Fresh Registry/process `PATH` entries
/// 3. Well-known Windows installation paths (`WindowsApps`, `ProgramData\chocolatey`, `Scoop`, `Git`, `PowerShell\7`).
pub fn resolve_tool_candidates(
    tool: ToolId,
    custom: &ToolCustomPaths,
    env: &HashMap<String, String>,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    let override_str = match tool {
        ToolId::Winget => custom.winget.as_deref(),
        ToolId::PowerShell7 => custom.pwsh7.as_deref(),
        ToolId::Scoop => custom.scoop.as_deref(),
        ToolId::Chocolatey => custom.chocolatey.as_deref(),
        ToolId::Git => custom.git.as_deref(),
        ToolId::Node => custom.node.as_deref(),
        ToolId::Npm => custom.npm.as_deref(),
        ToolId::Pipx => custom.pipx.as_deref(),
        ToolId::Uv => custom.uv.as_deref(),
        ToolId::DotNet => custom.dotnet.as_deref(),
        ToolId::Cargo => custom.cargo.as_deref(),
        ToolId::Bun => custom.bun.as_deref(),
        ToolId::Pip => custom.pip.as_deref(),
        ToolId::Vcpkg => custom.vcpkg.as_deref(),
    };
    if let Some(raw) = override_str.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(expand_env_vars_with_map(raw, env));
        if tool == ToolId::Scoop && p.is_dir() {
            push_unique(
                &mut out,
                &mut seen,
                p.join("apps")
                    .join("scoop")
                    .join("current")
                    .join("bin")
                    .join("scoop.ps1"),
            );
            push_unique(&mut out, &mut seen, p.join("shims").join("scoop.cmd"));
        } else {
            push_unique(&mut out, &mut seen, p);
        }
    }

    let path_names: &[&str] = match tool {
        ToolId::Winget => &["winget.exe"],
        ToolId::PowerShell7 => &["pwsh.exe"],
        ToolId::Scoop => &["scoop.ps1", "scoop.cmd", "scoop.exe"],
        ToolId::Chocolatey => &["choco.exe"],
        ToolId::Git => &["git.exe"],
        ToolId::Node => &["node.exe"],
        ToolId::Npm => &["npm.cmd", "npm.exe"],
        ToolId::Pipx => &["pipx.exe"],
        ToolId::Uv => &["uv.exe"],
        ToolId::DotNet => &["dotnet.exe"],
        ToolId::Cargo => &["cargo.exe"],
        ToolId::Bun => &["bun.exe"],
        ToolId::Pip => &["pip.exe", "pip3.exe"],
        ToolId::Vcpkg => &["vcpkg.exe"],
    };

    if let Some(path_env) = env.get("PATH") {
        for dir_raw in path_env.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let clean_dir = dir_raw.trim_matches('"');
            let dir = Path::new(clean_dir);
            for exe in path_names {
                push_unique(&mut out, &mut seen, dir.join(exe));
            }
        }
    }

    match tool {
        ToolId::Winget => {
            if let Some(local) = env.get("LOCALAPPDATA") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(local)
                        .join("Microsoft")
                        .join("WindowsApps")
                        .join("winget.exe"),
                );
            }
            if let Some(pf) = env.get("PROGRAMFILES") {
                let win_apps = PathBuf::from(pf).join("WindowsApps");
                if let Ok(entries) = std::fs::read_dir(&win_apps) {
                    let mut app_dirs: Vec<PathBuf> = entries
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| {
                            p.file_name()
                                .and_then(|n| n.to_str())
                                .is_some_and(|n| n.starts_with("Microsoft.DesktopAppInstaller_"))
                        })
                        .collect();
                    app_dirs.sort();
                    app_dirs.reverse();
                    for dir in app_dirs {
                        push_unique(&mut out, &mut seen, dir.join("winget.exe"));
                    }
                }
            }
        }
        ToolId::PowerShell7 => {
            for var in ["PROGRAMFILES", "PROGRAMW6432"] {
                if let Some(pf) = env.get(var) {
                    let base = PathBuf::from(pf).join("PowerShell");
                    push_unique(&mut out, &mut seen, base.join("7").join("pwsh.exe"));
                    push_unique(&mut out, &mut seen, base.join("7-preview").join("pwsh.exe"));
                }
            }
            if let Some(local) = env.get("LOCALAPPDATA") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(local)
                        .join("Microsoft")
                        .join("WindowsApps")
                        .join("pwsh.exe"),
                );
            }
            for root in resolve_scoop_roots(custom.scoop.as_deref(), env) {
                push_unique(
                    &mut out,
                    &mut seen,
                    root.join("apps")
                        .join("pwsh")
                        .join("current")
                        .join("pwsh.exe"),
                );
                push_unique(&mut out, &mut seen, root.join("shims").join("pwsh.exe"));
            }
        }
        ToolId::Scoop => {
            for root in resolve_scoop_roots(custom.scoop.as_deref(), env) {
                push_unique(
                    &mut out,
                    &mut seen,
                    root.join("apps")
                        .join("scoop")
                        .join("current")
                        .join("bin")
                        .join("scoop.ps1"),
                );
                push_unique(&mut out, &mut seen, root.join("shims").join("scoop.cmd"));
            }
        }
        ToolId::Chocolatey => {
            if let Some(choco_install) = env.get("CHOCOLATEYINSTALL") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(choco_install).join("bin").join("choco.exe"),
                );
            }
            push_unique(
                &mut out,
                &mut seen,
                PathBuf::from(r"C:\ProgramData\chocolatey\bin\choco.exe"),
            );
            if let Some(pf) = env.get("PROGRAMFILES") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(pf)
                        .join("Chocolatey")
                        .join("bin")
                        .join("choco.exe"),
                );
            }
        }
        ToolId::Git => {
            for var in ["PROGRAMFILES", "PROGRAMW6432", "PROGRAMFILES(X86)"] {
                if let Some(pf) = env.get(var) {
                    push_unique(
                        &mut out,
                        &mut seen,
                        PathBuf::from(pf).join("Git").join("cmd").join("git.exe"),
                    );
                    push_unique(
                        &mut out,
                        &mut seen,
                        PathBuf::from(pf).join("Git").join("bin").join("git.exe"),
                    );
                }
            }
            if let Some(local) = env.get("LOCALAPPDATA") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(local)
                        .join("Programs")
                        .join("Git")
                        .join("cmd")
                        .join("git.exe"),
                );
            }
            for root in resolve_scoop_roots(custom.scoop.as_deref(), env) {
                push_unique(
                    &mut out,
                    &mut seen,
                    root.join("apps")
                        .join("git")
                        .join("current")
                        .join("cmd")
                        .join("git.exe"),
                );
                push_unique(&mut out, &mut seen, root.join("shims").join("git.exe"));
            }
        }
        ToolId::Node | ToolId::Npm => {
            let exe = if tool == ToolId::Node {
                "node.exe"
            } else {
                "npm.cmd"
            };
            for var in ["PROGRAMFILES", "PROGRAMW6432", "PROGRAMFILES(X86)"] {
                if let Some(pf) = env.get(var) {
                    push_unique(
                        &mut out,
                        &mut seen,
                        PathBuf::from(pf).join("nodejs").join(exe),
                    );
                }
            }
            if let Some(nvm_sym) = env.get("NVM_SYMLINK") {
                push_unique(&mut out, &mut seen, PathBuf::from(nvm_sym).join(exe));
            }
            if let Some(local) = env.get("LOCALAPPDATA") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(local).join("Volta").join("bin").join(exe),
                );
            }
            for root in resolve_scoop_roots(custom.scoop.as_deref(), env) {
                push_unique(
                    &mut out,
                    &mut seen,
                    root.join("apps").join("nodejs").join("current").join(exe),
                );
                push_unique(
                    &mut out,
                    &mut seen,
                    root.join("apps")
                        .join("nodejs-lts")
                        .join("current")
                        .join(exe),
                );
                push_unique(&mut out, &mut seen, root.join("shims").join(exe));
            }
        }
        ToolId::Pipx | ToolId::Uv => {
            let exe = if tool == ToolId::Pipx {
                "pipx.exe"
            } else {
                "uv.exe"
            };
            if let Some(profile) = env.get("USERPROFILE") {
                let p = PathBuf::from(profile);
                push_unique(&mut out, &mut seen, p.join(".local").join("bin").join(exe));
                push_unique(&mut out, &mut seen, p.join(".cargo").join("bin").join(exe));
            }
            if let Some(local) = env.get("LOCALAPPDATA") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(local).join("Programs").join("uv").join(exe),
                );
            }
            for root in resolve_scoop_roots(custom.scoop.as_deref(), env) {
                push_unique(&mut out, &mut seen, root.join("shims").join(exe));
            }
        }
        ToolId::DotNet => {
            for var in ["PROGRAMFILES", "PROGRAMW6432", "PROGRAMFILES(X86)"] {
                if let Some(pf) = env.get(var) {
                    push_unique(
                        &mut out,
                        &mut seen,
                        PathBuf::from(pf).join("dotnet").join("dotnet.exe"),
                    );
                }
            }
            if let Some(profile) = env.get("USERPROFILE") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(profile).join(".dotnet").join("dotnet.exe"),
                );
            }
        }
        ToolId::Cargo => {
            if let Some(ch) = env
                .get("CARGO_HOME")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(ch).join("bin").join("cargo.exe"),
                );
            }
            if let Some(profile) = env.get("USERPROFILE") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(profile)
                        .join(".cargo")
                        .join("bin")
                        .join("cargo.exe"),
                );
            }
            for root in resolve_scoop_roots(custom.scoop.as_deref(), env) {
                push_unique(&mut out, &mut seen, root.join("shims").join("cargo.exe"));
            }
        }
        ToolId::Bun => {
            if let Some(bh) = env
                .get("BUN_INSTALL")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(bh).join("bin").join("bun.exe"),
                );
            }
            if let Some(profile) = env.get("USERPROFILE") {
                push_unique(
                    &mut out,
                    &mut seen,
                    PathBuf::from(profile)
                        .join(".bun")
                        .join("bin")
                        .join("bun.exe"),
                );
            }
            for root in resolve_scoop_roots(custom.scoop.as_deref(), env) {
                push_unique(&mut out, &mut seen, root.join("shims").join("bun.exe"));
            }
        }
        ToolId::Pip => {
            if let Some(local) = env.get("LOCALAPPDATA") {
                let py_root = PathBuf::from(local).join("Programs").join("Python");
                if let Ok(entries) = std::fs::read_dir(&py_root) {
                    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
                    dirs.sort();
                    dirs.reverse();
                    for d in dirs {
                        push_unique(&mut out, &mut seen, d.join("Scripts").join("pip.exe"));
                    }
                }
            }
            for root in resolve_scoop_roots(custom.scoop.as_deref(), env) {
                push_unique(&mut out, &mut seen, root.join("shims").join("pip.exe"));
            }
        }
        ToolId::Vcpkg => {
            if let Some(vr) = env
                .get("VCPKG_ROOT")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                push_unique(&mut out, &mut seen, PathBuf::from(vr).join("vcpkg.exe"));
            }
            push_unique(&mut out, &mut seen, PathBuf::from(r"C:\vcpkg\vcpkg.exe"));
            for root in resolve_scoop_roots(custom.scoop.as_deref(), env) {
                push_unique(&mut out, &mut seen, root.join("shims").join("vcpkg.exe"));
            }
        }
    }

    out
}

/// Resolves `(node.exe, npm-cli.js)` so Altair can invoke `npm` directly without `cmd /C`.
pub fn resolve_npm_node_and_cli(
    custom: &ToolCustomPaths,
    env: &HashMap<String, String>,
) -> Option<(PathBuf, PathBuf)> {
    let npm_candidates = resolve_tool_candidates(ToolId::Npm, custom, env);
    let node_candidates = resolve_tool_candidates(ToolId::Node, custom, env);
    for npm_path in &npm_candidates {
        let Some(npm_dir) = npm_path.parent() else {
            continue;
        };
        let cli_js = npm_dir
            .join("node_modules")
            .join("npm")
            .join("bin")
            .join("npm-cli.js");
        if cli_js.is_file() {
            let local_node = npm_dir.join("node.exe");
            if local_node.is_file() {
                return Some((local_node, cli_js));
            }
            if let Some(node_exe) = node_candidates.first() {
                return Some((node_exe.clone(), cli_js));
            }
        }
    }
    None
}

/// Resolves the best WinGet executable string (`winget` fallback if not explicitly found).
pub fn resolve_winget_program() -> String {
    let custom = get_tool_custom_paths();
    let env = read_fresh_windows_env();
    resolve_tool_candidates(ToolId::Winget, &custom, &env)
        .into_iter()
        .next()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "winget".to_string())
}

/// Resolves the active Windows user display locale BCP-47 tag (`HKCU\Control Panel\International\LocaleName`).
#[cfg(windows)]
pub fn system_locale_tag() -> Option<String> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey_with_flags(r"Control Panel\International", KEY_READ)
        .ok()?;
    key.get_value::<String, _>("LocaleName")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(not(windows))]
pub fn system_locale_tag() -> Option<String> {
    None
}

/// Resolves the best Chocolatey executable string (`choco` fallback if not explicitly found).
pub fn resolve_choco_program() -> String {
    let custom = get_tool_custom_paths();
    let env = read_fresh_windows_env();
    resolve_tool_candidates(ToolId::Chocolatey, &custom, &env)
        .into_iter()
        .next()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "choco".to_string())
}

/// Resolves trusted system-installed `choco.exe` for privileged/elevated execution,
/// ignoring user-writable `HKCU` overrides and checking protected system paths first.
pub fn resolve_elevated_choco_program() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();
    let env = read_fresh_windows_env();
    push_unique(
        &mut candidates,
        &mut seen,
        PathBuf::from(r"C:\ProgramData\chocolatey\bin\choco.exe"),
    );
    if let Some(pf) = env.get("PROGRAMFILES") {
        push_unique(
            &mut candidates,
            &mut seen,
            PathBuf::from(pf)
                .join("Chocolatey")
                .join("bin")
                .join("choco.exe"),
        );
    }
    if let Some(choco_install) = env.get("CHOCOLATEYINSTALL") {
        let p = PathBuf::from(choco_install).join("bin").join("choco.exe");
        let low = p.to_string_lossy().to_ascii_lowercase();
        if low.starts_with(r"c:\programdata\") || low.starts_with(r"c:\program files\") {
            push_unique(&mut candidates, &mut seen, p);
        }
    }
    candidates.into_iter().next()
}

/// Resolves trusted `winget.exe` for privileged/elevated execution, checking `WindowsApps`
/// before `PATH` and ignoring user-supplied custom overrides.
pub fn resolve_elevated_winget_program() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();
    let env = read_fresh_windows_env();
    if let Some(pf) = env.get("PROGRAMFILES") {
        let win_apps = PathBuf::from(pf).join("WindowsApps");
        if let Ok(entries) = std::fs::read_dir(&win_apps) {
            let mut app_dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("Microsoft.DesktopAppInstaller_"))
                })
                .collect();
            app_dirs.sort();
            app_dirs.reverse();
            for dir in app_dirs {
                push_unique(&mut candidates, &mut seen, dir.join("winget.exe"));
            }
        }
    }
    if let Some(local) = env.get("LOCALAPPDATA") {
        push_unique(
            &mut candidates,
            &mut seen,
            PathBuf::from(local)
                .join("Microsoft")
                .join("WindowsApps")
                .join("winget.exe"),
        );
    }
    candidates.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_env_vars_case_insensitively() {
        let mut env = HashMap::new();
        env.insert(
            "CHOCOLATEYINSTALL".to_string(),
            r"C:\ProgramData\chocolatey".to_string(),
        );
        env.insert(
            "LOCALAPPDATA".to_string(),
            r"C:\Users\Alex\AppData\Local".to_string(),
        );
        assert_eq!(
            expand_env_vars_with_map(
                r"%ChocolateyInstall%\bin;%localappdata%\Microsoft\WindowsApps",
                &env
            ),
            r"C:\ProgramData\chocolatey\bin;C:\Users\Alex\AppData\Local\Microsoft\WindowsApps"
        );
    }

    #[test]
    fn custom_override_takes_priority_in_tool_candidates() {
        let tmp = std::env::temp_dir().join(format!("altair_tool_override_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let fake_choco = tmp.join("choco.exe");
        std::fs::write(&fake_choco, b"").unwrap();

        let custom = ToolCustomPaths {
            chocolatey: Some(fake_choco.to_string_lossy().into_owned()),
            ..Default::default()
        };
        let env = HashMap::new();
        let candidates = resolve_tool_candidates(ToolId::Chocolatey, &custom, &env);
        assert_eq!(candidates.first(), Some(&fake_choco));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
