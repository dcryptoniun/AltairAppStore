use crate::provider::ProgressEvent;
use crate::self_update::validate_release_asset_url;
use altair_core::{InstallScope, InstalledApp, PackageSourceKind, TargetArch};
use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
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

/// Classifies a GitHub release asset filename into its package format.
pub fn classify_github_asset(name: &str) -> GitHubAssetKind {
    let lower = name.trim().to_ascii_lowercase();
    if lower.ends_with(".msi") {
        GitHubAssetKind::Msi
    } else if lower.ends_with(".msix") || lower.ends_with(".msixbundle") {
        GitHubAssetKind::Msix
    } else if lower.ends_with(".zip") {
        GitHubAssetKind::PortableZip
    } else if lower.contains("setup")
        || lower.contains("install")
        || lower.contains("bootstrap")
        || lower.contains("update")
    {
        GitHubAssetKind::InstallerExe
    } else {
        GitHubAssetKind::PortableExe
    }
}

fn effective_target_arch(arch: TargetArch) -> TargetArch {
    match arch {
        TargetArch::Auto => {
            if cfg!(target_arch = "aarch64") {
                TargetArch::Arm64
            } else {
                TargetArch::X64
            }
        }
        other => other,
    }
}

fn is_excluded_non_windows_asset_for_arch(name_lower: &str, arch: TargetArch) -> bool {
    const EXCLUDE_EXTS: &[&str] = &[
        ".sig",
        ".asc",
        ".minisig",
        ".sha256",
        ".sha256sum",
        ".sha512",
        ".pdb",
        ".blockmap",
        ".nupkg",
        ".appimage",
        ".deb",
        ".rpm",
        ".dmg",
        ".pkg",
        ".ipa",
        ".apk",
        ".tar.gz",
        ".tar.xz",
        ".tar.zst",
        ".txt",
        ".json",
    ];
    if EXCLUDE_EXTS.iter().any(|ext| name_lower.ends_with(ext)) {
        return true;
    }
    let supported_ext = name_lower.ends_with(".msi")
        || name_lower.ends_with(".msix")
        || name_lower.ends_with(".msixbundle")
        || name_lower.ends_with(".exe")
        || name_lower.ends_with(".zip");
    if !supported_ext {
        return true;
    }
    let has_non_win_marker = [
        "linux",
        "macos",
        "darwin",
        "osx",
        "freebsd",
        "android",
        "symbols",
        "-src.",
        "_src.",
        "-source.",
        "_source.",
        "source-code",
        "source.zip",
        "chrome-web-store",
        "extension-",
        "firefox",
        "chromium",
        "functions-windows",
    ]
    .iter()
    .any(|bad| name_lower.contains(bad));
    if has_non_win_marker {
        return true;
    }

    let is_arm64 = name_lower.contains("arm64") || name_lower.contains("aarch64");
    let is_x64 = name_lower.contains("x86_64")
        || name_lower.contains("amd64")
        || name_lower.contains("win64")
        || name_lower.contains("x64");
    let is_x86 = name_lower.contains("win32")
        || name_lower.contains("x86.")
        || name_lower.contains("-x86-")
        || name_lower.contains("_x86_")
        || name_lower.contains("-x86.")
        || name_lower.contains("ia32")
        || name_lower.contains("386");

    match effective_target_arch(arch) {
        TargetArch::Arm64 => is_x64 || is_x86,
        TargetArch::X86 => is_arm64 || is_x64,
        TargetArch::X64 | TargetArch::Auto => is_arm64,
    }
}

