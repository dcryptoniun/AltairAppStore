use crate::provider::ProgressEvent;
use crate::self_update::validate_release_asset_url;
use altair_core::{VersionComparison, compare_versions_clean, normalize_version_clean};
use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const GITHUB_API_TIMEOUT: Duration = Duration::from_secs(15);
const GITHUB_ASSET_META_TIMEOUT: Duration = Duration::from_secs(20);
const GITHUB_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const GITHUB_CACHE_TTL: Duration = Duration::from_secs(300);
const GITHUB_CACHE_MAX_ENTRIES: usize = 512;
const MAX_CHECKSUM_BYTES: usize = 512 * 1024;
const MAX_API_JSON_BYTES: usize = 2 * 1024 * 1024;
const MAX_RELEASE_ASSET_BYTES: u64 = 250 * 1024 * 1024;

/// Configuration for GitHub REST API requests (injectable base URL for offline tests + optional PAT).
#[derive(Debug, Clone)]
pub struct GitHubClientConfig {
    pub api_base_url: String,
    pub token: Option<String>,
    pub bypass_cache: bool,
}

impl Default for GitHubClientConfig {
    fn default() -> Self {
        Self {
            api_base_url: "https://api.github.com".to_string(),
            token: None,
            bypass_cache: false,
        }
    }
}

impl GitHubClientConfig {
    /// Builds a read-only config targeting `https://api.github.com` with any saved API PAT.
    pub fn from_saved_credentials() -> Self {
        Self {
            api_base_url: "https://api.github.com".to_string(),
            token: crate::secrets::load_github_token(),
            bypass_cache: false,
        }
    }

    /// Builds a config for Secret Backup Gist uploads using ONLY the dedicated Backup Gist PAT
    /// (never reusing the read-only API/quota token).
    pub fn from_backup_gist_credentials() -> Self {
        Self {
            api_base_url: "https://api.github.com".to_string(),
            token: crate::secrets::load_backup_gist_token(),
            bypass_cache: false,
        }
    }

    pub fn with_bypass_cache(mut self, bypass: bool) -> Self {
        self.bypass_cache = bypass;
        self
    }

    fn base(&self) -> &str {
        self.api_base_url.trim_end_matches('/')
    }
}

/// Snapshot of the latest observed GitHub REST API rate-limit headers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitHubRateLimitStatus {
    pub limit: Option<u32>,
    pub remaining: Option<u32>,
    pub reset_hint: Option<String>,
    pub authenticated: bool,
    pub last_auth_error: Option<String>,
}

#[derive(Debug, Clone)]
struct CachedReleaseEntry {
    etag: Option<String>,
    cached_at: Instant,
    release: GitHubReleaseInfo,
}

static RELEASE_CACHE: OnceLock<Mutex<HashMap<String, CachedReleaseEntry>>> = OnceLock::new();
static RATE_LIMIT_STATE: OnceLock<Mutex<GitHubRateLimitStatus>> = OnceLock::new();

fn release_cache() -> &'static Mutex<HashMap<String, CachedReleaseEntry>> {
    RELEASE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn rate_limit_store() -> &'static Mutex<GitHubRateLimitStatus> {
    RATE_LIMIT_STATE.get_or_init(|| Mutex::new(GitHubRateLimitStatus::default()))
}

/// Clears the in-memory ETag/TTL cache for GitHub release metadata.
pub fn clear_github_release_cache() {
    if let Ok(mut map) = release_cache().lock() {
        map.clear();
    }
}

/// Clears cached GitHub API rate-limit header state (call after saving or removing a PAT).
pub fn reset_github_rate_limit_status() {
    if let Ok(mut guard) = rate_limit_store().lock() {
        *guard = GitHubRateLimitStatus::default();
    }
}

/// Returns the most recently observed GitHub API rate-limit status.
pub fn last_github_rate_limit_status() -> GitHubRateLimitStatus {
    rate_limit_store()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

fn record_github_auth_error(msg: &str) {
    if let Ok(mut guard) = rate_limit_store().lock() {
        guard.authenticated = false;
        guard.last_auth_error = Some(msg.to_string());
    }
}

fn record_rate_limit_headers(headers: &reqwest::header::HeaderMap, token_sent: bool) {
    let limit = headers
        .get("x-ratelimit-limit")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u32>().ok());
    let remaining = headers
        .get("x-ratelimit-remaining")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u32>().ok());
    let reset_hint = rate_limit_hint(headers);
    if (limit.is_some() || remaining.is_some() || reset_hint.is_some())
        && let Ok(mut guard) = rate_limit_store().lock()
    {
        // Only treat the response as PAT-authenticated if GitHub returned an elevated quota (> 60/hr).
        let actual_auth = token_sent && limit.is_none_or(|l| l > 60);
        guard.limit = limit;
        guard.remaining = remaining;
        guard.reset_hint = reset_hint;
        guard.authenticated = actual_auth;
        guard.last_auth_error = None;
    }
}

/// Attaches standard GitHub REST API headers and optional Bearer token from `config`.
pub fn apply_github_auth_headers(
    req: reqwest::RequestBuilder,
    config: &GitHubClientConfig,
) -> reqwest::RequestBuilder {
    apply_github_headers(req, config)
}

/// Records GitHub REST API rate-limit headers observed on an external request.
pub fn record_github_headers_from_response(
    headers: &reqwest::header::HeaderMap,
    config: &GitHubClientConfig,
) {
    let token_sent = config
        .token
        .as_deref()
        .is_some_and(|t| !t.trim().is_empty());
    record_rate_limit_headers(headers, token_sent);
}

#[derive(Debug, Deserialize)]
struct GitHubRateLimitApiResponse {
    resources: GitHubRateLimitResources,
}

