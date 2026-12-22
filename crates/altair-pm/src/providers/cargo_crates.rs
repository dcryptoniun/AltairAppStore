use crate::process::run_streaming_checked;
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
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Semaphore, mpsc};

const CARGO_OP_TIMEOUT: Duration = Duration::from_secs(1800);
const CARGO_BINSTALL_TIMEOUT: Duration = Duration::from_secs(180);
const CRATES_IO_API_BASE: &str = "https://crates.io";

/// Search hit returned by crates.io API search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoCrateHit {
    pub id: String,
    pub version: String,
    pub description: String,
    pub homepage: Option<String>,
}

/// Validates a Rust crate name (`ripgrep`, `bat`, `fd-find`, `cargo_update`).
pub fn validate_cargo_crate_id(raw: &str) -> Result<String, ProviderError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || trimmed.starts_with('-')
        || trimmed.contains("..")
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid crate identifier '{trimmed}'"
        )));
    }
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return Err(ProviderError::InvalidInput(
            "Crate name cannot be empty".into(),
        ));
    };
    if !first.is_ascii_alphabetic()
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(ProviderError::InvalidInput(format!(
            "Invalid crate identifier '{trimmed}'"
        )));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Deserialize)]
struct Crates2File {
    #[serde(default)]
    installs: HashMap<String, serde_json::Value>,
}