fn asset_preference_score(name_lower: &str, arch: TargetArch, prefer_portable: bool) -> i32 {
    let kind = classify_github_asset(name_lower);
    let mut score = if prefer_portable {
        match kind {
            GitHubAssetKind::PortableZip => 120,
            GitHubAssetKind::PortableExe => 105,
            GitHubAssetKind::InstallerExe => 60,
            GitHubAssetKind::Msi => 50,
            GitHubAssetKind::Msix => 45,
        }
    } else {
        match kind {
            GitHubAssetKind::Msi => 110,
            GitHubAssetKind::InstallerExe => 100,
            GitHubAssetKind::Msix => 90,
            GitHubAssetKind::PortableExe => 65,
            GitHubAssetKind::PortableZip => 40,
        }
    };

    if name_lower.contains("portable") {
        score += if prefer_portable { 30 } else { -5 };
    }
    if name_lower.contains("setup") || name_lower.contains("installer") {
        score += if prefer_portable { -15 } else { 18 };
    }
    if name_lower.contains("windows")
        || name_lower.contains("-win-")
        || name_lower.contains("win64")
    {
        score += 12;
    }

    match effective_target_arch(arch) {
        TargetArch::Arm64 => {
            if name_lower.contains("arm64") || name_lower.contains("aarch64") {
                score += 25;
            }
        }
        TargetArch::X86 => {
            if name_lower.contains("x86") || name_lower.contains("win32") {
                score += 25;
            }
        }
        TargetArch::X64 | TargetArch::Auto => {
            if name_lower.contains("windows-x64")
                || name_lower.contains("win64")
                || name_lower.contains("x86_64")
                || name_lower.contains("amd64")
                || name_lower.contains("x64")
            {
                score += 20;
            }
            if name_lower.contains("win7") {
                score -= 12;
            }
            if name_lower.contains("win32")
                || name_lower.contains("x86.")
                || name_lower.contains("-x86-")
                || name_lower.contains("-x86.")
            {
                score -= 15;
            }
        }
    }
    score
}

/// Returns all compatible Windows release assets ordered best-first for `(arch, prefer_portable)`.
pub fn list_compatible_windows_assets(
    release: &GitHubReleaseInfo,
    arch: TargetArch,
    prefer_portable: bool,
) -> Vec<&GitHubReleaseAsset> {
    let mut items: Vec<&GitHubReleaseAsset> = release
        .assets
        .iter()
        .filter(|a| !is_excluded_non_windows_asset_for_arch(&a.name.to_ascii_lowercase(), arch))
        .collect();
    items.sort_by(|a, b| {
        let sb = asset_preference_score(&b.name.to_ascii_lowercase(), arch, prefer_portable);
        let sa = asset_preference_score(&a.name.to_ascii_lowercase(), arch, prefer_portable);
        sb.cmp(&sa).then_with(|| a.name.cmp(&b.name))
    });
    items
}

/// Picks the best Windows asset from `release` honoring `arch` and `prefer_portable`.
pub fn pick_windows_asset_with_options(
    release: &GitHubReleaseInfo,
    arch: TargetArch,
    prefer_portable: bool,
) -> Option<&GitHubReleaseAsset> {
    list_compatible_windows_assets(release, arch, prefer_portable)
        .into_iter()
        .next()
}

/// Picks the best Windows x64 installer or portable asset from a release, rejecting non-Windows,
/// ARM64, debug/signature, and source archives.
pub fn pick_windows_asset(release: &GitHubReleaseInfo) -> Option<&GitHubReleaseAsset> {
    pick_windows_asset_with_options(release, TargetArch::Auto, false)
}

fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

/// Inspects a downloaded `.exe` (bounded header/tail read + filename heuristics) to classify
/// its installer framework (`InnoSetup`, `Nsis`, `SquirrelOrVelopack`, `WixBurn`, `InstallShield`,
/// `PortableStandalone`, or `Unknown`).
pub fn detect_exe_installer_flavor(path: &Path) -> ExeInstallerFlavor {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let mut sample = Vec::new();
    if let Ok(mut file) = fs::File::open(path) {
        const CHUNK: usize = 512 * 1024;
        let len = file.metadata().map(|m| m.len()).unwrap_or(0) as usize;
        let mut head = vec![0u8; len.min(CHUNK)];
        if file.read_exact(&mut head).is_ok() {
            sample.extend_from_slice(&head);
        }
        if len > CHUNK {
            let tail_start = len.saturating_sub(CHUNK);
            if file.seek(SeekFrom::Start(tail_start as u64)).is_ok() {
                let mut tail = Vec::new();
                if file.take(CHUNK as u64).read_to_end(&mut tail).is_ok() {
                    sample.extend_from_slice(&tail);
                }
            }
        }
    }

    if contains_ascii_ci(&sample, b"Inno Setup") || contains_ascii_ci(&sample, b"InnoSetupVersion")
    {
        return ExeInstallerFlavor::InnoSetup;
    }
    if contains_ascii_ci(&sample, b"Nullsoft") || contains_ascii_ci(&sample, b"NSIS Error") {
        return ExeInstallerFlavor::Nsis;
    }
    if contains_ascii_ci(&sample, b"Velopack") || contains_ascii_ci(&sample, b"Squirrel") {
        return ExeInstallerFlavor::SquirrelOrVelopack;
    }
    if contains_ascii_ci(&sample, b"WixBundle") || contains_ascii_ci(&sample, b".wixburn") {
        return ExeInstallerFlavor::WixBurn;
    }
    if contains_ascii_ci(&sample, b"InstallShield") {
        return ExeInstallerFlavor::InstallShield;
    }

    let looks_like_installer_name = fname.contains("setup")
        || fname.contains("install")
        || fname.contains("installer")
        || fname.contains("bootstrap")
        || fname.contains("update");
    if !looks_like_installer_name {
        ExeInstallerFlavor::PortableStandalone
    } else {
        ExeInstallerFlavor::Unknown
    }
}

