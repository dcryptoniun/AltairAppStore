use crate::process::{CREATE_NO_WINDOW, run_streaming_checked, strip_ansi_escapes};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use crate::providers::python_tools::validate_python_tool_name;
use crate::tool_paths::{
    ToolId, get_tool_custom_paths, read_fresh_windows_env, resolve_tool_candidates,
};
use altair_core::{
    InstallScope, InstalledApp, PackageSourceKind, VersionComparison, compare_versions_clean,
};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::mpsc;

const PIP_QUERY_TIMEOUT: Duration = Duration::from_secs(30);
const VCPKG_QUERY_TIMEOUT: Duration = Duration::from_secs(30);
const OP_TIMEOUT: Duration = Duration::from_secs(480);

/// Validates a classic vcpkg port target (`zlib` or `zlib:x64-windows`).
pub fn validate_vcpkg_port_id(raw: &str) -> Result<String, ProviderError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 96
        || trimmed.starts_with('-')
        || trimmed.contains("..")
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid vcpkg package identifier '{trimmed}'"
        )));
    }
    if let Some((port, triplet)) = trimmed.split_once(':') {
        let valid_part = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        };
        if !valid_part(port) || !valid_part(triplet) {
            return Err(ProviderError::InvalidInput(format!(
                "Invalid vcpkg port:triplet '{trimmed}'"
            )));
        }
    } else if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid vcpkg port '{trimmed}'"
        )));
    }
    Ok(trimmed.to_string())
}

fn resolve_pip_exe() -> Option<PathBuf> {
    let custom = get_tool_custom_paths();
    let env = read_fresh_windows_env();
    resolve_tool_candidates(ToolId::Pip, &custom, &env)
        .into_iter()
        .find(|p| p.is_file())
}

fn resolve_vcpkg_exe() -> Option<PathBuf> {
    let custom = get_tool_custom_paths();
    let env = read_fresh_windows_env();
    resolve_tool_candidates(ToolId::Vcpkg, &custom, &env)
        .into_iter()
        .find(|p| p.is_file())
}

#[derive(Debug, Deserialize)]
struct PipListRow {
    name: String,
    version: String,
    #[serde(default)]
    latest_version: Option<String>,
}

/// Parses JSON from `pip list --format=json`.
pub fn parse_pip_list_json(raw: &str) -> Result<Vec<InstalledApp>> {
    let rows: Vec<PipListRow> = serde_json::from_str(raw).context("Invalid pip list JSON")?;
    let mut apps: Vec<InstalledApp> = rows
        .into_iter()
        .filter(|r| !r.name.trim().is_empty())
        .map(|r| InstalledApp {
            id: r.name.clone(),
            name: r.name,
            publisher: "PyPI (Global pip)".to_string(),
            installed_version: r.version,
            available_version: None,
            source: PackageSourceKind::Pip,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: None,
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
        })
        .collect();
    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    Ok(apps)
}

/// Parses JSON from `pip list --outdated --format=json`.
pub fn parse_pip_outdated_json(raw: &str) -> Result<Vec<PackageUpdateInfo>> {
    let rows: Vec<PipListRow> =
        serde_json::from_str(raw).context("Invalid pip list --outdated JSON")?;
    let mut updates = Vec::new();
    for r in rows {
        let Some(latest) = r
            .latest_version
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if compare_versions_clean(&r.version, &latest) == VersionComparison::Newer {
            updates.push(PackageUpdateInfo {
                package_id: r.name.clone(),
                name: r.name,
                current_version: r.version,
                available_version: latest,
                source: PackageSourceKind::Pip,
            });
        }
    }
    updates.sort_by_key(|u| u.name.to_ascii_lowercase());
    Ok(updates)
}

/// Opt-in Advanced Global `pip` provider (`pip list --outdated --format=json`).
#[derive(Debug, Default, Clone)]
pub struct PipProvider;

impl PipProvider {
    pub fn new() -> Self {
        Self
    }
}

