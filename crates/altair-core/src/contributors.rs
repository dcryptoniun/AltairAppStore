//! GitHub repository contributor models, cross-repo merging, stamps, and bot filtering.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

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

/// Canonical repository maintainers shown first with a `Maintainer` pill.
const MAINTAINER_LOGINS: &[&str] = &["dcryptoniun"];

/// Display order for Altair ecosystem repositories.
const REPO_ORDER: &[&str] = &["app", "catalog", "website"];

/// Display order for earned contributor stamps.
const STAMP_ORDER: &[&str] = &[
    "curator",
    "supernova",
    "catalog",
    "polyglot",
    "fixer",
    "builder",
    "stylist",
    "engineer",
    "scribe",
    "spark",
];

/// Metadata for rendering a contributor stamp badge cleanly in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContributorStampMeta {
    pub id: &'static str,
    pub emoji: &'static str,
    pub label: &'static str,
    pub tooltip: &'static str,
}

/// Returns display metadata for a canonical stamp ID, if recognized.
pub fn stamp_meta(id: &str) -> Option<ContributorStampMeta> {
    let meta = match id {
        "curator" => ContributorStampMeta {
            id: "curator",
            emoji: "📦",
            label: "Curator",
            tooltip: "Added a new curated app manifest",
        },
        "supernova" => ContributorStampMeta {
            id: "supernova",
            emoji: "🌠",
            label: "Supernova",
            tooltip: "Added 50+ new apps in a single merged PR",
        },
        "catalog" => ContributorStampMeta {
            id: "catalog",
            emoji: "📋",
            label: "Catalog",
            tooltip: "Improved an existing app, category, or pack",
        },
        "polyglot" => ContributorStampMeta {
            id: "polyglot",
            emoji: "🌐",
            label: "Polyglot",
            tooltip: "Added or improved translations",
        },
        "fixer" => ContributorStampMeta {
            id: "fixer",
            emoji: "🔧",
            label: "Fixer",
            tooltip: "Fixed a bug in Altair",
        },
        "builder" => ContributorStampMeta {
            id: "builder",
            emoji: "⚙️",
            label: "Builder",
            tooltip: "Shipped a new feature in Altair",
        },
        "stylist" => ContributorStampMeta {
            id: "stylist",
            emoji: "🎨",
            label: "Stylist",
            tooltip: "Worked on themes, UI polish, or the website",
        },
        "engineer" => ContributorStampMeta {
            id: "engineer",
            emoji: "🏗️",
            label: "Engineer",
            tooltip: "Worked on packaging, CI, scripts, or CLI",
        },
        "scribe" => ContributorStampMeta {
            id: "scribe",
            emoji: "🧭",
            label: "Scribe",
            tooltip: "Improved documentation",
        },
        "spark" => ContributorStampMeta {
            id: "spark",
            emoji: "💡",
            label: "Spark",
            tooltip: "Credited for an idea built by someone else",
        },
        _ => return None,
    };
    Some(meta)
}

/// Returns the short UI pill label for an Altair repo key.
pub fn repo_badge_label(key: &str) -> Option<&'static str> {
    match key {
        "app" => Some("App"),
        "catalog" => Some("Catalog"),
        "website" => Some("Web"),
        _ => None,
    }
}

/// Returns the display title for a crew rank slug.
pub fn rank_display_label(rank: &str) -> Option<&'static str> {
    match rank {
        "stargazer" => Some("Stargazer"),
        "navigator" => Some("Navigator"),
        "pathfinder" => Some("Pathfinder"),
        "pilot" => Some("Pilot"),
        "commander" => Some("Commander"),
        _ => None,
    }
}

/// A human contributor aggregated across Altair GitHub repositories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubContributor {
    pub login: String,
    pub html_url: String,
    #[serde(default)]
    pub avatar_url: String,
    #[serde(default)]
    pub contributions: u64,
    #[serde(default)]
    pub merged_prs: u64,
    #[serde(default)]
    pub repos: Vec<String>,
    #[serde(default)]
    pub rank: Option<String>,
    #[serde(default)]
    pub stamps: Vec<String>,
    #[serde(default)]
    pub is_maintainer: bool,
}

