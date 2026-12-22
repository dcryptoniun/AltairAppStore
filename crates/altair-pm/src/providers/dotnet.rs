use crate::process::{CREATE_NO_WINDOW, run_streaming_provider_command, strip_ansi_escapes};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use crate::tool_paths::{
    ToolId, get_tool_custom_paths, read_fresh_windows_env, resolve_tool_candidates,
};
use altair_core::{
    InstallScope, InstalledApp, PackageSourceKind, VersionComparison, compare_versions_clean,
};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::{Semaphore, mpsc};

const DOTNET_QUERY_TIMEOUT: Duration = Duration::from_secs(20);
const DOTNET_OP_TIMEOUT: Duration = Duration::from_secs(300);
const NUGET_FLAT_BASE: &str = "https://api.nuget.org";
const NUGET_SEARCH_BASE: &str = "https://azuresearch-usnc.nuget.org";

/// Search hit returned by NuGet V3 Search API filtered to `DotnetTool`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DotNetToolHit {
    pub id: String,
    pub version: String,
    pub description: String,
    pub authors: String,
    pub project_url: Option<String>,
}

/// Validates a NuGet / `.NET` global tool package identifier (`dotnet-ef`, `GitVersion.Tool`).
pub fn validate_dotnet_tool_id(raw: &str) -> Result<String, ProviderError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.starts_with('/')
        || trimmed.contains("..")
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid .NET tool ID '{trimmed}'"
        )));
    }
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return Err(ProviderError::InvalidInput(
            ".NET tool ID cannot be empty".into(),
        ));
    };
    if !first.is_ascii_alphanumeric()
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid .NET tool ID '{trimmed}'"
        )));
    }
    Ok(trimmed.to_string())
}

/// Parses `dotnet tool list --global` stdout into [`InstalledApp`] entries.
pub fn parse_dotnet_tool_list_global(raw: &str) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let mut past_divider = false;

    for line in raw.lines() {
        let clean = strip_ansi_escapes(line).trim().to_string();
        if clean.is_empty() {
            continue;
        }
        if !past_divider {
            if clean.chars().all(|c| c == '-' || c.is_whitespace()) && clean.contains("---") {
                past_divider = true;
            }
            continue;
        }
        let cols: Vec<&str> = clean.split_whitespace().collect();
        if cols.len() < 2 {
            continue;
        }
        let id = cols[0];
        let version = cols[1];
        if validate_dotnet_tool_id(id).is_err() {
            continue;
        }
        apps.push(InstalledApp {
            id: id.to_string(),
            name: id.to_string(),
            publisher: ".NET Global Tool".to_string(),
            installed_version: version.to_string(),
            available_version: None,
            source: PackageSourceKind::DotNet,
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
        });
    }

    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    apps
}

#[derive(Debug, Deserialize)]
struct NuGetVersionsIndex {
    #[serde(default)]
    versions: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct NuGetSearchResponse {
    #[serde(default)]
    data: Vec<NuGetSearchEntry>,
}

#[derive(Debug, Deserialize)]
struct NuGetSearchEntry {
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    authors: Vec<String>,
    #[serde(rename = "projectUrl")]
    project_url: Option<String>,
}

async fn fetch_nuget_latest_with_base(
    client: &reqwest::Client,
    base_url: &str,
    package_id: &str,
    allow_prerelease: bool,
) -> Result<Option<String>> {
    let lower = package_id.trim().to_ascii_lowercase();
    let url = format!(
        "{}/v3-flatcontainer/{lower}/index.json",
        base_url.trim_end_matches('/')
    );
    let resp = client
        .get(&url)
        .timeout(Duration::from_secs(10))
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await
        .context("NuGet version index request failed")?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let ok_resp = resp.error_for_status()?;
    let parsed: NuGetVersionsIndex = ok_resp.json().await?;
    let mut best: Option<String> = None;
    for ver in parsed.versions {
        let trimmed = ver.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !allow_prerelease && trimmed.contains('-') {
            continue;
        }
        let replace = match &best {
            None => true,
            Some(cur_best) => compare_versions_clean(cur_best, trimmed) == VersionComparison::Newer,
        };
        if replace {
            best = Some(trimmed.to_string());
        }
    }
    Ok(best)
}

async fn discover_dotnet_updates_from_nuget(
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
        let permit_sem = sem.clone();
        let http = client.clone();
        let base = base_url.to_string();
        let id = app.id.clone();
        let cur = app.installed_version.clone();
        let allow_pre = cur.contains('-');
        handles.push(tokio::spawn(async move {
            let _permit = permit_sem.acquire_owned().await.ok()?;
            let res = fetch_nuget_latest_with_base(&http, &base, &id, allow_pre).await;
            Some((id, cur, res))
        }));
    }