#[derive(Debug, Deserialize)]
struct GitHubRateLimitResources {
    core: GitHubRateLimitCore,
}

#[derive(Debug, Deserialize)]
struct GitHubRateLimitCore {
    limit: u32,
    remaining: u32,
    reset: u64,
}

/// Probes `GET /rate_limit` (zero GitHub API quota cost) to immediately verify token validity
/// and refresh remaining quota counters after saving, clearing, or loading credentials.
pub async fn probe_github_rate_limit_with_config(
    client: &reqwest::Client,
    config: &GitHubClientConfig,
) -> Result<GitHubRateLimitStatus> {
    let url = format!("{}/rate_limit", config.base());
    let token_sent = config
        .token
        .as_deref()
        .is_some_and(|t| !t.trim().is_empty());
    let resp = apply_github_headers(client.get(&url), config)
        .send()
        .await
        .context("Failed to query GitHub /rate_limit endpoint")?;

    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        let msg = "GitHub rejected your token (HTTP 401 — invalid or expired)".to_string();
        record_github_auth_error(&msg);
        return Err(anyhow!(msg));
    }

    let headers = resp.headers().clone();
    if !resp.status().is_success() {
        record_rate_limit_headers(&headers, token_sent);
        let status = resp.status();
        return Err(anyhow!("GitHub /rate_limit returned HTTP {status}"));
    }

    let bytes = read_bounded_bytes(resp, MAX_API_JSON_BYTES).await?;
    let parsed: GitHubRateLimitApiResponse = serde_json::from_slice(&bytes)?;
    let core = parsed.resources.core;
    let reset_hint = format_unix_reset_hint(core.reset);
    let actual_auth = token_sent && core.limit > 60;

    let snapshot = GitHubRateLimitStatus {
        limit: Some(core.limit),
        remaining: Some(core.remaining),
        reset_hint,
        authenticated: actual_auth,
        last_auth_error: None,
    };
    if let Ok(mut guard) = rate_limit_store().lock() {
        *guard = snapshot.clone();
    }
    Ok(snapshot)
}

fn format_unix_reset_hint(reset_epoch: u64) -> Option<String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    if reset_epoch <= now {
        return Some("resets now".to_string());
    }
    let mins = (reset_epoch - now).div_ceil(60);
    Some(format!("resets in ~{mins}m"))
}

fn apply_github_headers(
    req: reqwest::RequestBuilder,
    config: &GitHubClientConfig,
) -> reqwest::RequestBuilder {
    let mut b = req
        .timeout(GITHUB_API_TIMEOUT)
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json");
    if let Some(tok) = config
        .token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        b = b.header("Authorization", format!("Bearer {tok}"));
    }
    b
}

/// Latest release information fetched from GitHub Releases API for an app's "What's New" tab.
#[derive(Debug, Clone, Deserialize)]
pub struct GitHubReleaseInfo {
    pub tag_name: String,
    pub name: Option<String>,
    pub body: Option<String>,
    pub html_url: String,
    pub published_at: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Vec<GitHubReleaseAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubReleaseAsset {
    pub name: String,
    pub size: u64,
    pub browser_download_url: String,
}

/// High-level package format detected for a GitHub release Windows asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHubAssetKind {
    Msi,
    Msix,
    InstallerExe,
    PortableZip,
    PortableExe,
}

impl GitHubAssetKind {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Msi => "MSI Installer",
            Self::Msix => "MSIX Package",
            Self::InstallerExe => "EXE Installer",
            Self::PortableZip => "Portable ZIP",
            Self::PortableExe => "Portable EXE",
        }
    }

    pub const fn is_portable(self) -> bool {
        matches!(self, Self::PortableZip | Self::PortableExe)
    }
}

/// Binary installer framework identified inside a downloaded `.exe` asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExeInstallerFlavor {
    InnoSetup,
    Nsis,
    SquirrelOrVelopack,
    WixBurn,
    InstallShield,
    PortableStandalone,
    Unknown,
}

impl ExeInstallerFlavor {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::InnoSetup => "Inno Setup",
            Self::Nsis => "NSIS",
            Self::SquirrelOrVelopack => "Squirrel / Velopack",
            Self::WixBurn => "WiX Burn",
            Self::InstallShield => "InstallShield",
            Self::PortableStandalone => "Portable EXE",
            Self::Unknown => "Standard EXE",
        }
    }
}

/// Persisted metadata receipt written into `%LOCALAPPDATA%\Programs\AltairPortable\<app>\altair-portable.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableAppReceipt {
    pub slug: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub github_repo: String,
    pub exe_path: String,
    pub shortcut_path: Option<String>,
    pub install_dir: String,
    pub installed_at: String,
}

pub const PORTABLE_RECEIPT_FILENAME: &str = "altair-portable.json";

/// Repository match returned by GitHub repository discovery search.
#[derive(Debug, Clone)]
pub struct GitHubRepoSearchHit {
    pub full_name: String,
    pub owner: String,
    pub name: String,
    pub description: String,
    pub stars: u32,
    pub html_url: String,
    pub homepage: Option<String>,
    pub license_spdx: Option<String>,
    pub topics: Vec<String>,
}

/// Comprehensive diagnostic & update outcome for a linked GitHub repository.
#[derive(Debug, Clone)]
pub enum GitHubCheckOutcome {
    UpdateAvailable {
        latest_version: String,
        release: GitHubReleaseInfo,
        asset: Option<GitHubReleaseAsset>,
        sha256: Option<(String, String)>,
    },
    UpToDate {
        current_version: String,
        latest_version: String,
        release: GitHubReleaseInfo,
    },
    UnknownInstalledVersion {
        latest_version: String,
        release: GitHubReleaseInfo,
        asset: Option<GitHubReleaseAsset>,
    },
    PrereleaseOnly {
        latest_tag: String,
        release: GitHubReleaseInfo,
    },
    NoReleasesPublished,
    RepoNotFound,
    RateLimited {
        reset_hint: Option<String>,
    },
    NoCompatibleWindowsAsset {
        latest_version: String,
        release: GitHubReleaseInfo,
    },
}

