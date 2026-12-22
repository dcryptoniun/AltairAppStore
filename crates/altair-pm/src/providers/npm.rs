use crate::process::{CREATE_NO_WINDOW, run_streaming_provider_command, strip_ansi_escapes};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use crate::tool_paths::{
    ToolId, get_tool_custom_paths, read_fresh_windows_env, resolve_npm_node_and_cli,
    resolve_tool_candidates,
};
use altair_core::{InstallScope, InstalledApp, PackageSourceKind};
use anyhow::{Context, Result, anyhow};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::mpsc;

const NPM_QUERY_TIMEOUT: Duration = Duration::from_secs(30);
const NPM_OP_TIMEOUT: Duration = Duration::from_secs(300);
const NPM_REGISTRY_BASE: &str = "https://registry.npmjs.org";

/// Search hit from npm registry search API (`/-/v1/search`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpmPackageHit {
    pub name: String,
    pub version: String,
    pub description: String,
    pub publisher: String,
    pub homepage: Option<String>,
}

/// Validates an unscoped (`typescript`) or scoped (`@angular/cli`) npm package identifier.
pub fn validate_npm_package_id(raw: &str) -> Result<String, ProviderError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ProviderError::InvalidInput(
            "npm package name cannot be empty".into(),
        ));
    }
    if trimmed.starts_with('-') || trimmed.starts_with('/') || trimmed.contains("..") {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid npm package name '{trimmed}'"
        )));
    }
    let valid_part = |s: &str| {
        !s.is_empty()
            && !s.starts_with('.')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if let Some(rest) = trimmed.strip_prefix('@') {
        let Some((scope, pkg)) = rest.split_once('/') else {
            return Err(ProviderError::InvalidInput(format!(
                "Invalid scoped npm package '{trimmed}'"
            )));
        };
        if pkg.contains('/') || !valid_part(scope) || !valid_part(pkg) {
            return Err(ProviderError::InvalidInput(format!(
                "Invalid scoped npm package '{trimmed}'"
            )));
        }
    } else if !valid_part(trimmed) {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid npm package '{trimmed}'"
        )));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Deserialize)]
