use crate::process::{CREATE_NO_WINDOW, run_streaming_checked, strip_ansi_escapes};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use crate::providers::npm::validate_npm_package_id;
use crate::tool_paths::{
    ToolId, get_tool_custom_paths, read_fresh_windows_env, resolve_tool_candidates,
};
use altair_core::{
    InstallScope, InstalledApp, PackageSourceKind, VersionComparison, compare_versions_clean,
};
use anyhow::Result;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::{Semaphore, mpsc};

const BUN_QUERY_TIMEOUT: Duration = Duration::from_secs(20);
const BUN_OP_TIMEOUT: Duration = Duration::from_secs(300);
const NPM_REGISTRY_BASE: &str = "https://registry.npmjs.org";

fn resolve_bun_exe() -> Option<PathBuf> {
    let custom = get_tool_custom_paths();
    let env = read_fresh_windows_env();
    resolve_tool_candidates(ToolId::Bun, &custom, &env)
        .into_iter()
        .find(|p| p.is_file())
}

/// Parses `bun pm ls -g` tree lines (`├── pkg@1.2.3`, `└── @scope/pkg@1.2.3`).
pub fn parse_bun_pm_ls_output(raw: &str) -> Vec<InstalledApp> {
    let clean = strip_ansi_escapes(raw);
    let mut apps = Vec::new();
    for line in clean.lines() {
        let trimmed = line
            .trim()
            .trim_start_matches(['├', '└', '│', '─', '+', '\\', '|', ' ']);
        let token = trimmed.split_whitespace().next().unwrap_or("");
        if token.is_empty() || !token.contains('@') {
            continue;
        }
        // Locate last `@` (handles `@scope/name@version` cleanly)
        let Some(at_idx) = token.rfind('@') else {
            continue;
        };
        if at_idx == 0 {
            continue;
        }
        let pkg_id = token[..at_idx].trim();
        let ver = token[at_idx + 1..].trim();
        if pkg_id.is_empty() || ver.is_empty() || validate_npm_package_id(pkg_id).is_err() {
            continue;
        }
        apps.push(InstalledApp {
            id: pkg_id.to_string(),
            name: pkg_id.to_string(),
            publisher: "Bun Global (npm)".to_string(),
            installed_version: ver.to_string(),
            available_version: None,
            source: PackageSourceKind::Bun,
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
        });
    }
    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    apps
}

#[derive(Debug, Deserialize)]
struct BunPackageJson {
    #[serde(default)]
    dependencies: HashMap<String, String>,
}

/// Fallback parser reading `%USERPROFILE%\.bun\install\global\package.json` cleanly when present.
pub fn parse_bun_global_package_json(raw: &str) -> Result<Vec<InstalledApp>> {
    let parsed: BunPackageJson = serde_json::from_str(raw)?;
    let mut apps: Vec<InstalledApp> = parsed
        .dependencies
        .into_iter()
        .filter(|(k, _)| validate_npm_package_id(k).is_ok())
        .map(|(k, v)| InstalledApp {
            id: k.clone(),
            name: k,
            publisher: "Bun Global (npm)".to_string(),
            installed_version: v.trim_start_matches(['^', '~', '=', ' ']).to_string(),
            available_version: None,
            source: PackageSourceKind::Bun,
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
        })
        .collect();
    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    Ok(apps)
}

#[derive(Debug, Deserialize)]
struct NpmLatestDistTagResp {
    version: String,
}

async fn fetch_npm_latest_with_base(
    client: &reqwest::Client,
    base_url: &str,
    pkg_id: &str,
) -> Result<Option<String>> {
    let url = format!(
        "{}/{}/latest",
        base_url.trim_end_matches('/'),
        pkg_id.trim()
    );
    let resp = client
        .get(&url)
        .timeout(Duration::from_secs(10))
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let body: NpmLatestDistTagResp = resp.error_for_status()?.json().await?;
    let v = body.version.trim().to_string();
    Ok((!v.is_empty()).then_some(v))
}