#[derive(Debug, Deserialize)]
struct GitHubSearchApiResponse {
    #[serde(default)]
    items: Vec<GitHubSearchApiRepo>,
}

#[derive(Debug, Deserialize)]
struct GitHubSearchApiRepo {
    full_name: String,
    name: String,
    owner: GitHubSearchApiOwner,
    description: Option<String>,
    stargazers_count: u32,
    html_url: String,
    homepage: Option<String>,
    license: Option<GitHubSearchApiLicense>,
    #[serde(default)]
    topics: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubSearchApiOwner {
    login: String,
}

#[derive(Debug, Deserialize)]
struct GitHubSearchApiLicense {
    spdx_id: Option<String>,
}

fn rate_limit_hint(headers: &reqwest::header::HeaderMap) -> Option<String> {
    let remaining = headers
        .get("x-ratelimit-remaining")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());
    if remaining == Some(0) || headers.contains_key("retry-after") {
        if let Some(secs) = headers
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
        {
            return Some(format!("Retry after {secs}s"));
        }
        if let Some(reset_epoch) = headers
            .get("x-ratelimit-reset")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<i64>().ok())
            && let Some(dt) = chrono::DateTime::from_timestamp(reset_epoch, 0)
        {
            let local = dt.with_timezone(&chrono::Local);
            return Some(format!("Resets around {}", local.format("%H:%M")));
        }
    }
    None
}

async fn read_bounded_bytes(mut resp: reqwest::Response, max_bytes: usize) -> Result<Vec<u8>> {
    if let Some(len) = resp.content_length()
        && len > max_bytes as u64
    {
        return Err(anyhow!(
            "Response exceeds size limit ({len} > {max_bytes} bytes)"
        ));
    }
    let mut buf = Vec::with_capacity(
        resp.content_length()
            .map(|l| (l as usize).min(max_bytes))
            .unwrap_or(16 * 1024),
    );
    while let Some(chunk) = resp.chunk().await? {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(anyhow!("Response exceeded {max_bytes} byte cap"));
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

/// Fetches a small text/checksum document from a trusted GitHub release host, verifying BOTH the
/// initial URL and the final post-redirect URL and enforcing `max_bytes`.
pub async fn fetch_trusted_release_bytes(
    client: &reqwest::Client,
    url: &str,
    max_bytes: usize,
) -> Result<Vec<u8>> {
    let initial = validate_release_asset_url(url)?;
    let resp = client
        .get(initial)
        .timeout(GITHUB_ASSET_META_TIMEOUT)
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await
        .context("Failed to fetch trusted release metadata asset")?
        .error_for_status()
        .context("GitHub release metadata returned HTTP error")?;
    validate_release_asset_url(resp.url().as_str())?;
    read_bounded_bytes(resp, max_bytes).await
}

/// Searches public GitHub repositories via GitHub REST API (works without `git.exe`).
pub async fn search_github_repositories(
    client: &reqwest::Client,
    query: &str,
) -> Result<Vec<GitHubRepoSearchHit>> {
    search_github_repositories_with_config(
        client,
        query,
        &GitHubClientConfig::from_saved_credentials(),
    )
    .await
}

/// Configurable variant of [`search_github_repositories`] supporting optional PAT and mocked base URLs.
pub async fn search_github_repositories_with_config(
    client: &reqwest::Client,
    query: &str,
    config: &GitHubClientConfig,
) -> Result<Vec<GitHubRepoSearchHit>> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Ok(Vec::new());
    }
    let mut url = reqwest::Url::parse(&format!("{}/search/repositories", config.base()))?;
    url.query_pairs_mut()
        .append_pair("q", &format!("{trimmed} in:name,description"))
        .append_pair("sort", "stars")
        .append_pair("order", "desc")
        .append_pair("per_page", "15");

    let resp = apply_github_headers(client.get(url), config)
        .send()
        .await
        .context("GitHub repository search request failed")?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        let msg = "GitHub rejected your token (HTTP 401 — invalid or expired)".to_string();
        record_github_auth_error(&msg);
        return Err(anyhow!(msg));
    }
    record_rate_limit_headers(resp.headers(), config.token.is_some());

    let status = resp.status();
    if matches!(
        status,
        reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS
    ) {
        let hint = rate_limit_hint(resp.headers()).unwrap_or_else(|| "Try again shortly".into());
        return Err(anyhow!("GitHub API rate limit reached ({hint})"));
    }
    let ok_resp = resp.error_for_status()?;
    let bytes = read_bounded_bytes(ok_resp, MAX_API_JSON_BYTES).await?;
    let parsed: GitHubSearchApiResponse = serde_json::from_slice(&bytes)?;
    Ok(parsed
        .items
        .into_iter()
        .map(|repo| GitHubRepoSearchHit {
            full_name: repo.full_name,
            owner: repo.owner.login,
            name: repo.name,
            description: repo.description.unwrap_or_default(),
            stars: repo.stargazers_count,
            html_url: repo.html_url,
            homepage: repo.homepage.filter(|h| !h.trim().is_empty()),
            license_spdx: repo
                .license
                .and_then(|l| l.spdx_id)
                .filter(|id| !id.eq_ignore_ascii_case("NOASSERTION")),
            topics: repo.topics,
        })
        .collect())
}