/// Builds ordered silent/unattended argument candidates for an `.exe` installer of `flavor`.
pub fn build_exe_installer_arg_candidates(
    flavor: ExeInstallerFlavor,
    interactive: bool,
    scope: InstallScope,
    custom_location: Option<&str>,
    custom_args: Option<&str>,
) -> Vec<Vec<String>> {
    let extra = custom_args
        .map(crate::registry::split_cli_args_safe)
        .unwrap_or_default();
    if interactive {
        return vec![extra];
    }

    let clean_loc = custom_location.map(str::trim).filter(|s| !s.is_empty());
    let mut candidates: Vec<Vec<String>> = Vec::new();

    match flavor {
        ExeInstallerFlavor::InnoSetup => {
            let mut args = vec![
                "/VERYSILENT".to_string(),
                "/SUPPRESSMSGBOXES".to_string(),
                "/NORESTART".to_string(),
                "/SP-".to_string(),
                match scope {
                    InstallScope::Machine => "/ALLUSERS".to_string(),
                    InstallScope::User => "/CURRENTUSER".to_string(),
                },
            ];
            if let Some(loc) = clean_loc {
                args.push(format!("/DIR={loc}"));
            }
            args.extend(extra);
            candidates.push(args);
        }
        ExeInstallerFlavor::Nsis => {
            let mut args = vec!["/S".to_string()];
            args.extend(extra);
            if let Some(loc) = clean_loc {
                // NSIS requires `/D=<path>` as the final parameter.
                args.push(format!("/D={loc}"));
            }
            candidates.push(args);
        }
        ExeInstallerFlavor::SquirrelOrVelopack => {
            let mut args = vec!["--silent".to_string()];
            args.extend(extra.clone());
            candidates.push(args);
            let mut fallback = vec!["-s".to_string()];
            fallback.extend(extra);
            candidates.push(fallback);
        }
        ExeInstallerFlavor::WixBurn => {
            let mut args = vec![
                "/install".to_string(),
                "/quiet".to_string(),
                "/norestart".to_string(),
            ];
            args.extend(extra);
            candidates.push(args);
        }
        ExeInstallerFlavor::InstallShield => {
            let mut args = vec!["/s".to_string()];
            args.extend(extra);
            candidates.push(args);
        }
        ExeInstallerFlavor::PortableStandalone => {
            candidates.push(extra);
        }
        ExeInstallerFlavor::Unknown => {
            if !extra.is_empty() {
                candidates.push(extra.clone());
            }
            for base in [
                vec!["/S".to_string()],
                vec![
                    "/VERYSILENT".to_string(),
                    "/SUPPRESSMSGBOXES".to_string(),
                    "/NORESTART".to_string(),
                ],
                vec!["--silent".to_string()],
                vec!["/quiet".to_string(), "/norestart".to_string()],
            ] {
                let mut row = base;
                row.extend(extra.clone());
                candidates.push(row);
            }
        }
    }

    candidates
}

/// Returns the canonical root directory for Altair-managed portable GitHub apps:
/// `%LOCALAPPDATA%\Programs\AltairPortable`.
pub fn default_portable_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Programs")
        .join("AltairPortable")
}

