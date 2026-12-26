use crate::powershell::resolve_powershell_exe;
use crate::process::{CREATE_NO_WINDOW, run_streaming_checked_with_env};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use crate::tool_paths::read_fresh_windows_env;
use altair_core::{
    InstallScope, InstalledApp, PackageSourceKind, VersionComparison, compare_versions_clean,
};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::mpsc;

const PSG_QUERY_TIMEOUT: Duration = Duration::from_secs(45);
const PSG_OP_TIMEOUT: Duration = Duration::from_secs(300);

/// Search hit from PowerShell Gallery (`Find-PSResource` / `Find-Module`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsGalleryModuleHit {
    pub id: String,
    pub version: String,
    pub description: String,
    pub author: String,
}

/// Validates a PowerShell module or script identifier cleanly without shell metacharacters.
pub fn validate_psgallery_module_id(raw: &str) -> Result<String, ProviderError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.starts_with('-')
        || trimmed.contains("..")
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid PowerShell module name '{trimmed}'"
        )));
    }
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return Err(ProviderError::InvalidInput(
            "PowerShell module name cannot be empty".into(),
        ));
    };
    if !first.is_ascii_alphanumeric()
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid PowerShell module name '{trimmed}'"
        )));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Deserialize)]
struct PsModuleJson {
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "Version")]
    version: Option<serde_json::Value>,
    #[serde(rename = "Author")]
    author: Option<String>,
    #[serde(rename = "Description")]
    description: Option<String>,
    #[serde(rename = "InstalledLocation")]
    installed_location: Option<String>,
}

fn json_version_to_string(v: Option<serde_json::Value>) -> String {
    match v {
        Some(serde_json::Value::String(s)) => s.trim().to_string(),
        Some(serde_json::Value::Object(map)) => {
            // PowerShell `System.Version` serializes as `{Major, Minor, Build, Revision}` when depth > 1
            let major = map.get("Major").and_then(|n| n.as_u64());
            let minor = map.get("Minor").and_then(|n| n.as_u64());
            let build = map.get("Build").and_then(|n| n.as_i64()).unwrap_or(-1);
            let rev = map.get("Revision").and_then(|n| n.as_i64()).unwrap_or(-1);
            match (major, minor) {
                (Some(ma), Some(mi)) if build >= 0 && rev >= 0 => {
                    format!("{ma}.{mi}.{build}.{rev}")
                }
                (Some(ma), Some(mi)) if build >= 0 => format!("{ma}.{mi}.{build}"),
                (Some(ma), Some(mi)) => format!("{ma}.{mi}"),
                _ => String::new(),
            }
        }
        _ => String::new(),
    }
}

fn parse_ps_json_array_or_single(raw: &str) -> Result<Vec<PsModuleJson>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(Vec::new());
    }
    if trimmed.starts_with('{') {
        let single: PsModuleJson = serde_json::from_str(trimmed)?;
        Ok(vec![single])
    } else {
        Ok(serde_json::from_str(trimmed)?)
    }
}

/// Parses JSON produced by `Get-InstalledPSResource` or `Get-InstalledModule`.
pub fn parse_psgallery_installed_json(raw: &str) -> Result<Vec<InstalledApp>> {
    let items = parse_ps_json_array_or_single(raw)?;
    let mut dedup: HashMap<String, InstalledApp> = HashMap::new();
    for item in items {
        let Some(name) = item
            .name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let version = json_version_to_string(item.version);
        let loc = item
            .installed_location
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let scope = loc.as_deref().map(|p| {
            let low = p.to_ascii_lowercase();
            if low.contains("\\program files") {
                InstallScope::Machine
            } else {
                InstallScope::User
            }
        });
        let key = name.to_ascii_lowercase();
        let entry = InstalledApp {
            id: name.clone(),
            name,
            publisher: item
                .author
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "PowerShell Gallery".to_string()),
            installed_version: version,
            available_version: None,
            source: PackageSourceKind::PowerShellGallery,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: loc,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
            install_scope: scope.or(Some(InstallScope::User)),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        };
        dedup
            .entry(key)
            .and_modify(|existing| {
                let better = altair_core::prefer_higher_version(
                    &existing.installed_version,
                    &entry.installed_version,
                );
                if better == entry.installed_version.trim() {
                    *existing = entry.clone();
                }
            })
            .or_insert(entry);
    }
    let mut out: Vec<InstalledApp> = dedup.into_values().collect();
    out.sort_by_key(|a| a.name.to_ascii_lowercase());
    Ok(out)
}