    let mut updates = Vec::new();
    let mut success_count = 0usize;
    let mut last_err: Option<anyhow::Error> = None;

    for h in handles {
        if let Ok(Some((id, cur, res))) = h.await {
            match res {
                Ok(latest_opt) => {
                    success_count += 1;
                    if let Some(latest) = latest_opt
                        && compare_versions_clean(&cur, &latest) == VersionComparison::Newer
                    {
                        updates.push(PackageUpdateInfo {
                            package_id: id.clone(),
                            name: id,
                            current_version: cur,
                            available_version: latest,
                            source: PackageSourceKind::DotNet,
                        });
                    }
                }
                Err(err) => {
                    last_err = Some(err);
                }
            }
        }
    }

    if success_count == 0
        && let Some(err) = last_err
    {
        return Err(err.context("Failed to check NuGet updates for .NET global tools"));
    }

    updates.sort_by_key(|u| u.name.to_ascii_lowercase());
    Ok(updates)
}

/// Searches NuGet for `DotnetTool` packages over HTTPS.
pub async fn search_dotnet_tools(
    client: &reqwest::Client,
    query: &str,
) -> Result<Vec<DotNetToolHit>> {
    search_dotnet_tools_with_base(client, NUGET_SEARCH_BASE, query).await
}

/// Testable variant of [`search_dotnet_tools`] accepting a custom NuGet search base URL.
pub async fn search_dotnet_tools_with_base(
    client: &reqwest::Client,
    base_url: &str,
    query: &str,
) -> Result<Vec<DotNetToolHit>> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Ok(Vec::new());
    }
    let mut url = reqwest::Url::parse(&format!("{}/query", base_url.trim_end_matches('/')))?;
    url.query_pairs_mut()
        .append_pair("q", trimmed)
        .append_pair("packageType", "DotnetTool")
        .append_pair("prerelease", "false")
        .append_pair("take", "25");

    let resp = client
        .get(url)
        .timeout(Duration::from_secs(12))
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await
        .context("Failed to query NuGet .NET tool search")?
        .error_for_status()
        .context("NuGet search returned HTTP error")?;

    let parsed: NuGetSearchResponse = resp.json().await?;
    Ok(parsed
        .data
        .into_iter()
        .map(|item| DotNetToolHit {
            id: item.id,
            version: item.version,
            description: item.description.unwrap_or_default(),
            authors: if item.authors.is_empty() {
                ".NET Tool".to_string()
            } else {
                item.authors.join(", ")
            },
            project_url: item.project_url.filter(|u| !u.trim().is_empty()),
        })
        .collect())
}

fn resolve_dotnet_program() -> Option<(PathBuf, Option<String>)> {
    let custom = get_tool_custom_paths();
    let env = read_fresh_windows_env();
    let path_env = env.get("PATH").cloned();
    resolve_tool_candidates(ToolId::DotNet, &custom, &env)
        .into_iter()
        .next()
        .map(|p| (p, path_env))
}

/// Global `.NET` CLI tools provider (`dotnet tool list --global`, NuGet V3 updates).
#[derive(Debug, Default, Clone, Copy)]
pub struct DotNetToolProvider;

impl DotNetToolProvider {
    pub fn new() -> Self {
        Self
    }
}