/// Fetches up to `per_page` non-draft releases for `owner/repo`.
pub async fn fetch_github_releases(
    client: &reqwest::Client,
    repo: &str,
    per_page: usize,
) -> Result<Vec<GitHubReleaseInfo>> {
    fetch_github_releases_with_config(
        client,
        repo,
        per_page,
        &GitHubClientConfig::from_saved_credentials(),
    )
    .await
}

/// Configurable variant of [`fetch_github_releases`].
pub async fn fetch_github_releases_with_config(
    client: &reqwest::Client,
    repo: &str,
    per_page: usize,
    config: &GitHubClientConfig,
) -> Result<Vec<GitHubReleaseInfo>> {
    let clean_repo = altair_core::AltairSettings::parse_github_repo_slug(repo)
        .ok_or_else(|| anyhow!("Invalid GitHub repository slug: {repo}"))?;
    let count = per_page.clamp(1, 30);
    let url = format!(
        "{}/repos/{clean_repo}/releases?per_page={count}",
        config.base()
    );
    let resp = apply_github_headers(client.get(&url), config)
        .send()
        .await
        .context("Failed to reach GitHub Releases API")?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        let msg = "GitHub rejected your token (HTTP 401 — invalid or expired)".to_string();
        record_github_auth_error(&msg);
        return Err(anyhow!(msg));
    }
    record_rate_limit_headers(resp.headers(), config.token.is_some());

    if matches!(
        resp.status(),
        reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS
    ) {
        let hint = rate_limit_hint(resp.headers()).unwrap_or_else(|| "Rate limited".into());
        return Err(anyhow!("GitHub API rate limit reached ({hint})"));
    }
    let ok_resp = resp.error_for_status()?;
    let bytes = read_bounded_bytes(ok_resp, MAX_API_JSON_BYTES).await?;
    let releases: Vec<GitHubReleaseInfo> = serde_json::from_slice(&bytes)?;
    Ok(releases.into_iter().filter(|r| !r.draft).collect())
}

/// Fetches a specific GitHub release by tag (trying exact `/releases/tags/{tag}` and normalized version fallback).
pub async fn fetch_release_by_tag(
    client: &reqwest::Client,
    repo: &str,
    tag_or_version: &str,
) -> Result<GitHubReleaseInfo> {
    fetch_release_by_tag_with_config(
        client,
        repo,
        tag_or_version,
        &GitHubClientConfig::from_saved_credentials(),
    )
    .await
}

/// Configurable variant of [`fetch_release_by_tag`].
pub async fn fetch_release_by_tag_with_config(
    client: &reqwest::Client,
    repo: &str,
    tag_or_version: &str,
    config: &GitHubClientConfig,
) -> Result<GitHubReleaseInfo> {
    let clean_repo = altair_core::AltairSettings::parse_github_repo_slug(repo)
        .ok_or_else(|| anyhow!("Invalid GitHub repository slug: {repo}"))?;
    let wanted = tag_or_version.trim();
    if wanted.is_empty() {
        return fetch_latest_release_with_config(client, &clean_repo, config).await;
    }
    if wanted == "."
        || wanted == ".."
        || wanted
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '/' | '\\' | '?' | '#'))
    {
        return Err(anyhow!("Invalid release tag or version: {wanted}"));
    }

    let mut direct_url = reqwest::Url::parse(&format!(
        "{}/repos/{clean_repo}/releases/tags",
        config.base()
    ))
    .context("Invalid GitHub API base URL")?;
    direct_url
        .path_segments_mut()
        .map_err(|_| anyhow!("GitHub API base URL cannot be a base"))?
        .push(wanted);
    let resp = apply_github_headers(client.get(direct_url), config)
        .send()
        .await
        .context("Failed to reach GitHub Releases API")?;
    record_rate_limit_headers(
        resp.headers(),
        config
            .token
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty()),
    );

    if matches!(
        resp.status(),
        reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS
    ) {
        let hint = rate_limit_hint(resp.headers()).unwrap_or_else(|| "Rate limited".into());
        return Err(anyhow!("GitHub API rate limit reached ({hint})"));
    }
    if resp.status().is_success() {
        let bytes = read_bounded_bytes(resp, MAX_API_JSON_BYTES).await?;
        let info: GitHubReleaseInfo = serde_json::from_slice(&bytes)?;
        if !info.draft {
            return Ok(info);
        }
    }

    let wanted_norm = normalize_version_display(wanted);
    let releases = fetch_github_releases_with_config(client, &clean_repo, 20, config).await?;
    releases
        .into_iter()
        .find(|r| {
            r.tag_name.eq_ignore_ascii_case(wanted)
                || normalize_version_display(&r.tag_name).eq_ignore_ascii_case(&wanted_norm)
        })
        .ok_or_else(|| anyhow!("GitHub release '{wanted}' was not found for {clean_repo}"))
}

/// Fetches the latest GitHub release notes and Windows installer assets for `owner/repo`.
pub async fn fetch_latest_release(
    client: &reqwest::Client,
    repo: &str,
) -> Result<GitHubReleaseInfo> {
    fetch_latest_release_with_config(client, repo, &GitHubClientConfig::from_saved_credentials())
        .await
}