async fn discover_bun_updates_with_base(
    installed: &[InstalledApp],
    base_url: &str,
) -> Result<Vec<PackageUpdateInfo>> {
    if installed.is_empty() {
        return Ok(Vec::new());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()?;
    let sem = Arc::new(Semaphore::new(6));
    let mut handles = Vec::with_capacity(installed.len());
    for app in installed {
        let permit = sem.clone();
        let http = client.clone();
        let base = base_url.to_string();
        let id = app.id.clone();
        let cur = app.installed_version.clone();
        handles.push(tokio::spawn(async move {
            let _g = permit.acquire_owned().await.ok()?;
            let res = fetch_npm_latest_with_base(&http, &base, &id).await;
            Some((id, cur, res))
        }));
    }
    let mut updates = Vec::new();
    let mut ok_cnt = 0usize;
    let mut last_err = None;
    for h in handles {
        if let Ok(Some((id, cur, res))) = h.await {
            match res {
                Ok(opt) => {
                    ok_cnt += 1;
                    if let Some(latest) = opt
                        && compare_versions_clean(&cur, &latest) == VersionComparison::Newer
                    {
                        updates.push(PackageUpdateInfo {
                            package_id: id.clone(),
                            name: id,
                            current_version: cur,
                            available_version: latest,
                            source: PackageSourceKind::Bun,
                        });
                    }
                }
                Err(e) => last_err = Some(e),
            }
        }
    }
    if ok_cnt == 0
        && let Some(err) = last_err
    {
        return Err(err.context("Failed to check Bun global package updates"));
    }
    updates.sort_by_key(|u| u.name.to_ascii_lowercase());
    Ok(updates)
}

/// Global `bun add -g` CLI provider (reuses npm registry API for discovery & version updates).
#[derive(Debug, Default, Clone)]
pub struct BunProvider;

impl BunProvider {
    pub fn new() -> Self {
        Self
    }
}

impl PackageProvider for BunProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Bun
    }

    fn requires_elevation(&self, _package_id: &str, _scope: Option<InstallScope>) -> bool {
        false
    }

    async fn is_available(&self) -> bool {
        resolve_bun_exe().is_some()
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let exe = resolve_bun_exe().ok_or_else(|| ProviderError::Unavailable("Bun".into()))?;
        let mut cmd = Command::new(&exe);
        cmd.args(["pm", "ls", "-g"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        if let Ok(Ok(out)) = tokio::time::timeout(BUN_QUERY_TIMEOUT, cmd.output()).await
            && out.status.success()
        {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let apps = parse_bun_pm_ls_output(&stdout);
            if !apps.is_empty() || !stdout.trim().is_empty() {
                return Ok(apps);
            }
        }

        if let Some(profile) = read_fresh_windows_env().get("USERPROFILE") {
            let pkg_json = PathBuf::from(profile)
                .join(".bun")
                .join("install")
                .join("global")
                .join("package.json");
            if pkg_json.is_file()
                && let Ok(raw) = tokio::fs::read_to_string(&pkg_json).await
            {
                return parse_bun_global_package_json(&raw);
            }
        }
        Ok(Vec::new())
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let installed = self.list_installed().await?;
        discover_bun_updates_with_base(&installed, NPM_REGISTRY_BASE).await
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_npm_package_id(&req.package_id)?;
        let exe = resolve_bun_exe().ok_or_else(|| ProviderError::Unavailable("Bun".into()))?;
        let target = match req
            .version
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            Some(ver) => format!("{pkg}@{ver}"),
            None => pkg,
        };
        let args = vec!["add".to_string(), "-g".to_string(), target];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(&exe, &args, path_env.as_deref(), "bun", &tx, BUN_OP_TIMEOUT).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_npm_package_id(package_id)?;
        let exe = resolve_bun_exe().ok_or_else(|| ProviderError::Unavailable("Bun".into()))?;
        let args = vec!["update".to_string(), "-g".to_string(), pkg];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(&exe, &args, path_env.as_deref(), "bun", &tx, BUN_OP_TIMEOUT).await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_npm_package_id(package_id)?;
        let exe = resolve_bun_exe().ok_or_else(|| ProviderError::Unavailable("Bun".into()))?;
        let args = vec!["remove".to_string(), "-g".to_string(), pkg];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(&exe, &args, path_env.as_deref(), "bun", &tx, BUN_OP_TIMEOUT).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bun_pm_ls_tree_and_package_json() {
        let tree = "C:\\Users\\Demo\\.bun\\install\\global node_modules\n├── @biomejs/biome@1.9.4\n└── prettier@3.4.2\n";
        let apps = parse_bun_pm_ls_output(tree);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].id, "@biomejs/biome");
        assert_eq!(apps[0].installed_version, "1.9.4");
        assert_eq!(apps[1].id, "prettier");
        assert_eq!(apps[1].source, PackageSourceKind::Bun);
    }
}