/// Sanitizes an app slug or GitHub `owner/repo` into a stable folder name under `AltairPortable`.
pub fn sanitize_portable_folder_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "github-app".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Finds the primary `.exe` inside an extracted portable directory (preferring names matching `preferred_hint`).
pub fn find_primary_portable_exe(root_dir: &Path, preferred_hint: &str) -> Option<PathBuf> {
    let hint_norm = crate::registry::normalize_app_name(preferred_hint);
    let mut stack = vec![(root_dir.to_path_buf(), 0usize)];
    let mut best: Option<(i32, u64, PathBuf)> = None;
    let mut visited = 0usize;

    while let Some((dir, depth)) = stack.pop() {
        visited += 1;
        if visited > 500 || depth > 4 {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push((path, depth + 1));
                continue;
            }
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if stem.contains("unins")
                    || stem.contains("crashpad")
                    || stem.contains("createdump")
                    || stem.contains("elevat")
                {
                    continue;
                }
                let mut score = 100 - (depth as i32 * 15);
                let stem_norm = crate::registry::normalize_app_name(&stem);
                if !hint_norm.is_empty()
                    && (stem_norm == hint_norm
                        || stem_norm.contains(&hint_norm)
                        || hint_norm.contains(&stem_norm))
                {
                    score += 80;
                }
                let size = meta.len();
                let better = best
                    .as_ref()
                    .is_none_or(|(bs, bsz, _)| (score, size) > (*bs, *bsz));
                if better {
                    best = Some((score, size, path));
                }
            }
        }
    }

    best.map(|(_, _, p)| p)
}

/// Writes an `altair-portable.json` receipt into `receipt.install_dir`.
pub fn write_portable_receipt(receipt: &PortableAppReceipt) -> Result<PathBuf> {
    let dir = PathBuf::from(&receipt.install_dir);
    fs::create_dir_all(&dir)?;
    let path = dir.join(PORTABLE_RECEIPT_FILENAME);
    let body = serde_json::to_string_pretty(receipt)?;
    fs::write(&path, body)?;
    Ok(path)
}

/// Scans `root` (`%LOCALAPPDATA%\Programs\AltairPortable` by default) for installed portable receipts.
pub fn scan_portable_github_apps_in_root(root: &Path) -> Vec<InstalledApp> {
    if !root.is_dir() {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut apps = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let receipt_path = dir.join(PORTABLE_RECEIPT_FILENAME);
        let Ok(raw) = fs::read_to_string(&receipt_path) else {
            continue;
        };
        let Ok(receipt) = serde_json::from_str::<PortableAppReceipt>(&raw) else {
            continue;
        };
        let exe_exists = Path::new(&receipt.exe_path).is_file();
        if !exe_exists && !dir.exists() {
            continue;
        }
        apps.push(InstalledApp {
            id: receipt.github_repo.clone(),
            name: receipt.name,
            publisher: receipt.publisher,
            installed_version: receipt.version,
            available_version: None,
            source: PackageSourceKind::GitHub,
            winget_id: None,
            catalog_slug: (!receipt.slug.is_empty()).then_some(receipt.slug),
            install_location: Some(receipt.install_dir),
            uninstall_command: None,
            install_scope: Some(InstallScope::User),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: Some(receipt.installed_at),
        });
    }
    apps
}

/// Scans `%LOCALAPPDATA%\Programs\AltairPortable` for Altair-managed portable GitHub apps.
pub fn scan_portable_github_apps() -> Vec<InstalledApp> {
    scan_portable_github_apps_in_root(&default_portable_root())
}

/// Creates a per-user Start Menu `.lnk` shortcut for an Altair-managed portable app.
#[cfg(windows)]
pub fn create_start_menu_shortcut(app_name: &str, exe_path: &Path) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    let appdata = std::env::var_os("APPDATA")?;
    let programs_dir = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs");
    let _ = fs::create_dir_all(&programs_dir);
    let safe_name: String = app_name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let lnk_path = programs_dir.join(format!("{}.lnk", safe_name.trim()));
    let ps_exe = crate::powershell::resolve_powershell_exe(true);
    let work_dir = exe_path.parent().unwrap_or_else(|| Path::new(""));
    let script = concat!(
        "$ws = New-Object -ComObject WScript.Shell; ",
        "$sc = $ws.CreateShortcut($env:ALTAIR_LNK_PATH); ",
        "$sc.TargetPath = $env:ALTAIR_LNK_TARGET; ",
        "$sc.WorkingDirectory = $env:ALTAIR_LNK_WORKDIR; ",
        "$sc.Save()"
    );
    let status = std::process::Command::new(ps_exe)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ALTAIR_LNK_PATH", &lnk_path)
        .env("ALTAIR_LNK_TARGET", exe_path)
        .env("ALTAIR_LNK_WORKDIR", work_dir)
        .creation_flags(crate::process::CREATE_NO_WINDOW)
        .status()
        .ok()?;
    status.success().then_some(lnk_path)
}