struct NpmLsRoot {
    #[serde(default)]
    dependencies: HashMap<String, NpmLsEntry>,
    error: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct NpmLsEntry {
    version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NpmOutdatedEntry {
    current: Option<String>,
    latest: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NpmSearchResponse {
    #[serde(default)]
    objects: Vec<NpmSearchObject>,
}

#[derive(Debug, Deserialize)]
struct NpmSearchObject {
    package: NpmSearchPackage,
}

#[derive(Debug, Deserialize)]
struct NpmSearchPackage {
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: Option<String>,
    publisher: Option<NpmSearchPublisher>,
    links: Option<NpmSearchLinks>,
}

#[derive(Debug, Deserialize)]
struct NpmSearchPublisher {
    username: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NpmSearchLinks {
    homepage: Option<String>,
    repository: Option<String>,
}

/// Parses `npm ls -g --depth=0 --json` stdout into global [`InstalledApp`] entries.
pub fn parse_npm_ls_json(raw: &str) -> Result<Vec<InstalledApp>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let parsed: NpmLsRoot = serde_json::from_str(trimmed)
        .context("Malformed JSON output from `npm ls -g --depth=0 --json`")?;
    if let Some(err) = parsed.error
        && parsed.dependencies.is_empty()
    {
        return Err(anyhow!("npm ls reported error: {err}"));
    }

    let mut out: Vec<InstalledApp> = parsed
        .dependencies
        .into_iter()
        .filter_map(|(name, entry)| {
            let version = entry.version?.trim().to_string();
            if version.is_empty() {
                return None;
            }
            Some(InstalledApp {
                id: name.clone(),
                name,
                publisher: "npm".to_string(),
                installed_version: version,
                available_version: None,
                source: PackageSourceKind::Npm,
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
        })
        .collect();
    out.sort_by_key(|a| a.name.to_ascii_lowercase());
    Ok(out)
}

/// Parses `npm outdated -g --json` stdout into [`PackageUpdateInfo`] items.
pub fn parse_npm_outdated_json(raw: &str) -> Result<Vec<PackageUpdateInfo>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let val: serde_json::Value = serde_json::from_str(trimmed)
        .context("Malformed JSON output from `npm outdated -g --json`")?;
    let obj = val
        .as_object()
        .ok_or_else(|| anyhow!("Expected JSON object from `npm outdated -g --json`"))?;
    if let Some(err_val) = obj.get("error")
        && obj.len() == 1
    {
        return Err(anyhow!("npm outdated reported error: {err_val}"));
    }

    let mut out = Vec::new();
    for (name, entry_val) in obj {
        if name == "error" {
            continue;
        }
        let Ok(entry) = serde_json::from_value::<NpmOutdatedEntry>(entry_val.clone()) else {
            continue;
        };
        let Some(latest) = entry
            .latest
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let current = entry
            .current
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "0.0.0".to_string());
        if altair_core::compare_versions_clean(&current, &latest)
            == altair_core::VersionComparison::Newer
        {
            out.push(PackageUpdateInfo {
                package_id: name.clone(),
                name: name.clone(),
                current_version: current,
                available_version: latest,
                source: PackageSourceKind::Npm,
            });
        }
    }
    out.sort_by_key(|u| u.name.to_ascii_lowercase());
    Ok(out)
}

fn resolve_npm_invocation() -> Option<(PathBuf, Vec<String>, Option<String>)> {
    let custom = get_tool_custom_paths();
    let env = read_fresh_windows_env();
    let path_env = env.get("PATH").cloned();

    if let Some((node_exe, npm_cli_js)) = resolve_npm_node_and_cli(&custom, &env) {
        return Some((
            node_exe,
            vec![npm_cli_js.to_string_lossy().into_owned()],
            path_env,
        ));
    }

    for cand in resolve_tool_candidates(ToolId::Npm, &custom, &env) {
        if cand
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        {
            return Some((cand, Vec::new(), path_env));
        }
    }
    None
}

fn is_global_npm_prefix_admin(env: &HashMap<String, String>) -> bool {
    if let Some(prefix) = env
        .get("NPM_CONFIG_PREFIX")
        .or_else(|| env.get("npm_config_prefix"))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let lower = prefix.to_ascii_lowercase();
        return lower.contains("\\program files\\") || lower.contains("\\program files (x86)\\");
    }
    false
}

fn npm_failure_summary(action: &str, pkg: &str, detail: &str) -> String {
    let low = detail.to_ascii_lowercase();
    if low.contains("eacces") || low.contains("eperm") || low.contains("access is denied") {
        format!(
            "npm {action} -g {pkg} permission denied — global npm prefix is write-protected (check NPM_CONFIG_PREFIX / run elevated)"
        )
    } else {
        format!("npm {action} -g {pkg} failed")
    }
}

/// Searches the official npm registry (`registry.npmjs.org/-/v1/search`) over HTTPS.
pub async fn search_npm_packages(
    client: &reqwest::Client,
    query: &str,
) -> Result<Vec<NpmPackageHit>> {
    search_npm_packages_with_base(client, NPM_REGISTRY_BASE, query).await
}

/// Testable variant of [`search_npm_packages`] accepting a custom registry base URL.
pub async fn search_npm_packages_with_base(
    client: &reqwest::Client,
    base_url: &str,
    query: &str,
) -> Result<Vec<NpmPackageHit>> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Ok(Vec::new());
    }
    let mut url = reqwest::Url::parse(&format!("{}/-/v1/search", base_url.trim_end_matches('/')))?;
    url.query_pairs_mut()
        .append_pair("text", trimmed)
        .append_pair("size", "25");

    let resp = client
        .get(url)
        .timeout(Duration::from_secs(12))
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await
        .context("Failed to query npm registry search")?
        .error_for_status()
        .context("npm registry search returned HTTP error")?;

    let parsed: NpmSearchResponse = resp.json().await?;
    Ok(parsed
        .objects
        .into_iter()
        .map(|obj| NpmPackageHit {
            name: obj.package.name,
            version: obj.package.version,
            description: obj.package.description.unwrap_or_default(),
            publisher: obj
                .package
                .publisher
                .and_then(|p| p.username)
                .unwrap_or_else(|| "npm".to_string()),
            homepage: obj.package.links.and_then(|l| l.homepage.or(l.repository)),
        })
        .collect())
}

/// Global npm package provider (`npm ls -g`, `npm outdated -g`, `npm install -g`).
/// Executes `node.exe <npm-cli.js>` directly without `cmd.exe` and never scans local `node_modules`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NpmProvider;

impl NpmProvider {
    pub fn new() -> Self {
        Self
    }

    async fn run_npm_json_command(
        &self,
        extra_args: &[&str],
        accept_exit_1: bool,
    ) -> Result<String> {
        let Some((program, mut args, fresh_path)) =
            tokio::task::spawn_blocking(resolve_npm_invocation)
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("Node.js / npm".into()).into());
        };
        args.extend(extra_args.iter().map(|s| s.to_string()));

        let mut cmd = Command::new(&program);
        cmd.args(&args)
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

        let out = tokio::time::timeout(NPM_QUERY_TIMEOUT, cmd.output())
            .await
            .map_err(|_| ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: None,
                summary: "npm query timed out".into(),
                detail: String::new(),
            })?
            .context("Failed to execute npm")?;

        let code = out.status.code();
        if !out.status.success() && !(accept_exit_1 && code == Some(1)) {
            let stderr = strip_ansi_escapes(&String::from_utf8_lossy(&out.stderr));
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code,
                summary: format!("npm exited with code {:?}", code),
                detail: stderr,
            }
            .into());
        }

        Ok(strip_ansi_escapes(&String::from_utf8_lossy(&out.stdout)))
    }
}