impl PackageProvider for DotNetToolProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::DotNet
    }

    fn requires_elevation(&self, _package_id: &str, _scope: Option<InstallScope>) -> bool {
        false
    }

    async fn is_available(&self) -> bool {
        tokio::task::spawn_blocking(resolve_dotnet_program)
            .await
            .ok()
            .flatten()
            .is_some()
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let Some((program, fresh_path)) = tokio::task::spawn_blocking(resolve_dotnet_program)
            .await
            .ok()
            .flatten()
        else {
            return Err(ProviderError::Unavailable("dotnet CLI".into()).into());
        };
        let mut cmd = Command::new(&program);
        cmd.args(["tool", "list", "--global"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(p) = fresh_path
            && !p.trim().is_empty()
        {
            cmd.env("PATH", p);
        }
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = tokio::time::timeout(DOTNET_QUERY_TIMEOUT, cmd.output())
            .await
            .map_err(|_| ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: None,
                summary: "dotnet tool list timed out".into(),
                detail: String::new(),
            })?
            .context("Failed to execute dotnet tool list")?;
        if !out.status.success() {
            let stderr = strip_ansi_escapes(&String::from_utf8_lossy(&out.stderr));
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: out.status.code(),
                summary: format!("dotnet tool list exited with code {:?}", out.status.code()),
                detail: stderr,
            }
            .into());
        }
        Ok(parse_dotnet_tool_list_global(&String::from_utf8_lossy(
            &out.stdout,
        )))
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let installed = self.list_installed().await?;
        discover_dotnet_updates_from_nuget(&installed, NUGET_FLAT_BASE).await
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_dotnet_tool_id(&req.package_id)?;
        let Some((program, fresh_path)) = tokio::task::spawn_blocking(resolve_dotnet_program)
            .await
            .ok()
            .flatten()
        else {
            return Err(ProviderError::Unavailable("dotnet CLI".into()).into());
        };
        let mut args = vec![
            "tool".into(),
            "install".into(),
            "--global".into(),
            pkg.clone(),
        ];
        if let Some(ver) = req
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            args.push("--version".into());
            args.push(crate::process::validate_package_identifier(
                ver,
                "dotnet tool version",
            )?);
        }
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Installing .NET global tool {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "dotnet",
            &tx,
            DOTNET_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: format!("dotnet tool install {pkg} failed"),
                detail: tail.join(),
            }
            .into());
        }
        Ok(())
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_dotnet_tool_id(package_id)?;
        let Some((program, fresh_path)) = tokio::task::spawn_blocking(resolve_dotnet_program)
            .await
            .ok()
            .flatten()
        else {
            return Err(ProviderError::Unavailable("dotnet CLI".into()).into());
        };
        let args = vec![
            "tool".into(),
            "update".into(),
            "--global".into(),
            pkg.clone(),
        ];
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Updating .NET global tool {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "dotnet",
            &tx,
            DOTNET_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: format!("dotnet tool update {pkg} failed"),
                detail: tail.join(),
            }
            .into());
        }
        Ok(())
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_dotnet_tool_id(package_id)?;
        let Some((program, fresh_path)) = tokio::task::spawn_blocking(resolve_dotnet_program)
            .await
            .ok()
            .flatten()
        else {
            return Err(ProviderError::Unavailable("dotnet CLI".into()).into());
        };
        let args = vec![
            "tool".into(),
            "uninstall".into(),
            "--global".into(),
            pkg.clone(),
        ];
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Uninstalling .NET global tool {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "dotnet",
            &tx,
            DOTNET_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: format!("dotnet tool uninstall {pkg} failed"),
                detail: tail.join(),
            }
            .into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dotnet_tool_list_global_output() {
        let sample = "\r\nPackage Id      Version      Commands\r\n-------------------------------------------\r\ndotnet-ef       9.0.1        dotnet-ef\r\ndotnet-outdated 4.6.4        dotnet-outdated\r\n";
        let tools = parse_dotnet_tool_list_global(sample);
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].id, "dotnet-ef");
        assert_eq!(tools[0].installed_version, "9.0.1");
        assert_eq!(tools[0].source, PackageSourceKind::DotNet);
        assert!(parse_dotnet_tool_list_global("Package Id   Version   Commands\n---\n").is_empty());
    }

    #[tokio::test]
    async fn mocked_nuget_discovers_updates_and_search() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = req
                        .lines()
                        .next()
                        .unwrap_or("")
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or("/");
                    let body = if path.starts_with("/query") {
                        r#"{"data":[{"id":"dotnet-ef","version":"9.0.3","description":"Entity Framework Core CLI","authors":["Microsoft"],"projectUrl":"https://dot.net"}]}"#
                    } else {
                        r#"{"versions":["8.0.0","9.0.1","9.0.3","10.0.0-preview.1"]}"#
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });

        let base = format!("http://127.0.0.1:{}", addr.port());
        let installed = parse_dotnet_tool_list_global(
            "Package Id   Version   Commands\n-------------\ndotnet-ef    9.0.1     dotnet-ef\n",
        );
        let upds = discover_dotnet_updates_from_nuget(&installed, &base)
            .await
            .unwrap();
        assert_eq!(upds.len(), 1);
        assert_eq!(upds[0].available_version, "9.0.3");

        let client = reqwest::Client::new();
        let hits = search_dotnet_tools_with_base(&client, &base, "ef")
            .await
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "dotnet-ef");
    }
}