#[cfg(not(windows))]
pub fn create_start_menu_shortcut(_app_name: &str, _exe_path: &Path) -> Option<PathBuf> {
    None
}

/// Uninstalls an Altair-managed portable GitHub app matching `github_repo` or `install_location`.
pub fn uninstall_github_portable_app(
    github_repo: &str,
    install_location: Option<&str>,
) -> Result<bool> {
    let mut candidate_dirs: Vec<PathBuf> = Vec::new();
    if let Some(loc) = install_location.map(str::trim).filter(|s| !s.is_empty()) {
        candidate_dirs.push(PathBuf::from(loc));
    }
    let root = default_portable_root();
    if let Ok(entries) = fs::read_dir(&root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && !candidate_dirs.contains(&p) {
                candidate_dirs.push(p);
            }
        }
    }

    for dir in candidate_dirs {
        let receipt_path = dir.join(PORTABLE_RECEIPT_FILENAME);
        let Ok(raw) = fs::read_to_string(&receipt_path) else {
            continue;
        };
        let Ok(receipt) = serde_json::from_str::<PortableAppReceipt>(&raw) else {
            continue;
        };
        let matches_repo = receipt.github_repo.eq_ignore_ascii_case(github_repo)
            || receipt.slug.eq_ignore_ascii_case(github_repo);
        let matches_loc = install_location
            .is_some_and(|loc| receipt.install_dir.eq_ignore_ascii_case(loc.trim()));
        if !matches_repo && !matches_loc {
            continue;
        }
        if let Some(sc) = receipt.shortcut_path.as_deref() {
            let sc_path = Path::new(sc);
            if sc_path.is_file() {
                let _ = fs::remove_file(sc_path);
            }
        }
        if dir.is_dir() {
            fs::remove_dir_all(&dir).with_context(|| {
                format!(
                    "Failed to remove portable app folder {}. Close the app and retry.",
                    dir.display()
                )
            })?;
        }
        return Ok(true);
    }

    Ok(false)
}

/// Finds a companion checksum asset (`SHA256SUMS.txt`, `<asset>.sha256`, `checksums.txt`) in a release.
pub fn find_checksum_asset<'a>(
    release: &'a GitHubReleaseInfo,
    target_asset_name: &str,
) -> Option<&'a GitHubReleaseAsset> {
    let target_lower = target_asset_name.to_ascii_lowercase();
    let per_file = format!("{target_lower}.sha256");
    let per_file_sum = format!("{target_lower}.sha256sum");

    release
        .assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            n == per_file || n == per_file_sum
        })
        .or_else(|| {
            release.assets.iter().find(|a| {
                let n = a.name.to_ascii_lowercase();
                matches!(
                    n.as_str(),
                    "sha256sums.txt" | "sha256sums" | "checksums.txt" | "sha256.txt"
                ) || (n.contains("sha256") && n.ends_with(".txt"))
            })
        })
}

/// Extracts a 64-character SHA-256 hex digest from GitHub release notes matching `asset_name`.
pub fn extract_sha256_from_release_body(body: &str, asset_name: &str) -> Option<String> {
    if let Some(from_sums) = crate::self_update::parse_sha256sums_for(body, asset_name) {
        return Some(from_sums);
    }
    let asset_lower = asset_name.to_ascii_lowercase();
    for line in body.lines() {
        let lower = line.to_ascii_lowercase();
        if !lower.contains(&asset_lower) && !lower.contains("sha256") {
            continue;
        }
        for tok in line.split(|c: char| !c.is_ascii_hexdigit()) {
            if tok.len() == 64 && tok.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Some(tok.to_ascii_lowercase());
            }
        }
    }
    None
}

