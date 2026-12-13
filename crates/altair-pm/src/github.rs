use anyhow::Result;
use serde::Deserialize;

/// Latest release information fetched from GitHub Releases API for an app's "What's New" tab.
#[derive(Debug, Clone, Deserialize)]
pub struct GitHubReleaseInfo {
    pub tag_name: String,
    pub name: Option<String>,
    pub body: Option<String>,
    pub html_url: String,
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<GitHubReleaseAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubReleaseAsset {
    pub name: String,
    pub size: u64,
    pub browser_download_url: String,
}

/// Fetches the latest GitHub release notes and Windows installer assets for `owner/repo`.
pub async fn fetch_latest_release(
    client: &reqwest::Client,
    repo: &str,
) -> Result<GitHubReleaseInfo> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let info = client
        .get(&url)
        .header(
            "User-Agent",
            concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?
        .json::<GitHubReleaseInfo>()
        .await?;
    Ok(info)
}

/// Picks the best Windows installer/portable asset from a release.
pub fn pick_windows_asset(release: &GitHubReleaseInfo) -> Option<&GitHubReleaseAsset> {
    let candidates: Vec<&GitHubReleaseAsset> = release
        .assets
        .iter()
        .filter(|a| {
            let n = a.name.to_ascii_lowercase();
            (n.ends_with(".msi") || n.ends_with(".exe") || n.ends_with(".zip"))
                && !n.contains("linux")
                && !n.contains("macos")
                && !n.contains("darwin")
                && !n.contains("arm64")
        })
        .collect();

    candidates
        .iter()
        .copied()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".msi"))
        .or_else(|| {
            candidates
                .iter()
                .copied()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
        .or_else(|| candidates.into_iter().next())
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
        && crate::self_update::validate_release_asset_url(&sum_asset.browser_download_url).is_ok()
        && let Ok(resp) = client
            .get(&sum_asset.browser_download_url)
            .header(
                "User-Agent",
                concat!("Altair-App-Store/", env!("CARGO_PKG_VERSION")),
            )
            .send()
            .await
        && let Ok(ok_resp) = resp.error_for_status()
        && let Ok(bytes) = ok_resp.bytes().await
        && bytes.len() <= 512 * 1024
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
}
