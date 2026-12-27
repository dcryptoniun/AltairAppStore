use super::super::*;

const CONTRIBUTORS_API_URL: &str =
    "https://api.github.com/repos/dcryptoniun/AltairAppStore/contributors?per_page=100";
const CONTRIBUTORS_CACHE_TTL_SECS: u64 = 6 * 3600;
const CONTRIBUTORS_MAX_BYTES: usize = 256 * 1024;

impl AltairApp {
    /// Fetches human GitHub contributors dynamically (excluding bots like `dependabot[bot]` and
    /// `github-actions[bot]`), using a 6-hour disk cache and optional GitHub PAT to stay well
    /// within API rate limits.
    pub fn refresh_github_contributors(&mut self, force: bool, cx: &mut Context<Self>) {
        if self.state.loading_contributors {
            return;
        }
        let cache_path = self.state.paths.cache_dir.join("github_contributors.json");
        if !force
            && let Ok(meta) = std::fs::metadata(&cache_path)
            && let Ok(modified) = meta.modified()
            && modified
                .elapsed()
                .is_ok_and(|e| e.as_secs() < CONTRIBUTORS_CACHE_TTL_SECS)
            && let Ok(cached) = std::fs::read_to_string(&cache_path)
            && let Ok(list) = altair_core::parse_contributors_json(&cached)
        {
            self.state.github_contributors = list;
            self.state.contributors_error = None;
            cx.notify();
            return;
        }

        // Show stale cached contributors immediately if available while refreshing in the background.
        if self.state.github_contributors.is_empty()
            && let Ok(cached) = std::fs::read_to_string(&cache_path)
            && let Ok(list) = altair_core::parse_contributors_json(&cached)
        {
            self.state.github_contributors = list;
        }

        self.state.loading_contributors = true;
        self.state.contributors_error = None;
        cx.notify();

        let http = self.state.http.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.state.runtime.spawn(async move {
            let token = tokio::task::spawn_blocking(altair_pm::secrets::load_github_token)
                .await
                .ok()
                .flatten();
            let mut req = http
                .get(CONTRIBUTORS_API_URL)
                .header("Accept", "application/vnd.github+json")
                .header("User-Agent", "AltairAppStore")
                .timeout(Duration::from_secs(12));
            if let Some(pat) = token {
                req = req.bearer_auth(pat);
            }
            let outcome: std::result::Result<Vec<altair_core::GitHubContributor>, String> =
                match req.send().await {
                    Ok(resp) if resp.status().is_success() => {
                        match read_bounded_bytes(resp, CONTRIBUTORS_MAX_BYTES).await {
                            Some(bytes) => {
                                let raw = String::from_utf8_lossy(&bytes).into_owned();
                                match altair_core::parse_contributors_json(&raw) {
                                    Ok(list) => {
                                        if let Some(parent) = cache_path.parent() {
                                            let _ = std::fs::create_dir_all(parent);
                                        }
                                        let _ = std::fs::write(&cache_path, raw.as_bytes());
                                        Ok(list)
                                    }
                                    Err(err) => Err(format!("Invalid GitHub JSON: {err}")),
                                }
                            }
                            None => Err("Empty or oversized GitHub response.".to_string()),
                        }
                    }
                    Ok(resp) => Err(format!("GitHub API HTTP {}", resp.status().as_u16())),
                    Err(err) => Err(format!("Offline or request failed: {err}")),
                };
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

async fn read_bounded_bytes(resp: reqwest::Response, max_bytes: usize) -> Option<Vec<u8>> {
    let bytes = resp.bytes().await.ok()?;
    (bytes.len() <= max_bytes).then(|| bytes.to_vec())
}