impl PackageProvider for PipProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Pip
    }

    fn requires_elevation(&self, _package_id: &str, _scope: Option<InstallScope>) -> bool {
        false
    }

    async fn is_available(&self) -> bool {
        resolve_pip_exe().is_some()
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let exe = resolve_pip_exe().ok_or_else(|| ProviderError::Unavailable("pip".into()))?;
        let mut cmd = Command::new(&exe);
        cmd.args(["list", "--format=json"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = tokio::time::timeout(PIP_QUERY_TIMEOUT, cmd.output())
            .await
            .map_err(|_| ProviderError::CommandFailed {
                program: "pip".into(),
                code: None,
                summary: "pip list timed out".into(),
                detail: String::new(),
            })?
            .context("Failed to execute pip list")?;
        if !out.status.success() {
            return Err(ProviderError::CommandFailed {
                program: "pip".into(),
                code: out.status.code(),
                summary: "pip list failed".into(),
                detail: String::from_utf8_lossy(&out.stderr).into_owned(),
            }
            .into());
        }
        parse_pip_list_json(&String::from_utf8_lossy(&out.stdout))
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let exe = resolve_pip_exe().ok_or_else(|| ProviderError::Unavailable("pip".into()))?;
        let mut cmd = Command::new(&exe);
        cmd.args(["list", "--outdated", "--format=json"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = tokio::time::timeout(PIP_QUERY_TIMEOUT, cmd.output())
            .await
            .map_err(|_| ProviderError::CommandFailed {
                program: "pip".into(),
                code: None,
                summary: "pip list --outdated timed out".into(),
                detail: String::new(),
            })?
            .context("Failed to check outdated pip packages")?;
        if !out.status.success() {
            return Err(ProviderError::CommandFailed {
                program: "pip".into(),
                code: out.status.code(),
                summary: "pip list --outdated failed".into(),
                detail: String::from_utf8_lossy(&out.stderr).into_owned(),
            }
            .into());
        }
        parse_pip_outdated_json(&String::from_utf8_lossy(&out.stdout))
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_python_tool_name(&req.package_id)?;
        let exe = resolve_pip_exe().ok_or_else(|| ProviderError::Unavailable("pip".into()))?;
        let spec = match req
            .version
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            Some(ver) => format!("{pkg}=={ver}"),
            None => pkg,
        };
        let args = vec!["install".to_string(), spec];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(&exe, &args, path_env.as_deref(), "pip", &tx, OP_TIMEOUT).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_python_tool_name(package_id)?;
        let exe = resolve_pip_exe().ok_or_else(|| ProviderError::Unavailable("pip".into()))?;
        let args = vec!["install".to_string(), "--upgrade".to_string(), pkg];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(&exe, &args, path_env.as_deref(), "pip", &tx, OP_TIMEOUT).await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_python_tool_name(package_id)?;
        let exe = resolve_pip_exe().ok_or_else(|| ProviderError::Unavailable("pip".into()))?;
        let args = vec!["uninstall".to_string(), "-y".to_string(), pkg];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(&exe, &args, path_env.as_deref(), "pip", &tx, OP_TIMEOUT).await
    }
}

/// Search hit returned by `vcpkg search <query> --x-json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcpkgPortHit {
    pub id: String,
    pub version: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
struct VcpkgListEntry {
    package_name: String,
    triplet: Option<String>,
    version: String,
}

#[derive(Debug, Deserialize)]
struct VcpkgSearchEntry {
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    description: serde_json::Value,
}

/// Parses `vcpkg list --x-json` output (`{"zlib:x64-windows": {"package_name":"zlib","triplet":"x64-windows","version":"1.3.1"}}`).
pub fn parse_vcpkg_list_json(raw: &str) -> Result<Vec<InstalledApp>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return Ok(Vec::new());
    }
    let map: HashMap<String, VcpkgListEntry> =
        serde_json::from_str(trimmed).context("Invalid vcpkg list --x-json output")?;
    let mut apps: Vec<InstalledApp> = map
        .into_iter()
        .map(|(full_key, entry)| {
            let display_name = if let Some(t) = entry.triplet.as_deref().filter(|t| !t.is_empty()) {
                format!("{} ({t})", entry.package_name)
            } else {
                entry.package_name
            };
            InstalledApp {
                id: full_key,
                name: display_name,
                publisher: "Microsoft vcpkg".to_string(),
                installed_version: entry.version,
                available_version: None,
                source: PackageSourceKind::Vcpkg,
                update_source: None,
                winget_id: None,
                catalog_slug: None,
                install_location: read_fresh_windows_env()
                    .get("VCPKG_ROOT")
                    .map(|s| s.trim().to_string()),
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
            }
        })
        .collect();
    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    Ok(apps)
}