/// Resolves an expected SHA-256 hex digest for a GitHub release installer asset, returning
/// `(sha256_hex, source_description)` when published in checksum assets or release notes.
pub async fn resolve_release_asset_sha256(
    client: &reqwest::Client,
    release: &GitHubReleaseInfo,
    asset: &GitHubReleaseAsset,
) -> Option<(String, String)> {
    if let Some(sum_asset) = find_checksum_asset(release, &asset.name)
        && let Ok(bytes) =
            fetch_trusted_release_bytes(client, &sum_asset.browser_download_url, MAX_CHECKSUM_BYTES)
                .await
    {
        let text = String::from_utf8_lossy(&bytes);
        if let Some(digest) = crate::self_update::parse_sha256sums_for(&text, &asset.name) {
            return Some((
                digest,
                format!("GitHub checksum asset ({})", sum_asset.name),
            ));
        }
        // Handle single-line `<64-hex>` per-file `.sha256` files with no filename suffix
        for tok in text.split_whitespace() {
            if tok.len() == 64 && tok.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Some((
                    tok.to_ascii_lowercase(),
                    format!("GitHub checksum asset ({})", sum_asset.name),
                ));
            }
        }
    }
    if let Some(body) = release.body.as_deref()
        && let Some(digest) = extract_sha256_from_release_body(body, &asset.name)
    {
        return Some((digest, "GitHub release notes".to_string()));
    }
    None
}