impl PackageProvider for NpmProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Npm
    }

    fn requires_elevation(&self, _package_id: &str, scope: Option<InstallScope>) -> bool {
        if matches!(scope, Some(InstallScope::Machine)) {
            return true;
        }
        let env = read_fresh_windows_env();
        is_global_npm_prefix_admin(&env)
    }

    async fn is_available(&self) -> bool {
        tokio::task::spawn_blocking(resolve_npm_invocation)
            .await
            .ok()
            .flatten()
            .is_some()
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let out = self
            .run_npm_json_command(&["ls", "-g", "--depth=0", "--json"], false)
            .await?;
        parse_npm_ls_json(&out)
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let out = self
            .run_npm_json_command(&["outdated", "-g", "--json"], true)
            .await?;
        parse_npm_outdated_json(&out)
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_npm_package_id(&req.package_id)?;
        let Some((program, mut args, fresh_path)) =
            tokio::task::spawn_blocking(resolve_npm_invocation)
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("Node.js / npm".into()).into());
        };
        let target = match req
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(ver) => format!(
                "{pkg}@{}",
                crate::process::validate_package_identifier(ver, "npm version")?
            ),
            None => pkg.clone(),
        };
        args.extend(["install".into(), "-g".into(), target]);
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Installing global npm package {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "npm",
            &tx,
            NPM_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            let detail = tail.join();
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: npm_failure_summary("install", &pkg, &detail),
                detail,
            }
            .into());
        }
        Ok(())
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_npm_package_id(package_id)?;
        let Some((program, mut args, fresh_path)) =
            tokio::task::spawn_blocking(resolve_npm_invocation)
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("Node.js / npm".into()).into());
        };
        args.extend(["install".into(), "-g".into(), format!("{pkg}@latest")]);
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Updating global npm package {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "npm",
            &tx,
            NPM_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            let detail = tail.join();
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: npm_failure_summary("update", &pkg, &detail),
                detail,
            }
            .into());
        }
        Ok(())
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_npm_package_id(package_id)?;
        let Some((program, mut args, fresh_path)) =
            tokio::task::spawn_blocking(resolve_npm_invocation)
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("Node.js / npm".into()).into());
        };
        args.extend(["uninstall".into(), "-g".into(), pkg.clone()]);
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Uninstalling global npm package {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "npm",
            &tx,
            NPM_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            let detail = tail.join();
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: npm_failure_summary("uninstall", &pkg, &detail),
                detail,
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
    fn validates_scoped_and_unscoped_npm_names() {
        assert_eq!(validate_npm_package_id("typescript").unwrap(), "typescript");
        assert_eq!(
            validate_npm_package_id("@angular/cli").unwrap(),
            "@angular/cli"
        );
        assert!(validate_npm_package_id("--global").is_err());
        assert!(validate_npm_package_id("@scope/").is_err());
        assert!(validate_npm_package_id("@scope/../evil").is_err());
        assert!(validate_npm_package_id("pkg & calc").is_err());
    }

    #[test]
    fn parses_npm_ls_and_outdated_json_fixtures() {
        let ls_json = r#"{
            "name": "lib",
            "dependencies": {
                "@biomejs/biome": { "version": "1.9.4" },
                "typescript": { "version": "5.7.2" }
            }
        }"#;
        let apps = parse_npm_ls_json(ls_json).unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].id, "@biomejs/biome");
        assert_eq!(apps[0].source, PackageSourceKind::Npm);

        let outdated_json = r#"{
            "typescript": { "current": "5.7.2", "wanted": "5.7.3", "latest": "5.8.0" },
            "unchanged": { "current": "1.0.0", "latest": "1.0.0" }
        }"#;
        let upds = parse_npm_outdated_json(outdated_json).unwrap();
        assert_eq!(upds.len(), 1);
        assert_eq!(upds[0].package_id, "typescript");
        assert_eq!(upds[0].available_version, "5.8.0");
    }

    #[test]
    fn rejects_npm_error_json_instead_of_faking_zero_updates() {
        assert!(parse_npm_ls_json("not json").is_err());
        assert!(parse_npm_outdated_json(r#"{"error":{"code":"ENOTFOUND"}}"#).is_err());
        assert!(parse_npm_ls_json("{}").unwrap().is_empty());
    }

    #[tokio::test]
    async fn mocked_npm_registry_search_parses_hits() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf).await;
                let body = r#"{"objects":[{"package":{"name":"prettier","version":"3.4.2","description":"Opinionated code formatter","publisher":{"username":"prettier-bot"},"links":{"homepage":"https://prettier.io"}}}]}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });
        let client = reqwest::Client::new();
        let hits = search_npm_packages_with_base(
            &client,
            &format!("http://127.0.0.1:{}", addr.port()),
            "prettier",
        )
        .await
        .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "prettier");
        assert_eq!(hits[0].version, "3.4.2");
    }
}
