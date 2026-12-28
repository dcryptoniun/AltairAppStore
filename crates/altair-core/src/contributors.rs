//! GitHub repository contributor models and bot-filtering helpers.

use serde::{Deserialize, Serialize};

/// Known automation / bot GitHub logins to exclude from human contributor attribution.
const KNOWN_BOT_LOGINS: &[&str] = &[
    "dependabot",
    "dependabot-preview",
    "github-actions",
    "renovate",
    "codecov",
    "allcontributors",
    "snyk-bot",
    "pre-commit-ci",
    "stale",
    "mergify",
    "netlify",
    "vercel",
    "copilot",
    "copilot-swe-agent",
    "greenkeeper",
    "imgbot",
    "pyup-bot",
    "web-flow",
];

/// A human contributor fetched dynamically from the GitHub REST API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubContributor {
    pub login: String,
    pub html_url: String,
    pub avatar_url: String,
    pub contributions: u64,
}

/// Raw subset returned by `GET /repos/{owner}/{repo}/contributors`.
#[derive(Debug, Deserialize)]
struct RawGitHubContributor {
    login: String,
    html_url: String,
    #[serde(default)]
    avatar_url: String,
    #[serde(default)]
    contributions: u64,
    #[serde(rename = "type", default)]
    account_type: String,
}

/// Returns `true` for bot/automation accounts (`Bot` type, `[bot]` suffix, or known bot handles).
pub fn is_bot_contributor(login: &str, account_type: &str) -> bool {
    if account_type.eq_ignore_ascii_case("bot") {
        return true;
    }
    let lower = login.trim().to_ascii_lowercase();
    if lower.is_empty() || lower.ends_with("[bot]") || lower.ends_with("-bot") {
        return true;
    }
    KNOWN_BOT_LOGINS.contains(&lower.as_str())
}

fn is_safe_https_url(url: &str, required_prefix: &str) -> bool {
    url.starts_with(required_prefix)
        && url.len() > required_prefix.len()
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Parses GitHub's contributors JSON payload, filters out bots and invalid URLs,
/// deduplicates logins case-insensitively, and sorts descending by contribution count.
pub fn parse_contributors_json(
    raw_json: &str,
) -> Result<Vec<GitHubContributor>, serde_json::Error> {
    let raw: Vec<RawGitHubContributor> = serde_json::from_str(raw_json)?;
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<GitHubContributor> = raw
        .into_iter()
        .filter(|c| !is_bot_contributor(&c.login, &c.account_type))
        .filter(|c| is_safe_https_url(c.html_url.trim(), "https://github.com/"))
        .filter_map(|c| {
            let login = c.login.trim().to_string();
            let key = login.to_ascii_lowercase();
            if !seen.insert(key) {
                return None;
            }
            let avatar_raw = c.avatar_url.trim();
            let avatar_url = if is_safe_https_url(avatar_raw, "https://") {
                avatar_raw.to_string()
            } else {
                String::new()
            };
            Some(GitHubContributor {
                login,
                html_url: c.html_url.trim().to_string(),
                avatar_url,
                contributions: c.contributions,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.contributions.cmp(&a.contributions).then_with(|| {
            a.login
                .to_ascii_lowercase()
                .cmp(&b.login.to_ascii_lowercase())
        })
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_bots_and_sorts_human_contributors() {
        let json = r#"[
            {"login": "dependabot[bot]", "type": "Bot", "html_url": "https://github.com/apps/dependabot", "avatar_url": "", "contributions": 20},
            {"login": "github-actions[bot]", "type": "Bot", "html_url": "https://github.com/apps/github-actions", "avatar_url": "", "contributions": 10},
            {"login": "renovate", "type": "User", "html_url": "https://github.com/renovate", "avatar_url": "", "contributions": 5},
            {"login": "custom-bot", "type": "User", "html_url": "https://github.com/custom-bot", "avatar_url": "", "contributions": 3},
            {"login": "VoronUA1", "type": "User", "html_url": "https://github.com/VoronUA1", "avatar_url": "https://avatars.githubusercontent.com/u/66647299?v=4", "contributions": 2},
            {"login": "voronua1", "type": "User", "html_url": "https://github.com/VoronUA1", "avatar_url": "https://avatars.githubusercontent.com/u/66647299?v=4", "contributions": 99},
            {"login": "dcryptoniun", "type": "User", "html_url": "https://github.com/dcryptoniun", "avatar_url": "javascript:alert(1)", "contributions": 45},
            {"login": "badlink", "type": "User", "html_url": "javascript:alert(1)", "avatar_url": "", "contributions": 99},
            {"login": "spacelink", "type": "User", "html_url": "https://github.com/bad url", "avatar_url": "", "contributions": 50},
            {"login": "web-flow", "type": "User", "html_url": "https://github.com/web-flow", "avatar_url": "", "contributions": 5}
        ]"#;
        let parsed = parse_contributors_json(json).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].login, "dcryptoniun");
        assert_eq!(parsed[0].contributions, 45);
        assert!(parsed[0].avatar_url.is_empty());
        assert_eq!(parsed[1].login, "VoronUA1");
        assert_eq!(parsed[1].contributions, 2);
        assert!(parsed[1].avatar_url.starts_with("https://"));
    }

    #[test]
    fn detects_bot_variants() {
        assert!(is_bot_contributor("dependabot[bot]", "Bot"));
        assert!(is_bot_contributor("github-actions[bot]", "User"));
        assert!(is_bot_contributor("SomeAutomation", "Bot"));
        assert!(is_bot_contributor("snyk-bot", "User"));
        assert!(is_bot_contributor("copilot", "User"));
        assert!(is_bot_contributor("web-flow", "User"));
        assert!(!is_bot_contributor("VoronUA1", "User"));
        assert!(!is_bot_contributor("dcryptoniun", "User"));
        assert!(!is_bot_contributor("robotica", "User"));
    }
}