/// Parses dry-run `vcpkg upgrade` lines (` * zlib:x64-windows -> 1.3.1#1`).
pub fn parse_vcpkg_upgrade_plan(raw: &str, installed: &[InstalledApp]) -> Vec<PackageUpdateInfo> {
    let clean = strip_ansi_escapes(raw);
    let inst_map: HashMap<String, &InstalledApp> = installed
        .iter()
        .map(|a| (a.id.to_ascii_lowercase(), a))
        .collect();
    let mut updates = Vec::new();
    for line in clean.lines() {
        let trimmed = line.trim().trim_start_matches('*').trim();
        let Some((id_part, new_ver_raw)) = trimmed.split_once("->") else {
            continue;
        };
        let pkg_id = id_part.trim();
        let new_ver = new_ver_raw.trim();
        if pkg_id.is_empty() || new_ver.is_empty() {
            continue;
        }
        let cur = inst_map
            .get(&pkg_id.to_ascii_lowercase())
            .map(|a| a.installed_version.clone())
            .unwrap_or_default();
        if cur != new_ver {
            updates.push(PackageUpdateInfo {
                package_id: pkg_id.to_string(),
                name: inst_map
                    .get(&pkg_id.to_ascii_lowercase())
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| pkg_id.to_string()),
                current_version: cur,
                available_version: new_ver.to_string(),
                source: PackageSourceKind::Vcpkg,
            });
        }
    }
    updates
}

/// Classic-mode Microsoft `vcpkg` C/C++ port provider (`VCPKG_ROOT` / custom exe override).
#[derive(Debug, Default, Clone)]
pub struct VcpkgProvider;

impl VcpkgProvider {
    pub fn new() -> Self {
        Self
    }

    pub async fn search_ports(&self, query: &str) -> Result<Vec<VcpkgPortHit>> {
        let clean: String = query
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .collect();
        if clean.len() < 2 {
            return Ok(Vec::new());
        }
        let exe = resolve_vcpkg_exe().ok_or_else(|| ProviderError::Unavailable("vcpkg".into()))?;
        let mut cmd = Command::new(&exe);
        cmd.args(["search", &clean, "--x-json"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = tokio::time::timeout(VCPKG_QUERY_TIMEOUT, cmd.output())
            .await
            .map_err(|_| ProviderError::CommandFailed {
                program: "vcpkg".into(),
                code: None,
                summary: "vcpkg search timed out".into(),
                detail: String::new(),
            })?
            .context("Failed to execute vcpkg search")?;
        if !out.status.success() {
            return Ok(Vec::new());
        }
        let map: HashMap<String, VcpkgSearchEntry> =
            serde_json::from_slice(&out.stdout).unwrap_or_default();
        let mut hits: Vec<VcpkgPortHit> = map
            .into_iter()
            .take(25)
            .map(|(id, e)| {
                let desc = match e.description {
                    serde_json::Value::String(s) => s,
                    serde_json::Value::Array(arr) => arr
                        .iter()
                        .filter_map(|v| v.as_str())
                        .collect::<Vec<_>>()
                        .join(" "),
                    _ => String::new(),
                };
                VcpkgPortHit {
                    id,
                    version: e.version.unwrap_or_default(),
                    description: desc.trim().to_string(),
                }
            })
            .collect();
        hits.sort_by_key(|h| h.id.to_ascii_lowercase());
        Ok(hits)
    }
}

impl PackageProvider for VcpkgProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Vcpkg
    }

    fn requires_elevation(&self, _package_id: &str, _scope: Option<InstallScope>) -> bool {
        false
    }