/// Aggregated cross-repo feed emitted at `https://altair.gerstudio.com/data/contributors.json`.
#[derive(Debug, Clone, Deserialize)]
struct ContributorsFeed {
    #[serde(default)]
    contributors: Vec<GitHubContributor>,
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

/// Returns `true` if the login belongs to a canonical Altair maintainer.
pub fn is_maintainer_login(login: &str) -> bool {
    let lower = login.trim().to_ascii_lowercase();
    MAINTAINER_LOGINS.contains(&lower.as_str())
}

fn is_safe_https_url(url: &str, required_prefix: &str) -> bool {
    url.starts_with(required_prefix)
        && url.len() > required_prefix.len()
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn order_repos(repos: impl IntoIterator<Item = String>) -> Vec<String> {
    let set: HashSet<String> = repos
        .into_iter()
        .map(|r| r.trim().to_ascii_lowercase())
        .filter(|r| repo_badge_label(r).is_some())
        .collect();
    REPO_ORDER
        .iter()
        .filter(|r| set.contains(**r))
        .map(|r| (*r).to_string())
        .collect()
}

fn order_stamps(stamps: impl IntoIterator<Item = String>) -> Vec<String> {
    let set: HashSet<String> = stamps
        .into_iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| stamp_meta(s).is_some())
        .collect();
    STAMP_ORDER
        .iter()
        .filter(|s| set.contains(**s))
        .map(|s| (*s).to_string())
        .collect()
}

fn sort_contributors(out: &mut [GitHubContributor]) {
    out.sort_by(|a, b| {
        b.is_maintainer
            .cmp(&a.is_maintainer)
            .then_with(|| b.merged_prs.cmp(&a.merged_prs))
            .then_with(|| b.contributions.cmp(&a.contributions))
            .then_with(|| {
                a.login
                    .to_ascii_lowercase()
                    .cmp(&b.login.to_ascii_lowercase())
            })
    });
}

/// Parses GitHub's single-repo contributors JSON payload, filters out bots and invalid URLs,
/// deduplicates logins case-insensitively, and sorts maintainers first then descending by count.
pub fn parse_contributors_json(
    raw_json: &str,
) -> Result<Vec<GitHubContributor>, serde_json::Error> {
    let raw: Vec<RawGitHubContributor> = serde_json::from_str(raw_json)?;
    let mut seen = HashSet::new();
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
            let is_maintainer = is_maintainer_login(&login);
            Some(GitHubContributor {
                login,
                html_url: c.html_url.trim().to_string(),
                avatar_url,
                contributions: c.contributions,
                merged_prs: 0,
                repos: Vec::new(),
                rank: None,
                stamps: Vec::new(),
                is_maintainer,
            })
        })
        .collect();
    sort_contributors(&mut out);
    Ok(out)
}

/// Parses the aggregated cross-repo `contributors.json` feed (with strict URL/bot/stamp validation).
pub fn parse_contributors_feed_json(
    raw_json: &str,
) -> Result<Vec<GitHubContributor>, serde_json::Error> {
    let feed: ContributorsFeed = serde_json::from_str(raw_json)?;
    let mut seen = HashSet::new();
    let mut out: Vec<GitHubContributor> = feed
        .contributors
        .into_iter()
        .filter(|c| !is_bot_contributor(&c.login, ""))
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
            let is_maintainer = c.is_maintainer || is_maintainer_login(&login);
            let rank = if is_maintainer {
                None
            } else {
                c.rank
                    .as_deref()
                    .map(|r| r.trim().to_ascii_lowercase())
                    .filter(|r| rank_display_label(r).is_some())
            };
            Some(GitHubContributor {
                login,
                html_url: c.html_url.trim().to_string(),
                avatar_url,
                contributions: c.contributions,
                merged_prs: c.merged_prs,
                repos: order_repos(c.repos),
                rank,
                stamps: order_stamps(c.stamps),
                is_maintainer,
            })
        })
        .collect();
    sort_contributors(&mut out);
    Ok(out)
}