/// Configurable variant of [`fetch_latest_release`].
pub async fn fetch_latest_release_with_config(
    client: &reqwest::Client,
    repo: &str,
    config: &GitHubClientConfig,
) -> Result<GitHubReleaseInfo> {
    let clean_repo = altair_core::AltairSettings::parse_github_repo_slug(repo)
        .ok_or_else(|| anyhow!("Invalid GitHub repository slug: {repo}"))?;
    let url = format!("{}/repos/{clean_repo}/releases/latest", config.base());
    let resp = apply_github_headers(client.get(&url), config)
        .send()
        .await
        .context("Failed to reach GitHub Releases API")?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        let msg = "GitHub rejected your token (HTTP 401 — invalid or expired)".to_string();
        record_github_auth_error(&msg);
        return Err(anyhow!(msg));
    }
    record_rate_limit_headers(resp.headers(), config.token.is_some());

    if matches!(
        resp.status(),
        reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS
    ) {
        let hint = rate_limit_hint(resp.headers()).unwrap_or_else(|| "Rate limited".into());
        return Err(anyhow!("GitHub API rate limit reached ({hint})"));
    }

    let latest_candidate = if resp.status() == reqwest::StatusCode::NOT_FOUND {
        None
    } else {
        let ok_resp = resp.error_for_status()?;
        let bytes = read_bounded_bytes(ok_resp, MAX_API_JSON_BYTES).await?;
        let info: GitHubReleaseInfo = serde_json::from_slice(&bytes)?;
        if pick_windows_asset(&info).is_some() {
            return Ok(info);
        }
        Some(info)
    };

    if let Ok(releases) = fetch_github_releases_with_config(client, &clean_repo, 10, config).await {
        if let Some(stable_win) = releases
            .iter()
            .find(|r| !r.prerelease && pick_windows_asset(r).is_some())
            .cloned()
        {
            return Ok(stable_win);
        }
        if let Some(pre_win) = releases
            .iter()
            .find(|r| pick_windows_asset(r).is_some())
            .cloned()
        {
            return Ok(pre_win);
        }
        if let Some(info) = latest_candidate {
            return Ok(info);
        }
        if let Some(first) = releases.into_iter().next() {
            return Ok(first);
        }
    }

    latest_candidate.ok_or_else(|| anyhow!("No published GitHub releases found for {clean_repo}"))
}

/// Checks a linked GitHub repository against `installed_version`, diagnosing every failure or
/// partial state using saved credentials + conditional `ETag`/TTL caching.
pub async fn check_github_repo_update(
    client: &reqwest::Client,
    repo: &str,
    installed_version: &str,
) -> Result<GitHubCheckOutcome> {
    check_github_repo_update_with_config(
        client,
        repo,
        installed_version,
        &GitHubClientConfig::from_saved_credentials(),
    )
    .await
}

/// Configurable variant of [`check_github_repo_update`] with `ETag`/`If-None-Match` caching,
/// injectable base URL for offline tests, and optional GitHub PAT authentication.
pub async fn check_github_repo_update_with_config(
    client: &reqwest::Client,
    repo: &str,
    installed_version: &str,
    config: &GitHubClientConfig,
) -> Result<GitHubCheckOutcome> {
    check_github_repo_update_with_options(client, repo, installed_version, None, config).await
}

/// Evaluates an already-fetched [`GitHubReleaseInfo`] against `installed_version`, using optional
/// catalog [`altair_core::GitHubAssetHints`] for deterministic Windows asset selection.
pub async fn evaluate_github_release_for_installed(
    client: &reqwest::Client,
    release: &GitHubReleaseInfo,
    installed_version: &str,
    asset_hints: Option<&altair_core::GitHubAssetHints>,
) -> Result<GitHubCheckOutcome> {
    evaluate_release_against_installed_with_hints(client, release, installed_version, asset_hints)
        .await
}

/// Full GitHub update check with ETag/TTL caching, asset hints, PAT support, and 401 diagnostics.
pub async fn check_github_repo_update_with_options(
    client: &reqwest::Client,
    repo: &str,
    installed_version: &str,
    asset_hints: Option<&altair_core::GitHubAssetHints>,
    config: &GitHubClientConfig,
) -> Result<GitHubCheckOutcome> {
    let clean_repo = altair_core::AltairSettings::parse_github_repo_slug(repo)
        .ok_or_else(|| anyhow!("Invalid GitHub repository slug: {repo}"))?;
    let cache_key = format!("{}|{}", config.base(), clean_repo.to_ascii_lowercase());

    let cached_entry = if !config.bypass_cache {
        release_cache()
            .lock()
            .ok()
            .and_then(|map| map.get(&cache_key).cloned())
    } else {
        None
    };

    if let Some(entry) = &cached_entry
        && entry.cached_at.elapsed() < GITHUB_CACHE_TTL
    {
        return evaluate_release_against_installed_with_hints(
            client,
            &entry.release,
            installed_version,
            asset_hints,
        )
        .await;
    }

    let latest_url = format!("{}/repos/{clean_repo}/releases/latest", config.base());
    let mut req = apply_github_headers(client.get(&latest_url), config);
    if let Some(entry) = &cached_entry
        && let Some(etag) = entry.etag.as_deref()
    {
        req = req.header("If-None-Match", etag);
    }

    let resp = req
        .send()
        .await
        .context("Failed to contact GitHub Releases API")?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        let msg = "GitHub rejected your token (HTTP 401 — invalid or expired)".to_string();
        record_github_auth_error(&msg);
        return Err(anyhow!(msg));
    }
    record_rate_limit_headers(resp.headers(), config.token.is_some());

    if resp.status() == reqwest::StatusCode::NOT_MODIFIED
        && let Some(mut entry) = cached_entry
    {
        entry.cached_at = Instant::now();
        if let Ok(mut map) = release_cache().lock() {
            map.insert(cache_key, entry.clone());
        }
        return evaluate_release_against_installed_with_hints(
            client,
            &entry.release,
            installed_version,
            asset_hints,
        )
        .await;
    }

    if matches!(
        resp.status(),
        reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS
    ) {
        return Ok(GitHubCheckOutcome::RateLimited {
            reset_hint: rate_limit_hint(resp.headers()),
        });
    }

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        let repo_check = apply_github_headers(
            client.get(format!("{}/repos/{clean_repo}", config.base())),
            config,
        )
        .send()
        .await;
        if let Ok(r) = repo_check {
            record_rate_limit_headers(r.headers(), config.token.is_some());
            if r.status() == reqwest::StatusCode::NOT_FOUND {
                return Ok(GitHubCheckOutcome::RepoNotFound);
            }
        }

        let list_resp = apply_github_headers(
            client.get(format!(
                "{}/repos/{clean_repo}/releases?per_page=3",
                config.base()
            )),
            config,
        )
        .send()
        .await;
        if let Ok(lr) = list_resp {
            record_rate_limit_headers(lr.headers(), config.token.is_some());
            if lr.status().is_success()
                && let Ok(bytes) = read_bounded_bytes(lr, MAX_API_JSON_BYTES).await
                && let Ok(releases) = serde_json::from_slice::<Vec<GitHubReleaseInfo>>(&bytes)
                && let Some(first) = releases.into_iter().find(|r| !r.draft)
            {
                return Ok(GitHubCheckOutcome::PrereleaseOnly {
                    latest_tag: first.tag_name.clone(),
                    release: first,
                });
            }
        }
        return Ok(GitHubCheckOutcome::NoReleasesPublished);
    }

    let etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let ok_resp = resp.error_for_status()?;
    let bytes = read_bounded_bytes(ok_resp, MAX_API_JSON_BYTES).await?;
    let release: GitHubReleaseInfo = serde_json::from_slice(&bytes)?;

    if let Ok(mut map) = release_cache().lock() {
        if map.len() >= GITHUB_CACHE_MAX_ENTRIES {
            map.clear();
        }
        map.insert(
            cache_key,
            CachedReleaseEntry {
                etag,
                cached_at: Instant::now(),
                release: release.clone(),
            },
        );
    }

    evaluate_release_against_installed_with_hints(client, &release, installed_version, asset_hints)
        .await
}