    async fn is_available(&self) -> bool {
        resolve_vcpkg_exe().is_some()
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let exe = resolve_vcpkg_exe().ok_or_else(|| ProviderError::Unavailable("vcpkg".into()))?;
        let mut cmd = Command::new(&exe);
        cmd.args(["list", "--x-json"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = tokio::time::timeout(VCPKG_QUERY_TIMEOUT, cmd.output())
            .await
            .map_err(|_| ProviderError::CommandFailed {
                program: "vcpkg".into(),
                code: None,
                summary: "vcpkg list timed out".into(),
                detail: String::new(),
            })?
            .context("Failed to run vcpkg list --x-json")?;
        if !out.status.success() {
            return Err(ProviderError::CommandFailed {
                program: "vcpkg".into(),
                code: out.status.code(),
                summary: "vcpkg list failed (classic mode root required)".into(),
                detail: String::from_utf8_lossy(&out.stderr).into_owned(),
            }
            .into());
        }
        parse_vcpkg_list_json(&String::from_utf8_lossy(&out.stdout))
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let installed = self.list_installed().await?;
        if installed.is_empty() {
            return Ok(Vec::new());
        }
        let exe = resolve_vcpkg_exe().ok_or_else(|| ProviderError::Unavailable("vcpkg".into()))?;
        let mut cmd = Command::new(&exe);
        cmd.args(["upgrade"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = tokio::time::timeout(VCPKG_QUERY_TIMEOUT, cmd.output())
            .await
            .map_err(|_| ProviderError::CommandFailed {
                program: "vcpkg".into(),
                code: None,
                summary: "vcpkg upgrade dry-run timed out".into(),
                detail: String::new(),
            })?;
        match out {
            Ok(o) => Ok(parse_vcpkg_upgrade_plan(
                &String::from_utf8_lossy(&o.stdout),
                &installed,
            )),
            Err(_) => Ok(Vec::new()),
        }
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let port = validate_vcpkg_port_id(&req.package_id)?;
        let exe = resolve_vcpkg_exe().ok_or_else(|| ProviderError::Unavailable("vcpkg".into()))?;
        let args = vec!["install".to_string(), port];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(&exe, &args, path_env.as_deref(), "vcpkg", &tx, OP_TIMEOUT).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let port = validate_vcpkg_port_id(package_id)?;
        let exe = resolve_vcpkg_exe().ok_or_else(|| ProviderError::Unavailable("vcpkg".into()))?;
        let args = vec!["upgrade".to_string(), port, "--no-dry-run".to_string()];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(&exe, &args, path_env.as_deref(), "vcpkg", &tx, OP_TIMEOUT).await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let port = validate_vcpkg_port_id(package_id)?;
        let exe = resolve_vcpkg_exe().ok_or_else(|| ProviderError::Unavailable("vcpkg".into()))?;
        let args = vec!["remove".to_string(), port];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(&exe, &args, path_env.as_deref(), "vcpkg", &tx, OP_TIMEOUT).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pip_and_vcpkg_fixtures() {
        let pip_raw = r#"[{"name":"requests","version":"2.31.0","latest_version":"2.32.3"},{"name":"urllib3","version":"2.2.3","latest_version":"2.2.3"}]"#;
        let pip_apps = parse_pip_list_json(pip_raw).unwrap();
        assert_eq!(pip_apps.len(), 2);
        let pip_upds = parse_pip_outdated_json(pip_raw).unwrap();
        assert_eq!(pip_upds.len(), 1);
        assert_eq!(pip_upds[0].package_id, "requests");
        assert_eq!(pip_upds[0].available_version, "2.32.3");

        let vcpkg_raw = r#"{"zlib:x64-windows":{"package_name":"zlib","triplet":"x64-windows","version":"1.3.1"}}"#;
        let vcpkg_apps = parse_vcpkg_list_json(vcpkg_raw).unwrap();
        assert_eq!(vcpkg_apps.len(), 1);
        assert_eq!(vcpkg_apps[0].id, "zlib:x64-windows");

        let plan = "The following packages will be rebuilt:\n * zlib:x64-windows -> 1.3.1#1\n";
        let vcpkg_upds = parse_vcpkg_upgrade_plan(plan, &vcpkg_apps);
        assert_eq!(vcpkg_upds.len(), 1);
        assert_eq!(vcpkg_upds[0].available_version, "1.3.1#1");
    }
}