/// Merges contributor lists fetched from multiple Altair repositories (REST API fallback path).
pub fn merge_repo_contributors(
    repo_batches: &[(&str, Vec<GitHubContributor>)],
) -> Vec<GitHubContributor> {
    let mut merged: HashMap<String, (GitHubContributor, BTreeSet<String>)> = HashMap::new();
    for (repo_key, list) in repo_batches {
        for c in list {
            if is_bot_contributor(&c.login, "") {
                continue;
            }
            let key = c.login.trim().to_ascii_lowercase();
            let entry = merged.entry(key).or_insert_with(|| {
                let mut base = c.clone();
                base.contributions = 0;
                base.merged_prs = 0;
                base.is_maintainer = base.is_maintainer || is_maintainer_login(&base.login);
                (base, BTreeSet::new())
            });
            entry.0.contributions = entry.0.contributions.saturating_add(c.contributions);
            entry.0.merged_prs = entry.0.merged_prs.saturating_add(c.merged_prs);
            if entry.0.avatar_url.is_empty() && !c.avatar_url.is_empty() {
                entry.0.avatar_url = c.avatar_url.clone();
            }
            if repo_badge_label(repo_key).is_some() {
                entry.1.insert((*repo_key).to_string());
            }
        }
    }
    let mut out: Vec<GitHubContributor> = merged
        .into_values()
        .map(|(mut c, repo_set)| {
            c.repos = order_repos(repo_set);
            c
        })
        .collect();
    sort_contributors(&mut out);
    out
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
        assert!(parsed[0].is_maintainer);
        assert_eq!(parsed[0].contributions, 45);
        assert!(parsed[0].avatar_url.is_empty());
        assert_eq!(parsed[1].login, "VoronUA1");
        assert!(!parsed[1].is_maintainer);
        assert_eq!(parsed[1].contributions, 2);
        assert!(parsed[1].avatar_url.starts_with("https://"));
    }

    #[test]
    fn parses_cross_repo_feed_with_ranks_and_stamps() {
        let json = r#"{
            "schema_version": 1,
            "generated_at": "2026-12-28T06:00:00Z",
            "contributors": [
                {"login": "VoronUA1", "html_url": "https://github.com/VoronUA1", "avatar_url": "https://avatars.githubusercontent.com/u/1", "contributions": 1, "merged_prs": 1, "repos": ["app"], "rank": "stargazer", "stamps": ["polyglot", "unknown-stamp"]},
                {"login": "BlueSkyID666", "html_url": "https://github.com/BlueSkyID666", "avatar_url": "", "contributions": 1, "merged_prs": 1, "repos": ["catalog", "scoop"], "rank": "stargazer", "stamps": ["curator"]},
                {"login": "dcryptoniun", "html_url": "https://github.com/dcryptoniun", "avatar_url": "", "contributions": 100, "merged_prs": 60, "repos": ["website", "app", "catalog"], "rank": "commander", "stamps": ["builder", "fixer"], "is_maintainer": true},
                {"login": "dependabot[bot]", "html_url": "https://github.com/apps/dependabot", "contributions": 99}
            ]
        }"#;
        let parsed = parse_contributors_feed_json(json).unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].login, "dcryptoniun");
        assert!(parsed[0].is_maintainer);
        assert!(parsed[0].rank.is_none());
        assert_eq!(parsed[0].repos, vec!["app", "catalog", "website"]);
        assert_eq!(parsed[1].login, "BlueSkyID666");
        assert_eq!(parsed[1].repos, vec!["catalog"]);
        assert_eq!(parsed[1].stamps, vec!["curator"]);
        assert_eq!(parsed[2].login, "VoronUA1");
        assert_eq!(parsed[2].stamps, vec!["polyglot"]);
    }

    #[test]
    fn merges_multi_repo_fallback_batches_with_maintainer_first() {
        let app_list = vec![
            GitHubContributor {
                login: "VoronUA1".into(),
                html_url: "https://github.com/VoronUA1".into(),
                avatar_url: String::new(),
                contributions: 1,
                merged_prs: 0,
                repos: Vec::new(),
                rank: None,
                stamps: Vec::new(),
                is_maintainer: false,
            },
            GitHubContributor {
                login: "dcryptoniun".into(),
                html_url: "https://github.com/dcryptoniun".into(),
                avatar_url: String::new(),
                contributions: 50,
                merged_prs: 0,
                repos: Vec::new(),
                rank: None,
                stamps: Vec::new(),
                is_maintainer: true,
            },
        ];
        let cat_list = vec![
            GitHubContributor {
                login: "BlueSkyID666".into(),
                html_url: "https://github.com/BlueSkyID666".into(),
                avatar_url: String::new(),
                contributions: 1,
                merged_prs: 0,
                repos: Vec::new(),
                rank: None,
                stamps: Vec::new(),
                is_maintainer: false,
            },
            GitHubContributor {
                login: "dcryptoniun".into(),
                html_url: "https://github.com/dcryptoniun".into(),
                avatar_url: String::new(),
                contributions: 40,
                merged_prs: 0,
                repos: Vec::new(),
                rank: None,
                stamps: Vec::new(),
                is_maintainer: false,
            },
        ];
        let merged = merge_repo_contributors(&[("app", app_list), ("catalog", cat_list)]);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].login, "dcryptoniun");
        assert!(merged[0].is_maintainer);
        assert_eq!(merged[0].contributions, 90);
        assert_eq!(merged[0].repos, vec!["app", "catalog"]);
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