async fn evaluate_release_against_installed_with_hints(
    client: &reqwest::Client,
    release: &GitHubReleaseInfo,
    installed_version: &str,
    asset_hints: Option<&altair_core::GitHubAssetHints>,
) -> Result<GitHubCheckOutcome> {
    let latest_version = normalize_version_display(&release.tag_name);
    let asset =
        pick_windows_asset_with_hints(release, altair_core::TargetArch::Auto, false, asset_hints)
            .cloned();

    let clean_installed = installed_version.trim();
    if clean_installed.is_empty() {
        return Ok(GitHubCheckOutcome::UnknownInstalledVersion {
            latest_version,
            release: release.clone(),
            asset,
        });
    }

    if is_version_newer_loose(clean_installed, &release.tag_name) {
        if asset.is_none() {
            return Ok(GitHubCheckOutcome::NoCompatibleWindowsAsset {
                latest_version,
                release: release.clone(),
            });
        }
        let sha256 = if let Some(a) = &asset {
            resolve_release_asset_sha256(client, release, a).await
        } else {
            None
        };
        return Ok(GitHubCheckOutcome::UpdateAvailable {
            latest_version,
            release: release.clone(),
            asset,
            sha256,
        });
    }

    Ok(GitHubCheckOutcome::UpToDate {
        current_version: normalize_version_display(clean_installed),
        latest_version,
        release: release.clone(),
    })
}

fn normalize_version_display(raw: &str) -> String {
    normalize_version_clean(raw)
}

/// Compares two version/tag strings (`v1.2.3` vs `1.2.4`, `2.0` vs `2.0.1`, `app-v1.2.3`),
/// using SemVer precedence and returning `false` for incomparable non-SemVer tags.
pub fn is_version_newer_loose(installed: &str, candidate: &str) -> bool {
    compare_versions_clean(installed, candidate) == VersionComparison::Newer
}

/// Streams a GitHub release asset over HTTPS into `dest_dir`, validating initial and final hosts,
/// enforcing `MAX_RELEASE_ASSET_BYTES`, and verifying `expected_sha256` when provided.
pub async fn download_github_release_asset(
    client: &reqwest::Client,
    asset: &GitHubReleaseAsset,
    dest_dir: &Path,
    expected_sha256: Option<&str>,
) -> Result<PathBuf> {
    download_github_release_asset_with_progress(client, asset, dest_dir, expected_sha256, None)
        .await
}

