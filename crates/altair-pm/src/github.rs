use crate::self_update::validate_release_asset_url;
use anyhow::{Context, Result, anyhow};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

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

/// Fetches the latest GitHub release notes and Windows installer assets for `owner/repo`.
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
    let ok_resp = resp.error_for_status()?;
    let bytes = read_bounded_bytes(ok_resp, MAX_API_JSON_BYTES).await?;
    let info: GitHubReleaseInfo = serde_json::from_slice(&bytes)?;
    Ok(info)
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
    let initial = validate_release_asset_url(&asset.browser_download_url)?;
    fs::create_dir_all(dest_dir)?;

    let safe_name = Path::new(&asset.name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty() && *n != "." && *n != "..")
        .ok_or_else(|| anyhow!("Invalid release asset filename: {}", asset.name))?;
    let part_path = dest_dir.join(format!("{safe_name}.part"));
    let final_path = dest_dir.join(safe_name);

    let download_res: Result<()> = async {
        let mut resp = client
            .get(initial)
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

        if let Some(len) = resp.content_length()
            && len > MAX_RELEASE_ASSET_BYTES
        {
            return Err(anyhow!(
                "Asset exceeds size limit ({len} > {MAX_RELEASE_ASSET_BYTES} bytes)"
            ));
        }

        let mut hasher = Sha256::new();
        let mut out = fs::File::create(&part_path)?;
        let mut total = 0u64;
        while let Some(chunk) = resp.chunk().await? {
            total = total.saturating_add(chunk.len() as u64);
            if total > MAX_RELEASE_ASSET_BYTES {
                return Err(anyhow!(
                    "Asset download exceeded {MAX_RELEASE_ASSET_BYTES} bytes limit"
                ));
            }
            out.write_all(&chunk)?;
            hasher.update(&chunk);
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
        Ok(())
    }
    .await;

    if let Err(err) = download_res {
        let _ = fs::remove_file(&part_path);
        return Err(err);
    }

    if let Err(err) = altair_core::atomic_replace_file(&part_path, &final_path) {
        let _ = fs::remove_file(&part_path);
        return Err(err.into());
    }
    Ok(final_path)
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

fn is_excluded_non_windows_asset(name_lower: &str) -> bool {
    const EXCLUDE_EXTS: &[&str] = &[
        ".sig",
        ".asc",
        ".sha256",
        ".sha256sum",
        ".sha512",
        ".pdb",
        ".blockmap",
        ".appimage",
        ".deb",
        ".rpm",
        ".dmg",
        ".pkg",
        ".tar.gz",
        ".tar.xz",
        ".tar.zst",
    ];
    if EXCLUDE_EXTS.iter().any(|ext| name_lower.ends_with(ext)) {
        return true;
    }
    !(name_lower.ends_with(".msi") || name_lower.ends_with(".exe") || name_lower.ends_with(".zip"))
        || [
            "linux", "macos", "darwin", "freebsd", "android", "arm64", "aarch64", "symbols",
            "-src", "source",
        ]
        .iter()
        .any(|bad| name_lower.contains(bad))
}

fn asset_preference_score(name_lower: &str) -> i32 {
    let mut score = 0;
    if name_lower.ends_with("-windows-x64-setup.exe")
        || name_lower.ends_with("-win64-setup.exe")
        || name_lower.ends_with(".msi")
    {
        score += 100;
    } else if name_lower.ends_with(".exe") {
        score += 70;
    } else if name_lower.ends_with(".zip") {
        score += 30;
    }
    if name_lower.contains("windows-x64")
        || name_lower.contains("win64")
        || name_lower.contains("x86_64")
        || name_lower.contains("amd64")
        || name_lower.contains("x64")
    {
        score += 20;
    }
    if name_lower.contains("setup") || name_lower.contains("installer") {
        score += 10;
    }
    if name_lower.contains("portable") && name_lower.ends_with(".zip") {
        score += 8;
    }
    if name_lower.contains("win32") || name_lower.contains("x86.") || name_lower.contains("-x86-") {
        score -= 10;
    }
    score
}

/// Picks the best Windows x64 installer or portable asset from a release, rejecting non-Windows,
/// ARM64, debug/signature, and source archives.
pub fn pick_windows_asset(release: &GitHubReleaseInfo) -> Option<&GitHubReleaseAsset> {
    release
        .assets
        .iter()
        .filter(|a| !is_excluded_non_windows_asset(&a.name.to_ascii_lowercase()))
        .max_by_key(|a| asset_preference_score(&a.name.to_ascii_lowercase()))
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
}
