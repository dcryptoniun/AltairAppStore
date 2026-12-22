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
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::{Semaphore, mpsc};

const PY_QUERY_TIMEOUT: Duration = Duration::from_secs(20);
const PY_OP_TIMEOUT: Duration = Duration::from_secs(300);
const PYPI_API_BASE: &str = "https://pypi.org";

/// Validates a Python CLI distribution name (`ruff`, `httpie`, `yt-dlp`).
pub fn validate_python_tool_name(raw: &str) -> Result<String, ProviderError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.starts_with('/')
        || trimmed.contains("..")
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid Python package name '{trimmed}'"
        )));
    }
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return Err(ProviderError::InvalidInput(
            "Python package name cannot be empty".into(),
        ));
    };
    if !first.is_ascii_alphanumeric()
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid Python package name '{trimmed}'"
        )));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Deserialize)]
struct PipxListJson {
    #[serde(default)]
    venvs: HashMap<String, PipxVenvEntry>,
}

#[derive(Debug, Deserialize)]
struct PipxVenvEntry {
    metadata: Option<PipxVenvMetadata>,
}

#[derive(Debug, Deserialize)]
struct PipxVenvMetadata {
    main_package: Option<PipxMainPackage>,
    python_version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PipxMainPackage {
    package: Option<String>,
    package_version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PyPiJsonResponse {
    info: PyPiInfo,
}

#[derive(Debug, Deserialize)]
struct PyPiInfo {
    version: String,
    #[serde(default)]
    yanked: bool,
}

/// Parses `pipx list --json` output into isolated [`InstalledApp`] entries (`PackageSourceKind::Pipx`).
pub fn parse_pipx_list_json(raw: &str) -> Result<Vec<InstalledApp>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let parsed: PipxListJson =
        serde_json::from_str(trimmed).context("Malformed JSON output from `pipx list --json`")?;
    let mut apps = Vec::new();
    for (venv_name, entry) in parsed.venvs {
        let Some(meta) = entry.metadata else {
            continue;
        };
        let Some(main) = meta.main_package else {
            continue;
        };
        let pkg = main
            .package
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(venv_name);
        let ver = main
            .package_version
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "unknown".to_string());
        let publisher = meta
            .python_version
            .as_deref()
            .map(|py| format!("pipx ({py})"))
            .unwrap_or_else(|| "pipx".to_string());
        apps.push(InstalledApp {
            id: pkg.clone(),
            name: pkg,
            publisher,
            installed_version: ver,
            available_version: None,
            source: PackageSourceKind::Pipx,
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
    Ok(apps)
}

/// Parses `uv tool list` text output into isolated [`InstalledApp`] entries (`PackageSourceKind::UvTool`).
pub fn parse_uv_tool_list(raw: &str) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for line in raw.lines() {
        // Tool headers start at column 0 (`ruff v0.9.1`); binary bullets start with `- `.
        if line.starts_with(char::is_whitespace) || line.starts_with('-') {
            continue;
        }
        let clean = strip_ansi_escapes(line).trim().to_string();
        if clean.is_empty()
            || clean.to_ascii_lowercase().starts_with("no tools installed")
            || clean.starts_with("warning:")
        {
            continue;
        }
        let mut parts = clean.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let Some(ver_raw) = parts.next() else {
            continue;
        };
        let version = ver_raw.trim_start_matches(['v', 'V']).trim();
        if version.is_empty() {
            continue;
        }
        if validate_python_tool_name(name).is_err() {
            continue;
        }
        apps.push(InstalledApp {
            id: name.to_string(),
            name: name.to_string(),
            publisher: "uv tool".to_string(),
            installed_version: version.to_string(),
            available_version: None,
            source: PackageSourceKind::UvTool,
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

async fn fetch_pypi_latest_with_base(
    client: &reqwest::Client,
    base_url: &str,
    package: &str,
) -> Result<Option<String>> {
    let url = format!(
        "{}/pypi/{}/json",
        base_url.trim_end_matches('/'),
        package.trim()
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
        .context("PyPI API request failed")?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let ok_resp = resp.error_for_status()?;
    let parsed: PyPiJsonResponse = ok_resp.json().await?;
    if parsed.info.yanked {
        return Ok(None);
    }
    let ver = parsed.info.version.trim().to_string();
    Ok((!ver.is_empty()).then_some(ver))
}

async fn discover_python_updates_from_pypi(
    installed: &[InstalledApp],
    source: PackageSourceKind,
    pypi_base: &str,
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
        let base = pypi_base.to_string();
        let id = app.id.clone();
        let cur = app.installed_version.clone();
        handles.push(tokio::spawn(async move {
            let _permit = permit_sem.acquire_owned().await.ok()?;
            let res = fetch_pypi_latest_with_base(&http, &base, &id).await;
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
                            source,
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
        return Err(err.context(format!(
            "Failed to check PyPI updates for {}",
            source.display_name()
        )));
    }

    updates.sort_by_key(|u| u.name.to_ascii_lowercase());
    Ok(updates)
}

fn resolve_tool_program(tool: ToolId) -> Option<(PathBuf, Option<String>)> {
    let custom = get_tool_custom_paths();
    let env = read_fresh_windows_env();
    let path_env = env.get("PATH").cloned();
    resolve_tool_candidates(tool, &custom, &env)
        .into_iter()
        .next()
        .map(|p| (p, path_env))
}

async fn run_quiet_tool_query(tool: ToolId, label: &str, args: &[&str]) -> Result<String> {
    let Some((program, fresh_path)) =
        tokio::task::spawn_blocking(move || resolve_tool_program(tool))
            .await
            .ok()
            .flatten()
    else {
        return Err(ProviderError::Unavailable(label.into()).into());
    };

    let mut cmd = Command::new(&program);
    cmd.args(args)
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

    let out = tokio::time::timeout(PY_QUERY_TIMEOUT, cmd.output())
        .await
        .map_err(|_| ProviderError::CommandFailed {
            program: program.to_string_lossy().into_owned(),
            code: None,
            summary: format!("{label} query timed out"),
            detail: String::new(),
        })?
        .with_context(|| format!("Failed to spawn {label}"))?;

    if !out.status.success() {
        let stderr = strip_ansi_escapes(&String::from_utf8_lossy(&out.stderr));
        return Err(ProviderError::CommandFailed {
            program: program.to_string_lossy().into_owned(),
            code: out.status.code(),
            summary: format!("{label} exited with code {:?}", out.status.code()),
            detail: stderr,
        }
        .into());
    }
    Ok(strip_ansi_escapes(&String::from_utf8_lossy(&out.stdout)))
}

/// Global isolated Python CLI tools via `pipx` (`PackageSourceKind::Pipx`).
#[derive(Debug, Default, Clone, Copy)]
pub struct PipxProvider;

impl PipxProvider {
    pub fn new() -> Self {
        Self
    }
}

impl PackageProvider for PipxProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Pipx
    }

    fn requires_elevation(&self, _package_id: &str, _scope: Option<InstallScope>) -> bool {
        false
    }

    async fn is_available(&self) -> bool {
        tokio::task::spawn_blocking(|| resolve_tool_program(ToolId::Pipx))
            .await
            .ok()
            .flatten()
            .is_some()
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let out = run_quiet_tool_query(ToolId::Pipx, "pipx", &["list", "--json"]).await?;
        parse_pipx_list_json(&out)
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let installed = self.list_installed().await?;
        discover_python_updates_from_pypi(&installed, PackageSourceKind::Pipx, PYPI_API_BASE).await
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_python_tool_name(&req.package_id)?;
        let Some((program, fresh_path)) =
            tokio::task::spawn_blocking(|| resolve_tool_program(ToolId::Pipx))
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("pipx".into()).into());
        };
        let target = match req
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(ver) => format!(
                "{pkg}=={}",
                crate::process::validate_package_identifier(ver, "pipx version")?
            ),
            None => pkg.clone(),
        };
        let args = vec!["install".to_string(), target];
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Installing global pipx tool {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "pipx",
            &tx,
            PY_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: format!("pipx install {pkg} failed"),
                detail: tail.join(),
            }
            .into());
        }
        Ok(())
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_python_tool_name(package_id)?;
        let Some((program, fresh_path)) =
            tokio::task::spawn_blocking(|| resolve_tool_program(ToolId::Pipx))
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("pipx".into()).into());
        };
        let args = vec!["upgrade".to_string(), pkg.clone()];
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Upgrading pipx tool {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "pipx",
            &tx,
            PY_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: format!("pipx upgrade {pkg} failed"),
                detail: tail.join(),
            }
            .into());
        }
        Ok(())
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_python_tool_name(package_id)?;
        let Some((program, fresh_path)) =
            tokio::task::spawn_blocking(|| resolve_tool_program(ToolId::Pipx))
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("pipx".into()).into());
        };
        let args = vec!["uninstall".to_string(), pkg.clone()];
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Uninstalling pipx tool {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "pipx",
            &tx,
            PY_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: format!("pipx uninstall {pkg} failed"),
                detail: tail.join(),
            }
            .into());
        }
        Ok(())
    }
}

