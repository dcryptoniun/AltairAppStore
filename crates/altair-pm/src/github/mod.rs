use crate::provider::ProgressEvent;
use crate::self_update::validate_release_asset_url;
use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const GITHUB_API_TIMEOUT: Duration = Duration::from_secs(15);
const GITHUB_ASSET_META_TIMEOUT: Duration = Duration::from_secs(20);
const GITHUB_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_CHECKSUM_BYTES: usize = 512 * 1024;
const MAX_API_JSON_BYTES: usize = 2 * 1024 * 1024;
const MAX_RELEASE_ASSET_BYTES: u64 = 250 * 1024 * 1024;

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
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Ok(Vec::new());
    }
    let mut url = reqwest::Url::parse("https://api.github.com/search/repositories")?;
    url.query_pairs_mut()
        .append_pair("q", &format!("{trimmed} in:name,description"))
        .append_pair("sort", "stars")
        .append_pair("order", "desc")
        .append_pair("per_page", "15");

    let resp = client
        .get(url)
        .timeout(GITHUB_API_TIMEOUT)
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("GitHub repository search request failed")?;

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
    let clean_repo = altair_core::AltairSettings::parse_github_repo_slug(repo)
        .ok_or_else(|| anyhow!("Invalid GitHub repository slug: {repo}"))?;
    let count = per_page.clamp(1, 30);
    let url = format!("https://api.github.com/repos/{clean_repo}/releases?per_page={count}");
    let resp = client
        .get(&url)
        .timeout(GITHUB_API_TIMEOUT)
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("Failed to reach GitHub Releases API")?;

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
    let clean_repo = altair_core::AltairSettings::parse_github_repo_slug(repo)
        .ok_or_else(|| anyhow!("Invalid GitHub repository slug: {repo}"))?;
    let wanted = tag_or_version.trim();
    if wanted.is_empty() {
        return fetch_latest_release(client, &clean_repo).await;
    }

    let direct_url = format!("https://api.github.com/repos/{clean_repo}/releases/tags/{wanted}");
    let resp = client
        .get(&direct_url)
        .timeout(GITHUB_API_TIMEOUT)
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("Failed to reach GitHub Releases API")?;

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
    let releases = fetch_github_releases(client, &clean_repo, 20).await?;
    releases
        .into_iter()
        .find(|r| {
            r.tag_name.eq_ignore_ascii_case(wanted)
                || normalize_version_display(&r.tag_name).eq_ignore_ascii_case(&wanted_norm)
        })
        .ok_or_else(|| anyhow!("GitHub release '{wanted}' was not found for {clean_repo}"))
}