/// Parses remote module hits JSON (`Find-PSResource` / `Find-Module`).
pub fn parse_psgallery_hits_json(raw: &str) -> Result<Vec<PsGalleryModuleHit>> {
    let items = parse_ps_json_array_or_single(raw)?;
    Ok(items
        .into_iter()
        .filter_map(|item| {
            let id = item.name?.trim().to_string();
            if id.is_empty() {
                return None;
            }
            Some(PsGalleryModuleHit {
                id,
                version: json_version_to_string(item.version),
                description: item
                    .description
                    .unwrap_or_default()
                    .replace('\n', " ")
                    .trim()
                    .to_string(),
                author: item.author.unwrap_or_default().trim().to_string(),
            })
        })
        .collect())
}

async fn run_ps_capture(script: &str) -> Result<String> {
    let exe = resolve_powershell_exe(true);
    let mut cmd = Command::new(exe);
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = tokio::time::timeout(PSG_QUERY_TIMEOUT, cmd.output())
        .await
        .map_err(|_| ProviderError::CommandFailed {
            program: "powershell".into(),
            code: None,
            summary: "PowerShell Gallery query timed out".into(),
            detail: String::new(),
        })?
        .context("Failed to execute PowerShell")?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() && stdout.trim().is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        return Err(ProviderError::CommandFailed {
            program: "powershell".into(),
            code: out.status.code(),
            summary: "PowerShell Gallery command failed".into(),
            detail: stderr,
        }
        .into());
    }
    Ok(stdout)
}

/// Searches PowerShell Gallery via `Find-PSResource` (with `Find-Module` fallback).
pub async fn search_psgallery_modules(query: &str) -> Result<Vec<PsGalleryModuleHit>> {
    let sanitized: String = query
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .collect();
    if sanitized.trim().len() < 2 {
        return Ok(Vec::new());
    }
    let pattern = sanitized.trim().replace(' ', "*");
    let script = format!(
        "if (Get-Command Find-PSResource -ErrorAction SilentlyContinue) {{ \
            Find-PSResource -Name '*{pattern}*' -ErrorAction SilentlyContinue | Select-Object -First 20 Name,@{{N='Version';E={{$_.Version.ToString()}}}},Author,Description | ConvertTo-Json -Compress \
         }} elseif (Get-Command Find-Module -ErrorAction SilentlyContinue) {{ \
            Find-Module -Name '*{pattern}*' -ErrorAction SilentlyContinue | Select-Object -First 20 Name,@{{N='Version';E={{$_.Version.ToString()}}}},Author,Description | ConvertTo-Json -Compress \
         }}"
    );
    let stdout = run_ps_capture(&script).await?;
    parse_psgallery_hits_json(&stdout)
}

/// PowerShell Gallery module/script provider (`PSResourceGet` + `PowerShellGet` fallback).
#[derive(Debug, Default, Clone)]
pub struct PowerShellGalleryProvider;

impl PowerShellGalleryProvider {
    pub fn new() -> Self {
        Self
    }
}