/// Parses `%USERPROFILE%\.cargo\.crates2.json` keys formatted as `"<crate> <version> (<source>)"`.
pub fn parse_cargo_crates2_json(raw: &str) -> Result<Vec<InstalledApp>> {
    let parsed: Crates2File = serde_json::from_str(raw).context("Invalid Cargo .crates2.json")?;
    let mut apps = Vec::new();
    for key in parsed.installs.keys() {
        let mut parts = key.split_whitespace();
        let Some(name) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(ver) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        apps.push(InstalledApp {
            id: name.to_string(),
            name: name.to_string(),
            publisher: "Cargo (crates.io)".to_string(),
            installed_version: ver.to_string(),
            available_version: None,
            source: PackageSourceKind::Cargo,
            update_source: None,
            winget_id: None,
            catalog_slug: None,
            install_location: resolve_cargo_bin_dir().map(|p| p.to_string_lossy().into_owned()),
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

fn resolve_cargo_home_dir() -> Option<PathBuf> {
    let env = read_fresh_windows_env();
    if let Some(ch) = env
        .get("CARGO_HOME")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        return Some(PathBuf::from(ch));
    }
    env.get("USERPROFILE")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|p| PathBuf::from(p).join(".cargo"))
}

fn resolve_cargo_bin_dir() -> Option<PathBuf> {
    resolve_cargo_home_dir().map(|h| h.join("bin"))
}

fn resolve_cargo_exe() -> Option<PathBuf> {
    let custom = get_tool_custom_paths();
    let env = read_fresh_windows_env();
    resolve_tool_candidates(ToolId::Cargo, &custom, &env)
        .into_iter()
        .find(|p| p.is_file())
}

fn resolve_cargo_binstall_exe() -> Option<PathBuf> {
    if let Some(bin) = resolve_cargo_bin_dir() {
        let candidate = bin.join(if cfg!(windows) {
            "cargo-binstall.exe"
        } else {
            "cargo-binstall"
        });
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let env = read_fresh_windows_env();
    if let Some(path_var) = env.get("PATH") {
        let exe_name = if cfg!(windows) {
            "cargo-binstall.exe"
        } else {
            "cargo-binstall"
        };
        for dir in std::env::split_paths(path_var) {
            let p = dir.join(exe_name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn build_cargo_install_args(crate_id: &str, version: Option<&str>) -> Vec<String> {
    let mut args = vec![
        "install".to_string(),
        crate_id.to_string(),
        "--locked".to_string(),
    ];
    if let Some(ver) = version.map(str::trim).filter(|v| !v.is_empty()) {
        args.push("--version".to_string());
        args.push(ver.to_string());
    }
    args
}

fn build_cargo_binstall_args(crate_id: &str, version: Option<&str>, force: bool) -> Vec<String> {
    let mut args = vec![
        "binstall".to_string(),
        "-y".to_string(),
        "--locked".to_string(),
    ];
    if force {
        args.push("--force".to_string());
    }
    args.push("--disable-strategies".to_string());
    args.push("compile".to_string());
    if let Some(ver) = version.map(str::trim).filter(|v| !v.is_empty()) {
        args.push("--version".to_string());
        args.push(ver.to_string());
    }
    args.push(crate_id.to_string());
    args
}

fn merged_cargo_path(env: &HashMap<String, String>) -> Option<String> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(bin) = resolve_cargo_bin_dir() {
        dirs.push(bin);
    }
    if let Some(p) = env.get("PATH") {
        for d in std::env::split_paths(p) {
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
    }
    std::env::join_paths(dirs)
        .ok()
        .and_then(|os| os.into_string().ok())
}

async fn try_run_cargo_binstall(
    cargo_exe: &std::path::Path,
    crate_id: &str,
    version: Option<&str>,
    path_env: Option<&str>,
    tx: &mpsc::Sender<ProgressEvent>,
) -> bool {
    let Some(binstall_exe) = resolve_cargo_binstall_exe() else {
        return false;
    };
    let args = build_cargo_binstall_args(crate_id, version, true);
    let _ = tx
        .send(ProgressEvent::LogLine(format!(
            "[cargo] Trying fast prebuilt binary via cargo-binstall for {crate_id}..."
        )))
        .await;

    // On Windows, upgrading `cargo-binstall.exe` directly locks the running binary; stage a temp copy.
    if crate_id.eq_ignore_ascii_case("cargo-binstall") {
        let staged = std::env::temp_dir().join(format!(
            "altair_cargo_binstall_self_{}.exe",
            std::process::id()
        ));
        if tokio::fs::copy(&binstall_exe, &staged).await.is_ok() {
            let ok = run_streaming_checked(
                &staged,
                &args,
                path_env,
                "cargo-binstall",
                tx,
                CARGO_BINSTALL_TIMEOUT,
            )
            .await
            .is_ok();
            let _ = tokio::fs::remove_file(&staged).await;
            return ok;
        }
        return false;
    }

    run_streaming_checked(
        cargo_exe,
        &args,
        path_env,
        "cargo-binstall",
        tx,
        CARGO_BINSTALL_TIMEOUT,
    )
    .await
    .is_ok()
}

async fn install_or_upgrade_cargo_crate(
    crate_id: &str,
    version: Option<&str>,
    tx: mpsc::Sender<ProgressEvent>,
) -> Result<()> {
    let crate_id = validate_cargo_crate_id(crate_id)?;
    let exe = resolve_cargo_exe().ok_or_else(|| ProviderError::Unavailable("Cargo".into()))?;
    let fresh_env = read_fresh_windows_env();
    let path_env = merged_cargo_path(&fresh_env);

    if try_run_cargo_binstall(&exe, &crate_id, version, path_env.as_deref(), &tx).await {
        return Ok(());
    }

    if resolve_cargo_binstall_exe().is_some() {
        let _ = tx
            .send(ProgressEvent::LogLine(format!(
                "[cargo] Prebuilt binary unavailable or skipped for {crate_id}; compiling from source via `cargo install`..."
            )))
            .await;
    }

    let args = build_cargo_install_args(&crate_id, version);
    run_streaming_checked(
        &exe,
        &args,
        path_env.as_deref(),
        "cargo",
        &tx,
        CARGO_OP_TIMEOUT,
    )
    .await
}

#[derive(Debug, Deserialize)]
struct CratesIoSingleResponse {
    #[serde(rename = "crate")]
    krate: CratesIoCrateEntry,
}

#[derive(Debug, Deserialize)]
struct CratesIoSearchResponse {
    #[serde(default)]
    crates: Vec<CratesIoCrateEntry>,
}

#[derive(Debug, Deserialize)]
struct CratesIoCrateEntry {
    id: String,
    #[serde(default)]
    max_stable_version: Option<String>,
    #[serde(default)]
    max_version: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    repository: Option<String>,
}

impl CratesIoCrateEntry {
    fn best_version(&self) -> String {
        self.max_stable_version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(self.max_version.trim())
            .to_string()
    }
}

/// Searches `crates.io` REST API for Rust binary crates.
pub async fn search_cargo_crates(
    client: &reqwest::Client,
    query: &str,
) -> Result<Vec<CargoCrateHit>> {
    search_cargo_crates_with_base(client, CRATES_IO_API_BASE, query).await
}

pub async fn search_cargo_crates_with_base(
    client: &reqwest::Client,
    base_url: &str,
    query: &str,
) -> Result<Vec<CargoCrateHit>> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Ok(Vec::new());
    }
    let mut url =
        reqwest::Url::parse(&format!("{}/api/v1/crates", base_url.trim_end_matches('/')))?;
    url.query_pairs_mut()
        .append_pair("q", trimmed)
        .append_pair("per_page", "20");

    let resp = client
        .get(url)
        .timeout(Duration::from_secs(12))
        .header(
            "User-Agent",
            concat!(
                "Altair-App-Store/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/dcryptoniun/AltairAppStore)"
            ),
        )
        .send()
        .await
        .context("crates.io search failed")?
        .error_for_status()?;
    let body: CratesIoSearchResponse = resp.json().await?;
    Ok(body
        .crates
        .into_iter()
        .map(|c| {
            let ver = c.best_version();
            CargoCrateHit {
                id: c.id,
                version: ver,
                description: c.description.unwrap_or_default().trim().to_string(),
                homepage: c.homepage.or(c.repository),
            }
        })
        .collect())
}

async fn fetch_crates_io_latest_with_base(
    client: &reqwest::Client,
    base_url: &str,
    crate_id: &str,
) -> Result<Option<String>> {
    let url = format!(
        "{}/api/v1/crates/{}",
        base_url.trim_end_matches('/'),
        crate_id.trim()
    );
    let resp = client
        .get(&url)
        .timeout(Duration::from_secs(10))
        .header(
            "User-Agent",
            concat!(
                "Altair-App-Store/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/dcryptoniun/AltairAppStore)"
            ),
        )
        .send()
        .await
        .context("crates.io metadata request failed")?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let body: CratesIoSingleResponse = resp.error_for_status()?.json().await?;
    let ver = body.krate.best_version();
    Ok((!ver.is_empty()).then_some(ver))
}

async fn discover_cargo_updates_with_base(
    installed: &[InstalledApp],
    base_url: &str,
) -> Result<Vec<PackageUpdateInfo>> {
    if installed.is_empty() {
        return Ok(Vec::new());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()?;
    let sem = Arc::new(Semaphore::new(4));
    let mut handles = Vec::with_capacity(installed.len());

    for app in installed {
        let permit = sem.clone();
        let http = client.clone();
        let base = base_url.to_string();
        let id = app.id.clone();
        let cur = app.installed_version.clone();
        handles.push(tokio::spawn(async move {
            let _guard = permit.acquire_owned().await.ok()?;
            let res = fetch_crates_io_latest_with_base(&http, &base, &id).await;
            Some((id, cur, res))
        }));
    }

    let mut updates = Vec::new();
    let mut ok_count = 0usize;
    let mut last_err = None;
    for h in handles {
        if let Ok(Some((id, cur, res))) = h.await {
            match res {
                Ok(opt) => {
                    ok_count += 1;
                    if let Some(latest) = opt
                        && compare_versions_clean(&cur, &latest) == VersionComparison::Newer
                    {
                        updates.push(PackageUpdateInfo {
                            package_id: id.clone(),
                            name: id,
                            current_version: cur,
                            available_version: latest,
                            source: PackageSourceKind::Cargo,
                        });
                    }
                }
                Err(e) => last_err = Some(e),
            }
        }
    }
    if ok_count == 0
        && let Some(err) = last_err
    {
        return Err(err.context("Failed to check Cargo crate updates on crates.io"));
    }
    updates.sort_by_key(|u| u.name.to_ascii_lowercase());
    Ok(updates)
}

/// Rust Cargo global binary crate provider (`~/.cargo/.crates2.json` + crates.io).
#[derive(Debug, Default, Clone)]
pub struct CargoProvider;

impl CargoProvider {
    pub fn new() -> Self {
        Self
    }
}

impl PackageProvider for CargoProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Cargo
    }

    fn requires_elevation(&self, _package_id: &str, _scope: Option<InstallScope>) -> bool {
        false
    }

    async fn is_available(&self) -> bool {
        resolve_cargo_exe().is_some()
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        if resolve_cargo_exe().is_none() {
            return Err(ProviderError::Unavailable("Cargo".into()).into());
        }
        let Some(cargo_home) = resolve_cargo_home_dir() else {
            return Ok(Vec::new());
        };
        let crates2 = cargo_home.join(".crates2.json");
        if !crates2.is_file() {
            return Ok(Vec::new());
        }
        let raw = tokio::fs::read_to_string(&crates2)
            .await
            .with_context(|| format!("Failed to read {}", crates2.display()))?;
        parse_cargo_crates2_json(&raw)
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let installed = self.list_installed().await?;
        discover_cargo_updates_with_base(&installed, CRATES_IO_API_BASE).await
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        install_or_upgrade_cargo_crate(&req.package_id, req.version.as_deref(), tx).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        install_or_upgrade_cargo_crate(package_id, None, tx).await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let crate_id = validate_cargo_crate_id(package_id)?;
        let exe = resolve_cargo_exe().ok_or_else(|| ProviderError::Unavailable("Cargo".into()))?;
        let args = vec!["uninstall".to_string(), crate_id];
        let path_env = read_fresh_windows_env().get("PATH").cloned();
        run_streaming_checked(
            &exe,
            &args,
            path_env.as_deref(),
            "cargo",
            &tx,
            CARGO_OP_TIMEOUT,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_parses_crates2_json() {
        assert_eq!(validate_cargo_crate_id("ripgrep").unwrap(), "ripgrep");
        assert!(validate_cargo_crate_id("--locked").is_err());
        assert!(validate_cargo_crate_id("bad;cmd").is_err());

        let sample = r#"{
            "installs": {
                "ripgrep 14.1.0 (registry+https://github.com/rust-lang/crates.io-index)": { "version_req": null },
                "bat 0.24.0 (registry+https://github.com/rust-lang/crates.io-index)": { "version_req": null }
            }
        }"#;
        let apps = parse_cargo_crates2_json(sample).unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].id, "bat");
        assert_eq!(apps[0].installed_version, "0.24.0");
        assert_eq!(apps[0].source, PackageSourceKind::Cargo);
    }

    #[tokio::test]
    async fn mocked_crates_io_search_and_updates() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.contains("?q=") {
                    r#"{"crates":[{"id":"ripgrep","max_stable_version":"14.1.1","max_version":"14.1.1","description":"fast search","homepage":"https://github.com/BurntSushi/ripgrep"}]}"#
                } else {
                    r#"{"crate":{"id":"ripgrep","max_stable_version":"14.1.1","max_version":"14.1.1"}}"#
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });
        let base = format!("http://127.0.0.1:{}", addr.port());
        let client = reqwest::Client::new();
        let hits = search_cargo_crates_with_base(&client, &base, "ripgrep")
            .await
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].version, "14.1.1");

        let inst = InstalledApp {
            id: "ripgrep".into(),
            name: "ripgrep".into(),
            publisher: "Cargo".into(),
            installed_version: "14.1.0".into(),
            available_version: None,
            source: PackageSourceKind::Cargo,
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
        };
        let upds = discover_cargo_updates_with_base(&[inst], &base)
            .await
            .unwrap();
        assert_eq!(upds.len(), 1);
        assert_eq!(upds[0].available_version, "14.1.1");
    }

    #[test]
    fn cargo_install_and_binstall_arg_builders_preserve_timeout_and_flags() {
        assert!(CARGO_OP_TIMEOUT.as_secs() >= 1800);
        assert_eq!(
            build_cargo_install_args("cargo-binstall", Some("1.17.6")),
            vec![
                "install",
                "cargo-binstall",
                "--locked",
                "--version",
                "1.17.6"
            ]
        );
        assert_eq!(
            build_cargo_binstall_args("ripgrep", None, true),
            vec![
                "binstall",
                "-y",
                "--locked",
                "--force",
                "--disable-strategies",
                "compile",
                "ripgrep"
            ]
        );
    }
}
