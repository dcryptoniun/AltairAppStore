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
        .header("User-Agent", "Altair-App-Store/0.1")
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