/// Parses `Installer Sha256:` digest from `winget show --id ...` output when present.
pub fn parse_winget_installer_sha256(show_output: &str) -> Option<String> {
    for line in show_output.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some((_, val)) = trimmed.split_once(':')
            && (lower.starts_with("installer sha256") || lower.starts_with("sha256"))
        {
            let clean = val.trim();
            if clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Some(clean.to_ascii_lowercase());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_checksums_from_release_body_and_winget_show() {
        let digest = "a".repeat(64);
        let body = format!("Checksums:\n`{digest}`  my-app-setup.exe");
        assert_eq!(
            extract_sha256_from_release_body(&body, "my-app-setup.exe").as_deref(),
            Some(digest.as_str())
        );
        let show = format!(
            "Version: 1.2.3\nInstaller Sha256: {}\n",
            digest.to_uppercase()
        );
        assert_eq!(
            parse_winget_installer_sha256(&show).as_deref(),
            Some(digest.as_str())
        );
    }

    #[test]
    fn pick_windows_asset_prefers_x64_installers_and_skips_arm64_and_debug() {
        let asset = |name: &str| GitHubReleaseAsset {
            name: name.to_string(),
            size: 1024,
            browser_download_url: format!("https://github.com/org/app/releases/download/v1/{name}"),
        };
        let release = GitHubReleaseInfo {
            tag_name: "v1.0.0".into(),
            name: None,
            body: None,
            html_url: "https://github.com/org/app/releases/tag/v1.0.0".into(),
            published_at: None,
            prerelease: false,
            draft: false,
            assets: vec![
                asset("app-linux-x64.tar.gz"),
                asset("app-windows-arm64-setup.exe"),
                asset("app-symbols.pdb.zip"),
                asset("app-v1.0.0-source.zip"),
                asset("app-v1.0.0-windows-x64-portable.zip"),
                asset("app-v1.0.0-windows-x64-setup.exe"),
            ],
        };
        assert_eq!(
            pick_windows_asset(&release).map(|a| a.name.as_str()),
            Some("app-v1.0.0-windows-x64-setup.exe")
        );

        let no_win_release = GitHubReleaseInfo {
            assets: vec![asset("app-macos-universal.dmg"), asset("app-arm64.exe")],
            ..release
        };
        assert!(pick_windows_asset(&no_win_release).is_none());
    }

    #[test]
    fn loose_version_comparison_handles_tags_and_dotted_versions() {
        assert!(is_version_newer_loose("1.2.0", "v1.2.1"));
        assert!(is_version_newer_loose("2.4", "2.4.1"));
        assert!(is_version_newer_loose("2026.11.1", "r2026.12.0"));
        assert!(!is_version_newer_loose("1.2.3", "v1.2.3"));
        assert!(!is_version_newer_loose("2.0.0", "v1.9.9"));
    }

    #[tokio::test]
    async fn trusted_release_bytes_rejects_redirect_to_untrusted_host() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = sock.read(&mut buf).await;
                let resp = "HTTP/1.1 302 Found\r\nLocation: https://evil.example.invalid/SHA256SUMS.txt\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let url = format!("http://127.0.0.1:{}/SHA256SUMS.txt", addr.port());
        assert!(
            fetch_trusted_release_bytes(&client, &url, MAX_CHECKSUM_BYTES)
                .await
                .is_err()
        );
    }

    #[test]
    fn pick_windows_asset_honors_arch_and_prefer_portable_and_source_name() {
        let asset = |name: &str| GitHubReleaseAsset {
            name: name.to_string(),
            size: 1024,
            browser_download_url: format!("https://github.com/org/app/releases/download/v1/{name}"),
        };
        let release = GitHubReleaseInfo {
            tag_name: "v1.2.0".into(),
            name: None,
            body: None,
            html_url: "https://github.com/org/app/releases/tag/v1.2.0".into(),
            published_at: None,
            prerelease: false,
            draft: false,
            assets: vec![
                asset("SourceGit-v1.2.0-win-x64.zip"),
                asset("SourceGit-v1.2.0-win-arm64.zip"),
                asset("SourceGit-v1.2.0-windows-x64-setup.exe"),
                asset("SourceGit-v1.2.0-windows-arm64-setup.exe"),
            ],
        };
        assert_eq!(
            pick_windows_asset_with_options(&release, TargetArch::X64, true)
                .map(|a| a.name.as_str()),
            Some("SourceGit-v1.2.0-win-x64.zip")
        );
        assert_eq!(
            pick_windows_asset_with_options(&release, TargetArch::Arm64, false)
                .map(|a| a.name.as_str()),
            Some("SourceGit-v1.2.0-windows-arm64-setup.exe")
        );
        assert_eq!(
            pick_windows_asset_with_options(&release, TargetArch::Arm64, true)
                .map(|a| a.name.as_str()),
            Some("SourceGit-v1.2.0-win-arm64.zip")
        );
    }

    #[test]
    fn exe_installer_flavor_and_arg_builders_handle_all_frameworks() {
        let dir = std::env::temp_dir().join(format!("altair-flavor-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);

        let inno = dir.join("MyApp-Setup.exe");
        fs::write(&inno, b"MZ....Inno Setup Setup Data (6.3.0)").unwrap();
        assert_eq!(
            detect_exe_installer_flavor(&inno),
            ExeInstallerFlavor::InnoSetup
        );
        let inno_args = build_exe_installer_arg_candidates(
            ExeInstallerFlavor::InnoSetup,
            false,
            InstallScope::Machine,
            Some(r"D:\Apps\MyApp"),
            None,
        );
        assert_eq!(
            inno_args[0],
            vec![
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/SP-",
                "/ALLUSERS",
                r"/DIR=D:\Apps\MyApp",
            ]
        );

        let nsis = dir.join("Other-Installer.exe");
        fs::write(&nsis, b"MZ....NullsoftInst").unwrap();
        assert_eq!(detect_exe_installer_flavor(&nsis), ExeInstallerFlavor::Nsis);
        let nsis_args = build_exe_installer_arg_candidates(
            ExeInstallerFlavor::Nsis,
            false,
            InstallScope::User,
            Some(r"D:\Apps\Other"),
            Some("--extra"),
        );
        assert_eq!(nsis_args[0], vec!["/S", "--extra", r"/D=D:\Apps\Other"]);

        let portable = dir.join("iconger.exe");
        fs::write(&portable, b"MZ....pure-portable-binary").unwrap();
        assert_eq!(
            detect_exe_installer_flavor(&portable),
            ExeInstallerFlavor::PortableStandalone
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn portable_receipt_scan_and_exe_discovery_work() {
        let root = std::env::temp_dir().join(format!("altair-port-scan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let app_dir = root.join("iconger");
        fs::create_dir_all(&app_dir).unwrap();
        let exe = app_dir.join("iconger.exe");
        fs::write(&exe, b"MZ").unwrap();
        fs::write(app_dir.join("unins000.exe"), b"MZ").unwrap();

        let found = find_primary_portable_exe(&app_dir, "iconger").unwrap();
        assert_eq!(
            found.file_name().and_then(|n| n.to_str()),
            Some("iconger.exe")
        );

        write_portable_receipt(&PortableAppReceipt {
            slug: "iconger".into(),
            name: "Iconger".into(),
            publisher: "rs4t".into(),
            version: "0.14.2".into(),
            github_repo: "rs4t/iconger".into(),
            exe_path: exe.to_string_lossy().into_owned(),
            shortcut_path: None,
            install_dir: app_dir.to_string_lossy().into_owned(),
            installed_at: "2026-12-15".into(),
        })
        .unwrap();

        let scanned = scan_portable_github_apps_in_root(&root);
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].source, PackageSourceKind::GitHub);
        assert_eq!(scanned[0].id, "rs4t/iconger");
        assert_eq!(scanned[0].installed_version, "0.14.2");

        let _ = fs::remove_dir_all(&root);
    }
}