impl PackageProvider for PowerShellGalleryProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::PowerShellGallery
    }

    fn requires_elevation(&self, _package_id: &str, scope: Option<InstallScope>) -> bool {
        matches!(scope, Some(InstallScope::Machine))
    }

    async fn is_available(&self) -> bool {
        let script = "if ((Get-Command Get-InstalledPSResource -ErrorAction SilentlyContinue) -or (Get-Command Get-InstalledModule -ErrorAction SilentlyContinue)) { 'OK' }";
        run_ps_capture(script)
            .await
            .is_ok_and(|s| s.trim().contains("OK"))
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let script = "if (Get-Command Get-InstalledPSResource -ErrorAction SilentlyContinue) { \
            Get-InstalledPSResource -ErrorAction SilentlyContinue | Select-Object Name,@{N='Version';E={$_.Version.ToString()}},Author,InstalledLocation | ConvertTo-Json -Compress \
         } elseif (Get-Command Get-InstalledModule -ErrorAction SilentlyContinue) { \
            Get-InstalledModule -ErrorAction SilentlyContinue | Select-Object Name,@{N='Version';E={$_.Version.ToString()}},Author,InstalledLocation | ConvertTo-Json -Compress \
         }";
        let stdout = run_ps_capture(script).await?;
        parse_psgallery_installed_json(&stdout)
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let installed = self.list_installed().await?;
        if installed.is_empty() {
            return Ok(Vec::new());
        }
        let quoted_names: Vec<String> = installed
            .iter()
            .filter_map(|a| validate_psgallery_module_id(&a.id).ok())
            .map(|id| format!("'{id}'"))
            .collect();
        if quoted_names.is_empty() {
            return Ok(Vec::new());
        }
        let list_literal = quoted_names.join(",");
        let script = format!(
            "$names = @({list_literal}); \
             if (Get-Command Find-PSResource -ErrorAction SilentlyContinue) {{ \
                Find-PSResource -Name $names -ErrorAction SilentlyContinue | Select-Object Name,@{{N='Version';E={{$_.Version.ToString()}}}} | ConvertTo-Json -Compress \
             }} elseif (Get-Command Find-Module -ErrorAction SilentlyContinue) {{ \
                Find-Module -Name $names -ErrorAction SilentlyContinue | Select-Object Name,@{{N='Version';E={{$_.Version.ToString()}}}} | ConvertTo-Json -Compress \
             }}"
        );
        let stdout = run_ps_capture(&script).await?;
        let remote_hits = parse_psgallery_hits_json(&stdout)?;
        let remote_by_name: HashMap<String, String> = remote_hits
            .into_iter()
            .map(|h| (h.id.to_ascii_lowercase(), h.version))
            .collect();

        let mut updates = Vec::new();
        for inst in installed {
            if let Some(latest) = remote_by_name.get(&inst.id.to_ascii_lowercase())
                && compare_versions_clean(&inst.installed_version, latest)
                    == VersionComparison::Newer
            {
                updates.push(PackageUpdateInfo {
                    package_id: inst.id,
                    name: inst.name,
                    current_version: inst.installed_version,
                    available_version: latest.clone(),
                    source: PackageSourceKind::PowerShellGallery,
                });
            }
        }
        Ok(updates)
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let name = validate_psgallery_module_id(&req.package_id)?;
        let scope = match req.scope {
            InstallScope::Machine => "AllUsers",
            InstallScope::User => "CurrentUser",
        };
        let version = req
            .version
            .as_deref()
            .and_then(|v| validate_psgallery_module_id(v).ok())
            .unwrap_or_default();
        const SCRIPT: &str = "if (Get-Command Install-PSResource -ErrorAction SilentlyContinue) { \
                if ($env:ALTAIR_PSG_VER) { \
                    Install-PSResource -Name $env:ALTAIR_PSG_NAME -Scope $env:ALTAIR_PSG_SCOPE -Version $env:ALTAIR_PSG_VER -TrustRepository \
                } else { \
                    Install-PSResource -Name $env:ALTAIR_PSG_NAME -Scope $env:ALTAIR_PSG_SCOPE -TrustRepository \
                } \
             } else { \
                if ($env:ALTAIR_PSG_VER) { \
                    Install-Module -Name $env:ALTAIR_PSG_NAME -Scope $env:ALTAIR_PSG_SCOPE -RequiredVersion $env:ALTAIR_PSG_VER -Force -AllowClobber \
                } else { \
                    Install-Module -Name $env:ALTAIR_PSG_NAME -Scope $env:ALTAIR_PSG_SCOPE -Force -AllowClobber \
                } \
             }";
        let exe = resolve_powershell_exe(true);
        let args = vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-ExecutionPolicy".to_string(),
            "Bypass".to_string(),
            "-Command".to_string(),
            SCRIPT.to_string(),
        ];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        let extra_env = [
            ("ALTAIR_PSG_NAME", name.as_str()),
            ("ALTAIR_PSG_SCOPE", scope),
            ("ALTAIR_PSG_VER", version.as_str()),
        ];
        run_streaming_checked_with_env(
            std::path::Path::new(&exe),
            &args,
            path_env.as_deref(),
            &extra_env,
            "psgallery",
            &tx,
            PSG_OP_TIMEOUT,
        )
        .await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let name = validate_psgallery_module_id(package_id)?;
        const SCRIPT: &str = "if (Get-Command Update-PSResource -ErrorAction SilentlyContinue) { \
                Update-PSResource -Name $env:ALTAIR_PSG_NAME -TrustRepository \
             } else { \
                Update-Module -Name $env:ALTAIR_PSG_NAME -Force \
             }";
        let exe = resolve_powershell_exe(true);
        let args = vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-ExecutionPolicy".to_string(),
            "Bypass".to_string(),
            "-Command".to_string(),
            SCRIPT.to_string(),
        ];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        let extra_env = [("ALTAIR_PSG_NAME", name.as_str())];
        run_streaming_checked_with_env(
            std::path::Path::new(&exe),
            &args,
            path_env.as_deref(),
            &extra_env,
            "psgallery",
            &tx,
            PSG_OP_TIMEOUT,
        )
        .await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let name = validate_psgallery_module_id(package_id)?;
        const SCRIPT: &str = "if (Get-Command Uninstall-PSResource -ErrorAction SilentlyContinue) { \
                Uninstall-PSResource -Name $env:ALTAIR_PSG_NAME -Version '*' \
             } else { \
                Uninstall-Module -Name $env:ALTAIR_PSG_NAME -AllVersions -Force \
             }";
        let exe = resolve_powershell_exe(true);
        let args = vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-ExecutionPolicy".to_string(),
            "Bypass".to_string(),
            "-Command".to_string(),
            SCRIPT.to_string(),
        ];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        let extra_env = [("ALTAIR_PSG_NAME", name.as_str())];
        run_streaming_checked_with_env(
            std::path::Path::new(&exe),
            &args,
            path_env.as_deref(),
            &extra_env,
            "psgallery",
            &tx,
            PSG_OP_TIMEOUT,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_psgallery_names_and_parses_single_or_array_json() {
        assert_eq!(
            validate_psgallery_module_id("oh-my-posh").unwrap(),
            "oh-my-posh"
        );
        assert_eq!(
            validate_psgallery_module_id("PSReadLine").unwrap(),
            "PSReadLine"
        );
        assert!(validate_psgallery_module_id("bad; Remove-Item").is_err());

        let single_json = r#"{"Name":"Terminal-Icons","Version":"0.11.0","Author":"DevBlackOps","InstalledLocation":"C:\\Users\\Demo\\Documents\\PowerShell\\Modules\\Terminal-Icons\\0.11.0"}"#;
        let single = parse_psgallery_installed_json(single_json).unwrap();
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].source, PackageSourceKind::PowerShellGallery);
        assert_eq!(single[0].install_scope, Some(InstallScope::User));

        let multi_json =
            r#"[{"Name":"Pester","Version":"5.6.1"},{"Name":"Pester","Version":"5.7.1"}]"#;
        let multi = parse_psgallery_installed_json(multi_json).unwrap();
        assert_eq!(multi.len(), 1);
        assert_eq!(multi[0].installed_version, "5.7.1");
    }
}