/// Fetches the latest GitHub release notes and Windows installer assets for `owner/repo`.
/// Falls back cleanly to `/releases?per_page=10` if `/releases/latest` is 404 (pre-release-only
/// repos) or lacks a compatible Windows asset.
pub async fn fetch_latest_release(
    client: &reqwest::Client,
    repo: &str,
) -> Result<GitHubReleaseInfo> {
    let clean_repo = altair_core::AltairSettings::parse_github_repo_slug(repo)
        .ok_or_else(|| anyhow!("Invalid GitHub repository slug: {repo}"))?;
    let url = format!("https://api.github.com/repos/{clean_repo}/releases/latest");
    let resp = client
        .get(&url)
        .timeout(GITHUB_API_TIMEOUT)
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("Failed to reach GitHub Releases API")?;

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

    if let Ok(releases) = fetch_github_releases(client, &clean_repo, 10).await {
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
/// partial state (`RepoNotFound`, `NoReleasesPublished`, `PrereleaseOnly`, `RateLimited`,
/// `NoCompatibleWindowsAsset`, `UnknownInstalledVersion`, `UpToDate`, `UpdateAvailable`).
pub async fn check_github_repo_update(
    client: &reqwest::Client,
    repo: &str,
    installed_version: &str,
) -> Result<GitHubCheckOutcome> {
    let clean_repo = altair_core::AltairSettings::parse_github_repo_slug(repo)
        .ok_or_else(|| anyhow!("Invalid GitHub repository slug: {repo}"))?;

    let latest_url = format!("https://api.github.com/repos/{clean_repo}/releases/latest");
    let resp = client
        .get(&latest_url)
        .timeout(GITHUB_API_TIMEOUT)
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("Failed to contact GitHub Releases API")?;

    if matches!(
        resp.status(),
        reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS
    ) {
        return Ok(GitHubCheckOutcome::RateLimited {
            reset_hint: rate_limit_hint(resp.headers()),
        });
    }

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        // Distinguish between nonexistent/private repo vs repo with zero stable releases (or only prereleases).
        let repo_check = client
            .get(format!("https://api.github.com/repos/{clean_repo}"))
            .timeout(GITHUB_API_TIMEOUT)
            .header(
                "User-Agent",
                concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
            )
            .header("Accept", "application/vnd.github+json")
            .send()
            .await;
        if let Ok(r) = repo_check
            && r.status() == reqwest::StatusCode::NOT_FOUND
        {
            return Ok(GitHubCheckOutcome::RepoNotFound);
        }

        let list_resp = client
            .get(format!(
                "https://api.github.com/repos/{clean_repo}/releases?per_page=3"
            ))
            .timeout(GITHUB_API_TIMEOUT)
            .header(
                "User-Agent",
                concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
            )
            .header("Accept", "application/vnd.github+json")
            .send()
            .await;
        if let Ok(lr) = list_resp
            && lr.status().is_success()
            && let Ok(bytes) = read_bounded_bytes(lr, MAX_API_JSON_BYTES).await
            && let Ok(releases) = serde_json::from_slice::<Vec<GitHubReleaseInfo>>(&bytes)
            && let Some(first) = releases.into_iter().find(|r| !r.draft)
        {
            return Ok(GitHubCheckOutcome::PrereleaseOnly {
                latest_tag: first.tag_name.clone(),
                release: first,
            });
        }
        return Ok(GitHubCheckOutcome::NoReleasesPublished);
    }

    let ok_resp = resp.error_for_status()?;
    let bytes = read_bounded_bytes(ok_resp, MAX_API_JSON_BYTES).await?;
    let release: GitHubReleaseInfo = serde_json::from_slice(&bytes)?;
    let latest_version = normalize_version_display(&release.tag_name);
    let asset = pick_windows_asset(&release).cloned();

    let clean_installed = installed_version.trim();
    if clean_installed.is_empty() {
        return Ok(GitHubCheckOutcome::UnknownInstalledVersion {
            latest_version,
            release,
            asset,
        });
    }

    if is_version_newer_loose(clean_installed, &release.tag_name) {
        if asset.is_none() {
            return Ok(GitHubCheckOutcome::NoCompatibleWindowsAsset {
                latest_version,
                release,
            });
        }
        let sha256 = if let Some(a) = &asset {
            resolve_release_asset_sha256(client, &release, a).await
        } else {
            None
        };
        return Ok(GitHubCheckOutcome::UpdateAvailable {
            latest_version,
            release,
            asset,
            sha256,
        });
    }

    Ok(GitHubCheckOutcome::UpToDate {
        current_version: normalize_version_display(clean_installed),
        latest_version,
        release,
    })
}

fn normalize_version_display(raw: &str) -> String {
    raw.trim()
        .trim_start_matches(['v', 'V', 'r', 'R'])
        .trim_start_matches('-')
        .to_string()
}

fn numeric_version_parts(raw: &str) -> Option<Vec<u64>> {
    let clean = normalize_version_display(raw);
    let core = clean.split(['-', '+']).next().unwrap_or(&clean);
    let mut parts = Vec::new();
    for seg in core.split('.') {
        if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts.push(seg.parse::<u64>().ok()?);
    }
    (!parts.is_empty()).then_some(parts)
}

/// Compares two version/tag strings (`v1.2.3` vs `1.2.4`, `2.0` vs `2.0.1`), using SemVer first
/// and falling back safely to numeric dotted component comparison.
pub fn is_version_newer_loose(installed: &str, candidate: &str) -> bool {
    if crate::self_update::is_newer_version(installed, candidate) {
        return true;
    }
    if let (Some(mut a), Some(mut b)) = (
        numeric_version_parts(installed),
        numeric_version_parts(candidate),
    ) {
        let len = a.len().max(b.len());
        a.resize(len, 0);
        b.resize(len, 0);
        return b > a;
    }
    false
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
/// Zip Slip (`enclosed_name`) and enforcing a 500 MiB extracted size ceiling.
pub fn extract_github_portable_zip(zip_path: &Path, extract_dir: &Path) -> Result<usize> {
    const MAX_PORTABLE_EXTRACT_BYTES: u64 = 500 * 1024 * 1024;
    let file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    fs::create_dir_all(extract_dir)?;
    let mut total_bytes = 0u64;
    let mut extracted = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        total_bytes = total_bytes.saturating_add(entry.size());
        if total_bytes > MAX_PORTABLE_EXTRACT_BYTES {
            return Err(anyhow!(
                "Portable archive exceeds 500 MB safe extraction cap"
            ));
        }
        let target = extract_dir.join(enclosed);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create(&target)?;
        std::io::copy(&mut entry, &mut out)?;
        extracted += 1;
    }
    Ok(extracted)
}

mod installer;
mod portable;
pub use installer::*;
pub use portable::*;

#[cfg(test)]
mod tests;