/// Streaming variant of [`download_github_release_asset`] that emits bounded download percentage
/// and MB/s speed updates to `progress_tx` and retries once on transient stream errors.
pub async fn download_github_release_asset_with_progress(
    client: &reqwest::Client,
    asset: &GitHubReleaseAsset,
    dest_dir: &Path,
    expected_sha256: Option<&str>,
    progress_tx: Option<&tokio::sync::mpsc::Sender<ProgressEvent>>,
) -> Result<PathBuf> {
    let initial = validate_release_asset_url(&asset.browser_download_url)?;
    fs::create_dir_all(dest_dir)?;

    let safe_name = Path::new(&asset.name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty() && *n != "." && *n != "..")
        .ok_or_else(|| anyhow!("Invalid release asset filename: {}", asset.name))?;
    let part_path = dest_dir.join(format!("{safe_name}.part"));
    let final_path = dest_dir.join(safe_name);

    let mut last_err: Option<anyhow::Error> = None;
    for attempt in 0..2 {
        let download_res: Result<()> = async {
            let mut resp = client
                .get(initial.clone())
                .timeout(GITHUB_DOWNLOAD_TIMEOUT)
                .header(
                    "User-Agent",
                    concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
                )
                .send()
                .await
                .context("Failed to connect to GitHub release asset URL")?
                .error_for_status()
                .context("GitHub release download returned HTTP error")?;
            validate_release_asset_url(resp.url().as_str())?;

            let expected_len = resp
                .content_length()
                .or_else(|| (asset.size > 0).then_some(asset.size));
            if let Some(len) = expected_len
                && len > MAX_RELEASE_ASSET_BYTES
            {
                return Err(anyhow!(
                    "Asset exceeds size limit ({len} > {MAX_RELEASE_ASSET_BYTES} bytes)"
                ));
            }

            let mut hasher = Sha256::new();
            let mut out = fs::File::create(&part_path)?;
            let mut total = 0u64;
            let started = Instant::now();
            let mut last_emit = started;

            while let Some(chunk) = resp.chunk().await? {
                total = total.saturating_add(chunk.len() as u64);
                if total > MAX_RELEASE_ASSET_BYTES {
                    return Err(anyhow!(
                        "Asset download exceeded {MAX_RELEASE_ASSET_BYTES} bytes limit"
                    ));
                }
                out.write_all(&chunk)?;
                hasher.update(&chunk);

                if let Some(tx) = progress_tx
                    && last_emit.elapsed() >= Duration::from_millis(200)
                {
                    last_emit = Instant::now();
                    let secs = started.elapsed().as_secs_f64().max(0.05);
                    let mbps = (total as f64 / (1024.0 * 1024.0)) / secs;
                    let pct = expected_len
                        .filter(|l| *l > 0)
                        .map(|l| 10.0 + ((total as f32 / l as f32) * 65.0))
                        .unwrap_or(40.0);
                    let _ = tx.try_send(ProgressEvent::bounded_progress(pct, Some(mbps as f32)));
                }
            }
            out.flush()?;
            out.sync_all()?;

            if total == 0 {
                return Err(anyhow!("Downloaded GitHub release asset is empty"));
            }
            if let Some(len) = expected_len
                && len > 0
                && total != len
            {
                return Err(anyhow!(
                    "Downloaded asset size mismatch for {safe_name}: expected {len} bytes, got {total} bytes"
                ));
            }
            if let Some(expected) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
                let actual = hex::encode(hasher.finalize());
                if !actual.eq_ignore_ascii_case(expected) {
                    return Err(anyhow!(
                        "SHA-256 verification failed for {safe_name}: expected {expected}, got {actual}"
                    ));
                }
            }
            if let Some(tx) = progress_tx {
                let _ = tx.try_send(ProgressEvent::bounded_progress(75.0, None));
            }
            Ok(())
        }
        .await;

        match download_res {
            Ok(()) => {
                if let Err(err) = altair_core::atomic_replace_file(&part_path, &final_path) {
                    let _ = fs::remove_file(&part_path);
                    return Err(err.into());
                }
                return Ok(final_path);
            }
            Err(err) => {
                let _ = fs::remove_file(&part_path);
                let msg = err.to_string().to_ascii_lowercase();
                let is_checksum_or_cap =
                    msg.contains("sha-256") || msg.contains("exceeds size limit");
                last_err = Some(err);
                if attempt == 0 && !is_checksum_or_cap {
                    if let Some(tx) = progress_tx {
                        let _ = tx
                            .send(ProgressEvent::LogLine(format!(
                                "[github] Retrying download of {safe_name} after transient error..."
                            )))
                            .await;
                    }
                    tokio::time::sleep(Duration::from_millis(600)).await;
                    continue;
                }
                break;
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow!("GitHub asset download failed")))
}

/// Safely extracts a portable GitHub `.zip` archive into `extract_dir` while guarding against
/// Zip Slip (`enclosed_name`), symlinks/reparse points, excessive entry counts, and Zip Bombs
/// (measuring *actual* decompressed bytes written rather than trusting ZIP header sizes).
pub fn extract_github_portable_zip(zip_path: &Path, extract_dir: &Path) -> Result<usize> {
    extract_github_portable_zip_preserving(zip_path, extract_dir, &[])
        .map(|report| report.extracted_files)
}

/// Safely extracts a portable GitHub `.zip` archive into `extract_dir` while preserving
/// any pre-existing user data/config files matching `preserve_patterns` (and always preserving
/// Altair's own `altair-portable.json` receipt file when present).
pub fn extract_github_portable_zip_preserving(
    zip_path: &Path,
    extract_dir: &Path,
    preserve_patterns: &[String],
) -> Result<crate::drive_scanner::PortableExtractReport> {
    use std::io::Read as _;

    const MAX_PORTABLE_EXTRACT_BYTES: u64 = 500 * 1024 * 1024;
    const MAX_PORTABLE_ENTRIES: usize = 10_000;

    let file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    if archive.len() > MAX_PORTABLE_ENTRIES {
        return Err(anyhow!(
            "Portable archive exceeds safe entry limit ({} > {MAX_PORTABLE_ENTRIES})",
            archive.len()
        ));
    }
    fs::create_dir_all(extract_dir)?;
    let canon_root = fs::canonicalize(extract_dir)?;
    let mut total_bytes = 0u64;
    let mut extracted = 0usize;
    let mut preserved = 0usize;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        // Reject symlinks (both zip-rs flag and POSIX mode bits).
        if entry.is_symlink()
            || entry
                .unix_mode()
                .is_some_and(|mode| (mode & 0o170000) == 0o120000)
        {
            return Err(anyhow!(
                "Portable archive contains forbidden symlink entry: {}",
                entry
                    .name()
                    .unwrap_or(std::borrow::Cow::Borrowed("<invalid>"))
            ));
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let remaining = MAX_PORTABLE_EXTRACT_BYTES.saturating_sub(total_bytes);
        if remaining == 0 {
            return Err(anyhow!(
                "Portable archive exceeds 500 MB safe extraction cap"
            ));
        }
        let target = canon_root.join(&enclosed);
        if target.exists() {
            let is_receipt = enclosed
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(PORTABLE_RECEIPT_FILENAME));
            if is_receipt
                || crate::drive_scanner::match_data_preserve_pattern(&enclosed, preserve_patterns)
            {
                preserved += 1;
                continue;
            }
        }
        if let Some(parent) = target.parent() {
            // Walk ancestors from canon_root downward to ensure no pre-existing symlink/junction.
            if let Ok(rel_parent) = parent.strip_prefix(&canon_root) {
                let mut cur = canon_root.clone();
                for comp in rel_parent.components() {
                    cur.push(comp);
                    if let Ok(meta) = fs::symlink_metadata(&cur) {
                        if meta.file_type().is_symlink() {
                            return Err(anyhow!(
                                "Refusing to extract through symlink directory: {}",
                                cur.display()
                            ));
                        }
                        #[cfg(windows)]
                        {
                            use std::os::windows::fs::MetadataExt as _;
                            if (meta.file_attributes() & 0x0400) != 0 {
                                return Err(anyhow!(
                                    "Refusing to extract through reparse point directory: {}",
                                    cur.display()
                                ));
                            }
                        }
                    } else {
                        fs::create_dir(&cur)?;
                    }
                }
            } else {
                return Err(anyhow!("Archive entry escapes target extraction directory"));
            }
        }
        if let Ok(meta) = fs::symlink_metadata(&target) {
            if meta.file_type().is_symlink() {
                return Err(anyhow!(
                    "Refusing to overwrite symlink during archive extraction: {}",
                    target.display()
                ));
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt as _;
                if (meta.file_attributes() & 0x0400) != 0 {
                    return Err(anyhow!(
                        "Refusing to overwrite reparse point during archive extraction: {}",
                        target.display()
                    ));
                }
            }
        }
        let mut out = fs::File::create(&target)?;
        let mut limited = entry.take(remaining.saturating_add(1));
        let written = std::io::copy(&mut limited, &mut out)?;
        if written > remaining {
            drop(out);
            let _ = fs::remove_file(&target);
            return Err(anyhow!(
                "Portable archive exceeds 500 MB safe extraction cap"
            ));
        }
        total_bytes = total_bytes.saturating_add(written);
        extracted += 1;
    }
    Ok(crate::drive_scanner::PortableExtractReport {
        extracted_files: extracted,
        preserved_files: preserved,
        total_bytes,
    })
}

