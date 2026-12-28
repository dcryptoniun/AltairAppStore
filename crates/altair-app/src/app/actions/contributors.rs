use super::super::*;

const CONTRIBUTORS_FEED_URL: &str = "https://altair.gerstudio.com/data/contributors.json";
const CONTRIBUTORS_FALLBACK_REPOS: &[(&str, &str)] = &[
    (
        "app",
        "https://api.github.com/repos/dcryptoniun/AltairAppStore/contributors?per_page=100",
    ),
    (
        "catalog",
        "https://api.github.com/repos/dcryptoniun/altair-catalog/contributors?per_page=100",
    ),
    (
        "website",
        "https://api.github.com/repos/dcryptoniun/altair-website/contributors?per_page=100",
    ),
];
const CONTRIBUTORS_CACHE_FILE: &str = "github_contributors_v2.json";
const CONTRIBUTORS_CACHE_TTL_SECS: u64 = 6 * 3600;
const CONTRIBUTORS_MAX_BYTES: usize = 256 * 1024;

impl AltairApp {
    /// Fetches human contributors aggregated across `AltairAppStore`, `altair-catalog`, and
    /// `altair-website` (bots excluded, maintainers first). Prefers the single-request static
    /// `contributors.json` feed with ranks and stamps, falling back to concurrent GitHub REST API
    /// requests across all three repos if the feed is unreachable.
    pub fn refresh_github_contributors(&mut self, force: bool, cx: &mut Context<Self>) {
        if self.state.loading_contributors {
            return;
        }
        let cache_path = self.state.paths.cache_dir.join(CONTRIBUTORS_CACHE_FILE);
        if !force
            && let Ok(meta) = std::fs::metadata(&cache_path)
            && let Ok(modified) = meta.modified()
            && modified
                .elapsed()
                .is_ok_and(|e| e.as_secs() < CONTRIBUTORS_CACHE_TTL_SECS)
            && let Ok(cached) = std::fs::read_to_string(&cache_path)
            && let Ok(list) = parse_cached_contributors(&cached)
        {
            self.state.github_contributors = list;
            self.state.contributors_error = None;
            cx.notify();
            return;
        }

        // Show stale cached contributors immediately while refreshing in the background.
        if self.state.github_contributors.is_empty()
            && let Ok(cached) = std::fs::read_to_string(&cache_path)
            && let Ok(list) = parse_cached_contributors(&cached)
        {
            self.state.github_contributors = list;
        }

        self.state.loading_contributors = true;
        self.state.contributors_error = None;
        cx.notify();

        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let outcome = fetch_cross_repo_contributors(&http, &cache_path).await;
            let _ = tx.send(outcome);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.state.loading_contributors = false;
                    match res {
                        Ok(list) => {
                            app.state.github_contributors = list;
                            app.state.contributors_error = None;
                        }
                        Err(msg) => {
                            app.state.contributors_error = Some(msg);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn parse_cached_contributors(
    raw: &str,
) -> Result<Vec<altair_core::GitHubContributor>, serde_json::Error> {
    altair_core::parse_contributors_feed_json(raw)
        .or_else(|_| serde_json::from_str::<Vec<altair_core::GitHubContributor>>(raw))
}

async fn fetch_cross_repo_contributors(
    http: &reqwest::Client,
    cache_path: &std::path::Path,
) -> std::result::Result<Vec<altair_core::GitHubContributor>, String> {
    // 1. Primary path: single CDN-cached aggregated feed with crew ranks & stamps.
    //    Never attach a GitHub PAT to non-GitHub hosts.
    if let Ok(resp) = http
        .get(CONTRIBUTORS_FEED_URL)
        .header("Accept", "application/json")
        .header("User-Agent", "AltairAppStore")
        .timeout(Duration::from_secs(10))
        .send()
        .await
        && resp.status().is_success()
        && let Some(bytes) = read_bounded_bytes(resp, CONTRIBUTORS_MAX_BYTES).await
    {
        let raw = String::from_utf8_lossy(&bytes).into_owned();
        if let Ok(list) = altair_core::parse_contributors_feed_json(&raw)
            && !list.is_empty()
        {
            if let Some(parent) = cache_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(cache_path, raw.as_bytes());
            return Ok(list);
        }
    }

    // 2. Fallback path: concurrent GitHub REST API calls across the 3 core Altair repos.
    let token = tokio::task::spawn_blocking(altair_pm::secrets::load_github_token)
        .await
        .ok()
        .flatten();
    let (r_app, r_cat, r_web) = tokio::join!(
        fetch_single_repo_contributors(http, CONTRIBUTORS_FALLBACK_REPOS[0].1, token.as_deref()),
        fetch_single_repo_contributors(http, CONTRIBUTORS_FALLBACK_REPOS[1].1, token.as_deref()),
        fetch_single_repo_contributors(http, CONTRIBUTORS_FALLBACK_REPOS[2].1, token.as_deref()),
    );
    let mut batches: Vec<(&str, Vec<altair_core::GitHubContributor>)> = Vec::new();
    let mut last_err: Option<String> = None;
    for ((key, _), res) in CONTRIBUTORS_FALLBACK_REPOS
        .iter()
        .zip([r_app, r_cat, r_web])
    {
        match res {
            Ok(list) => batches.push((key, list)),
            Err(err) => last_err = Some(err),
        }
    }
    if batches.is_empty() {
        return Err(last_err.unwrap_or_else(|| "Could not reach GitHub.".to_string()));
    }
    let merged = altair_core::merge_repo_contributors(&batches);
    if let Ok(json) = serde_json::to_string(&merged) {
        if let Some(parent) = cache_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(cache_path, json.as_bytes());
    }
    Ok(merged)
}

async fn fetch_single_repo_contributors(
    http: &reqwest::Client,
    url: &str,
    token: Option<&str>,
) -> std::result::Result<Vec<altair_core::GitHubContributor>, String> {
    let mut req = http
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "AltairAppStore")
        .timeout(Duration::from_secs(12));
    if let Some(pat) = token {
        req = req.bearer_auth(pat);
    }
    match req.send().await {
        Ok(resp) if resp.status().is_success() => {
            match read_bounded_bytes(resp, CONTRIBUTORS_MAX_BYTES).await {
                Some(bytes) => {
                    let raw = String::from_utf8_lossy(&bytes).into_owned();
                    altair_core::parse_contributors_json(&raw)
                        .map_err(|err| format!("Invalid GitHub JSON: {err}"))
                }
                None => Err("Empty or oversized GitHub response.".to_string()),
            }
        }
        Ok(resp) => Err(format!("GitHub API HTTP {}", resp.status().as_u16())),
        Err(err) => Err(format!("Offline or request failed: {err}")),
    }
}

async fn read_bounded_bytes(resp: reqwest::Response, max_bytes: usize) -> Option<Vec<u8>> {
    let bytes = resp.bytes().await.ok()?;
    (bytes.len() <= max_bytes).then(|| bytes.to_vec())
}