/// Global isolated Python CLI tools via `uv tool` (`PackageSourceKind::UvTool`).
#[derive(Debug, Default, Clone, Copy)]
pub struct UvToolProvider;

impl UvToolProvider {
    pub fn new() -> Self {
        Self
    }
}

impl PackageProvider for UvToolProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::UvTool
    }

    fn requires_elevation(&self, _package_id: &str, _scope: Option<InstallScope>) -> bool {
        false
    }

    async fn is_available(&self) -> bool {
        tokio::task::spawn_blocking(|| resolve_tool_program(ToolId::Uv))
            .await
            .ok()
            .flatten()
            .is_some()
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let out = run_quiet_tool_query(ToolId::Uv, "uv", &["tool", "list"]).await?;
        Ok(parse_uv_tool_list(&out))
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let installed = self.list_installed().await?;
        discover_python_updates_from_pypi(&installed, PackageSourceKind::UvTool, PYPI_API_BASE)
            .await
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_python_tool_name(&req.package_id)?;
        let Some((program, fresh_path)) =
            tokio::task::spawn_blocking(|| resolve_tool_program(ToolId::Uv))
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("uv".into()).into());
        };
        let target = match req
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(ver) => format!(
                "{pkg}=={}",
                crate::process::validate_package_identifier(ver, "uv tool version")?
            ),
            None => pkg.clone(),
        };
        let args = vec!["tool".into(), "install".into(), target];
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Installing global uv tool {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "uv",
            &tx,
            PY_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: format!("uv tool install {pkg} failed"),
                detail: tail.join(),
            }
            .into());
        }
        Ok(())
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_python_tool_name(package_id)?;
        let Some((program, fresh_path)) =
            tokio::task::spawn_blocking(|| resolve_tool_program(ToolId::Uv))
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("uv".into()).into());
        };
        let args = vec!["tool".into(), "upgrade".into(), pkg.clone()];
        let _ = tx
            .send(ProgressEvent::Status(format!("Upgrading uv tool {pkg}...")))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "uv",
            &tx,
            PY_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: format!("uv tool upgrade {pkg} failed"),
                detail: tail.join(),
            }
            .into());
        }
        Ok(())
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let pkg = validate_python_tool_name(package_id)?;
        let Some((program, fresh_path)) =
            tokio::task::spawn_blocking(|| resolve_tool_program(ToolId::Uv))
                .await
                .ok()
                .flatten()
        else {
            return Err(ProviderError::Unavailable("uv".into()).into());
        };
        let args = vec!["tool".into(), "uninstall".into(), pkg.clone()];
        let _ = tx
            .send(ProgressEvent::Status(format!(
                "Uninstalling uv tool {pkg}..."
            )))
            .await;
        let (status, tail) = run_streaming_provider_command(
            &program,
            &args,
            fresh_path.as_deref(),
            "uv",
            &tx,
            PY_OP_TIMEOUT,
        )
        .await?;
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: status.code(),
                summary: format!("uv tool uninstall {pkg} failed"),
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
    fn validates_python_tool_names() {
        assert_eq!(validate_python_tool_name("ruff").unwrap(), "ruff");
        assert_eq!(validate_python_tool_name("yt-dlp").unwrap(), "yt-dlp");
        assert!(validate_python_tool_name("--upgrade").is_err());
        assert!(validate_python_tool_name("ruff & whoami").is_err());
    }

    #[test]
    fn parses_pipx_json_and_uv_tool_list() {
        let pipx_raw = r#"{
            "pipx_spec_version": "0.1",
            "venvs": {
                "ruff": {
                    "metadata": {
                        "main_package": { "package": "ruff", "package_version": "0.9.1" },
                        "python_version": "Python 3.12.8"
                    }
                }
            }
        }"#;
        let pipx_apps = parse_pipx_list_json(pipx_raw).unwrap();
        assert_eq!(pipx_apps.len(), 1);
        assert_eq!(pipx_apps[0].id, "ruff");
        assert_eq!(pipx_apps[0].installed_version, "0.9.1");
        assert_eq!(pipx_apps[0].source, PackageSourceKind::Pipx);

        let uv_raw = "ruff v0.9.1\n- ruff.exe\nhttpie v3.2.4\n- http.exe\n- https.exe\n";
        let uv_apps = parse_uv_tool_list(uv_raw);
        assert_eq!(uv_apps.len(), 2);
        assert_eq!(uv_apps[0].id, "httpie");
        assert_eq!(uv_apps[0].installed_version, "3.2.4");
        assert_eq!(uv_apps[1].id, "ruff");
        assert_eq!(uv_apps[1].source, PackageSourceKind::UvTool);
    }

    #[tokio::test]
    async fn mocked_pypi_discovers_python_tool_updates() {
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
                    let _ = sock.read(&mut buf).await;
                    let body = r#"{"info":{"version":"0.10.0","yanked":false}}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });

        let installed = parse_uv_tool_list("ruff v0.9.1\n- ruff.exe\n");
        let upds = discover_python_updates_from_pypi(
            &installed,
            PackageSourceKind::UvTool,
            &format!("http://127.0.0.1:{}", addr.port()),
        )
        .await
        .unwrap();
        assert_eq!(upds.len(), 1);
        assert_eq!(upds[0].package_id, "ruff");
        assert_eq!(upds[0].available_version, "0.10.0");
    }
}