/// Secret GitHub Gist metadata returned after creating or updating an installed-package backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadedBackupGist {
    pub id: String,
    pub html_url: String,
}

#[derive(Debug, Deserialize)]
struct GitHubGistResp {
    id: String,
    html_url: String,
}

/// Uploads or updates a secret GitHub Gist containing installed-app backup files (`filename -> content`).
/// Requires a saved GitHub PAT with `gist` permission.
pub async fn upload_backup_gist(
    client: &reqwest::Client,
    existing_gist_id: Option<&str>,
    description: &str,
    files: Vec<(String, String)>,
) -> Result<UploadedBackupGist> {
    let cfg = GitHubClientConfig::from_backup_gist_credentials();
    upload_backup_gist_with_config(client, &cfg, existing_gist_id, description, files).await
}

pub async fn upload_backup_gist_with_config(
    client: &reqwest::Client,
    config: &GitHubClientConfig,
    existing_gist_id: Option<&str>,
    description: &str,
    files: Vec<(String, String)>,
) -> Result<UploadedBackupGist> {
    let Some(token) = config
        .token
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    else {
        return Err(anyhow!(
            "Cloud Gist backup requires a dedicated GitHub Backup Gist token (with Gist read/write permission) saved in Settings → Backup."
        ));
    };
    if files.is_empty() {
        return Err(anyhow!("Backup Gist upload requires at least one file."));
    }
    let mut file_map = serde_json::Map::new();
    for (fname, content) in files {
        file_map.insert(fname, serde_json::json!({ "content": content }));
    }
    let body = serde_json::json!({
        "description": description,
        "public": false,
        "files": serde_json::Value::Object(file_map),
    });
    let base = config.base();
    let clean_existing = existing_gist_id
        .map(str::trim)
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()));

    let resp = if let Some(gist_id) = clean_existing {
        let patch_req = client
            .patch(format!("{base}/gists/{gist_id}"))
            .timeout(GITHUB_API_TIMEOUT)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "AltairAppStore")
            .header("Authorization", format!("Bearer {token}"))
            .json(&body);
        let r = patch_req
            .send()
            .await
            .context("Failed to update GitHub backup Gist")?;
        if r.status() == reqwest::StatusCode::NOT_FOUND {
            // Existing gist ID was deleted remotely — create a fresh secret gist cleanly.
            client
                .post(format!("{base}/gists"))
                .timeout(GITHUB_API_TIMEOUT)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .header("User-Agent", "AltairAppStore")
                .header("Authorization", format!("Bearer {token}"))
                .json(&body)
                .send()
                .await
                .context("Failed to create GitHub backup Gist")?
        } else {
            r
        }
    } else {
        client
            .post(format!("{base}/gists"))
            .timeout(GITHUB_API_TIMEOUT)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "AltairAppStore")
            .header("Authorization", format!("Bearer {token}"))
            .json(&body)
            .send()
            .await
            .context("Failed to create GitHub backup Gist")?
    };

    if matches!(
        resp.status(),
        reqwest::StatusCode::UNAUTHORIZED
            | reqwest::StatusCode::FORBIDDEN
            | reqwest::StatusCode::NOT_FOUND
    ) {
        return Err(anyhow!(
            "GitHub rejected backup Gist upload ({}). Ensure your PAT is valid and has Gists read/write permission.",
            resp.status()
        ));
    }
    let parsed: GitHubGistResp = resp.error_for_status()?.json().await?;
    Ok(UploadedBackupGist {
        id: parsed.id,
        html_url: parsed.html_url,
    })
}

mod installer;
mod portable;
pub use installer::*;
pub use portable::*;

#[cfg(test)]
mod tests;
