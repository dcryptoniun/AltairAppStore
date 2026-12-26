//! Release-metadata fetchers and parsers for external non-GitHub release hosts:
//! GitLab (`gitlab.com` and self-hosted HTTPS instances), Gitea / Forgejo / Codeberg,
//! itch.io (version tracking & browser link only; downloads require itch.io web/butler),
//! and structured JSON emulator/app feeds (starting with Dolphin Emulator).

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::net::{IpAddr, Ipv6Addr};
use std::time::Duration;

const EXTERNAL_API_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_EXTERNAL_BODY_BYTES: usize = 2 * 1024 * 1024;
const DOLPHIN_BETA_FEED_URL: &str = "https://dolphin-emu.org/download/list/beta/1/";
const DOLPHIN_RELEASE_FEED_URL: &str = "https://dolphin-emu.org/download/list/release/1/";

/// Supported external release-tracking sources outside GitHub Releases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExternalReleaseSource {
    /// GitLab REST API v4 (`/api/v4/projects/<encoded>/releases/permalink/latest`).
    GitLab,
    /// Gitea / Forgejo / Codeberg REST API v1 (`/api/v1/repos/<owner>/<repo>/releases/latest`).
    Gitea,
    /// itch.io public game page HTML parser (version check & release page link only).
    ItchIo,
    /// Dolphin Emulator official JSON download feed (`beta` or `release`).
    Dolphin,
}

impl ExternalReleaseSource {
    pub const fn accepted_cli_values() -> &'static str {
        "gitlab, gitea (forgejo, codeberg), itchio (itch), dolphin"
    }

    pub fn parse_cli(raw: &str) -> std::result::Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "gitlab" | "gl" => Ok(Self::GitLab),
            "gitea" | "forgejo" | "codeberg" => Ok(Self::Gitea),
            "itch" | "itchio" | "itch.io" => Ok(Self::ItchIo),
            "dolphin" | "dolphin-emu" => Ok(Self::Dolphin),
            other => Err(format!(
                "Unsupported external release source '{other}'. Accepted values: {}",
                Self::accepted_cli_values()
            )),
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::GitLab => "gitlab",
            Self::Gitea => "gitea",
            Self::ItchIo => "itchio",
            Self::Dolphin => "dolphin",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::GitLab => "GitLab",
            Self::Gitea => "Gitea / Codeberg",
            Self::ItchIo => "itch.io",
            Self::Dolphin => "Dolphin Emulator",
        }
    }

    /// Returns `true` when this source provides direct downloadable asset URLs.
    pub const fn supports_direct_download(self) -> bool {
        !matches!(self, Self::ItchIo)
    }
}

/// Indicates whether Altair can download an asset directly or should open the browser page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExternalDownloadMode {
    DirectAsset,
    BrowserOnly,
}

/// Single release artifact returned by an external release host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalReleaseAsset {
    pub name: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    pub is_windows: bool,
}

/// Normalized release record returned across GitLab, Gitea/Forgejo/Codeberg, itch.io, and Dolphin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalReleaseInfo {
    pub source: ExternalReleaseSource,
    pub target: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    pub download_mode: ExternalDownloadMode,
    pub assets: Vec<ExternalReleaseAsset>,
}

/// Returns `true` when `raw` is a public HTTPS URL without credentials or local/private IP literals.
pub fn validate_external_https_url(raw: &str) -> Result<reqwest::Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(anyhow!(
            "Release URL cannot be empty or contain control characters"
        ));
    }
    let parsed =
        reqwest::Url::parse(trimmed).with_context(|| format!("Invalid URL '{trimmed}'"))?;
    if parsed.scheme() != "https" {
        return Err(anyhow!(
            "Only https:// release URLs are permitted (got '{}')",
            parsed.scheme()
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(anyhow!(
            "Release URLs must not contain embedded credentials"
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| anyhow!("Release URL is missing a host"))?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return Err(anyhow!("Refusing local/internal host '{host}'"));
    }
    let bare_host = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare_host.parse::<IpAddr>()
        && is_disallowed_ip(ip)
    {
        return Err(anyhow!("Refusing private or reserved IP literal '{ip}'"));
    }
    Ok(parsed)
}

fn is_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_unspecified()
                || v4.is_multicast()
                || (a == 100 && (64..=127).contains(&b)) // RFC 6598 CGNAT
        }
        IpAddr::V6(v6) => is_disallowed_ipv6(v6),
    }
}

fn is_disallowed_ipv6(v6: Ipv6Addr) -> bool {
    if let Some(mapped) = v6.to_ipv4_mapped() {
        return is_disallowed_ip(IpAddr::V4(mapped));
    }
    let seg0 = v6.segments()[0];
    v6.is_loopback()
        || v6.is_unspecified()
        || v6.is_multicast()
        || (seg0 & 0xFE00) == 0xFC00 // ULA fc00::/7
        || (seg0 & 0xFFC0) == 0xFE80 // Link-local fe80::/10
}

/// Validates path segments (no empty, `.`, `..`, control chars, or query/fragment delimiters).
fn validate_clean_path_segments(segments: &[&str], label: &str) -> Result<Vec<String>> {
    let mut out = Vec::with_capacity(segments.len());
    for seg in segments {
        let s = seg.trim();
        if s.is_empty()
            || s == "."
            || s == ".."
            || s.chars()
                .any(|c| c.is_control() || matches!(c, '\\' | '?' | '#' | ' '))
        {
            return Err(anyhow!("Invalid {label} segment '{seg}'"));
        }
        out.push(s.to_string());
    }
    Ok(out)
}

fn percent_encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_nibble(b >> 4));
            out.push(hex_nibble(b & 0x0F));
        }
    }
    out
}

fn hex_nibble(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'A' + (n - 10)) as char,
        _ => '0',
    }
}

/// Resolves a GitLab project target (`group/project`, `host/group/project`, or `https://host/group/project`)
/// into `(normalized_target, api_url)`.
pub fn resolve_gitlab_api_url(target: &str) -> Result<(String, String)> {
    let trimmed = target.trim().trim_end_matches('/').trim_end_matches(".git");
    if trimmed.is_empty() {
        return Err(anyhow!("GitLab target cannot be empty"));
    }
    let (host, raw_path) = if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        let parsed = validate_external_https_url(trimmed)?;
        let h = parsed
            .host_str()
            .ok_or_else(|| anyhow!("GitLab URL is missing host"))?
            .to_ascii_lowercase();
        let p = parsed.path().trim_matches('/').to_string();
        (h, p)
    } else if let Some((first, rest)) = trimmed.split_once('/')
        && first.contains('.')
    {
        let probe = validate_external_https_url(&format!("https://{first}/"))?;
        let h = probe
            .host_str()
            .ok_or_else(|| anyhow!("GitLab host missing"))?
            .to_ascii_lowercase();
        (h, rest.trim_matches('/').to_string())
    } else {
        (
            "gitlab.com".to_string(),
            trimmed.trim_matches('/').to_string(),
        )
    };
    let raw_segs: Vec<&str> = raw_path.split('/').collect();
    if raw_segs.len() < 2 {
        return Err(anyhow!(
            "GitLab target must be 'group/project' or 'host/group/project' (got '{target}')"
        ));
    }
    let clean_segs = validate_clean_path_segments(&raw_segs, "GitLab project path")?;
    let project_path = clean_segs.join("/");
    let encoded_project = percent_encode_component(&project_path);
    let api_url =
        format!("https://{host}/api/v4/projects/{encoded_project}/releases/permalink/latest");
    validate_external_https_url(&api_url)?;
    Ok((format!("{host}/{project_path}"), api_url))
}

/// Resolves a Gitea / Forgejo / Codeberg repository target (`codeberg.org/owner/repo`, `host/owner/repo`,
/// bare `owner/repo` defaulting to `codeberg.org`, or `https://host/owner/repo`) into `(normalized_target, api_url)`.
pub fn resolve_gitea_api_url(target: &str) -> Result<(String, String)> {
    let trimmed = target.trim().trim_end_matches('/').trim_end_matches(".git");
    if trimmed.is_empty() {
        return Err(anyhow!("Gitea/Codeberg target cannot be empty"));
    }
    let (host, raw_path) = if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        let parsed = validate_external_https_url(trimmed)?;
        let h = parsed
            .host_str()
            .ok_or_else(|| anyhow!("Gitea URL is missing host"))?
            .to_ascii_lowercase();
        let p = parsed.path().trim_matches('/').to_string();
        (h, p)
    } else if let Some((first, rest)) = trimmed.split_once('/')
        && first.contains('.')
    {
        let probe = validate_external_https_url(&format!("https://{first}/"))?;
        let h = probe
            .host_str()
            .ok_or_else(|| anyhow!("Gitea host missing"))?
            .to_ascii_lowercase();
        (h, rest.trim_matches('/').to_string())
    } else {
        (
            "codeberg.org".to_string(),
            trimmed.trim_matches('/').to_string(),
        )
    };
    let raw_segs: Vec<&str> = raw_path.split('/').collect();
    if raw_segs.len() != 2 {
        return Err(anyhow!(
            "Gitea/Codeberg target must be 'owner/repo' or 'host/owner/repo' (got '{target}')"
        ));
    }
    let clean_segs = validate_clean_path_segments(&raw_segs, "Gitea repo path")?;
    let owner = percent_encode_component(&clean_segs[0]);
    let repo = percent_encode_component(&clean_segs[1]);
    let api_url = format!("https://{host}/api/v1/repos/{owner}/{repo}/releases/latest");
    validate_external_https_url(&api_url)?;
    Ok((
        format!("{host}/{}/{}", clean_segs[0], clean_segs[1]),
        api_url,
    ))
}

/// Validates and normalizes an `itch.io` game page URL (`creator.itch.io/game` or `https://creator.itch.io/game`).
pub fn resolve_itchio_page_url(target: &str) -> Result<(String, String)> {
    let trimmed = target.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(anyhow!("itch.io target cannot be empty"));
    }
    let candidate = if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = validate_external_https_url(&candidate)?;
    let host = parsed
        .host_str()
        .ok_or_else(|| anyhow!("itch.io URL is missing host"))?
        .to_ascii_lowercase();
    if !host.ends_with(".itch.io") || host == "itch.io" {
        return Err(anyhow!(
            "itch.io target must be under '<creator>.itch.io/<game>' (got host '{host}')"
        ));
    }
    let segs: Vec<&str> = parsed
        .path()
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    if segs.is_empty() {
        return Err(anyhow!(
            "itch.io target must include a game slug (e.g. 'creator.itch.io/game')"
        ));
    }
    let clean_segs = validate_clean_path_segments(&segs, "itch.io game path")?;
    let page_url = format!("https://{host}/{}", clean_segs.join("/"));
    Ok((format!("{host}/{}", clean_segs.join("/")), page_url))
}

/// Resolves Dolphin Emulator official JSON download feed channel (`beta` default, or `release`).
pub fn resolve_dolphin_feed_url(channel: &str) -> Result<(String, String)> {
    match channel.trim().to_ascii_lowercase().as_str() {
        "" | "beta" | "default" => Ok((
            "dolphin:beta".to_string(),
            DOLPHIN_BETA_FEED_URL.to_string(),
        )),
        "release" | "stable" => Ok((
            "dolphin:release".to_string(),
            DOLPHIN_RELEASE_FEED_URL.to_string(),
        )),
        other => Err(anyhow!(
            "Unsupported Dolphin feed channel '{other}'. Use 'beta' or 'release'."
        )),
    }
}

/// Returns `true` if a release asset name looks like a Windows installer or archive.
pub fn is_windows_asset_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    let has_win_ext = lower.ends_with(".exe")
        || lower.ends_with(".msi")
        || lower.ends_with(".msix")
        || lower.ends_with(".msixbundle")
        || lower.ends_with(".zip")
        || lower.ends_with(".7z");
    if !has_win_ext {
        return false;
    }
    let explicitly_non_windows = lower.contains("linux")
        || lower.contains("macos")
        || lower.contains("darwin")
        || lower.contains("appimage")
        || lower.contains("freebsd")
        || lower.contains("android");
    !explicitly_non_windows
}

/// Parses a GitLab Releases REST API v4 JSON response.
pub fn parse_gitlab_release_json(target: &str, body: &str) -> Result<ExternalReleaseInfo> {
    let root: Value = serde_json::from_str(body).context("Invalid GitLab release JSON")?;
    let obj = root
        .as_object()
        .ok_or_else(|| anyhow!("GitLab release response was not a JSON object"))?;
    let version = obj
        .get("tag_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("GitLab release missing tag_name"))?
        .to_string();
    let published_at = obj
        .get("released_at")
        .and_then(Value::as_str)
        .map(str::to_string);
    let page_url = obj
        .get("_links")
        .and_then(Value::as_object)
        .and_then(|l| l.get("self"))
        .and_then(Value::as_str)
        .filter(|u| validate_external_https_url(u).is_ok())
        .map(str::to_string);
    let notes = obj
        .get("description")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut assets = Vec::new();
    if let Some(links) = obj
        .get("assets")
        .and_then(Value::as_object)
        .and_then(|a| a.get("links"))
        .and_then(Value::as_array)
    {
        for link in links {
            let Some(lo) = link.as_object() else {
                continue;
            };
            let name = lo
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let raw_url = lo
                .get("direct_asset_url")
                .and_then(Value::as_str)
                .filter(|u| !u.trim().is_empty())
                .or_else(|| lo.get("url").and_then(Value::as_str))
                .unwrap_or("");
            if name.is_empty() || validate_external_https_url(raw_url).is_err() {
                continue;
            }
            let is_windows = is_windows_asset_name(&name) || is_windows_asset_name(raw_url);
            assets.push(ExternalReleaseAsset {
                name,
                url: raw_url.to_string(),
                size_bytes: None,
                is_windows,
            });
        }
    }

    Ok(ExternalReleaseInfo {
        source: ExternalReleaseSource::GitLab,
        target: target.to_string(),
        version,
        published_at,
        page_url,
        notes,
        download_mode: if assets.is_empty() {
            ExternalDownloadMode::BrowserOnly
        } else {
            ExternalDownloadMode::DirectAsset
        },
        assets,
    })
}

/// Parses a Gitea / Forgejo / Codeberg Releases REST API v1 JSON response.
pub fn parse_gitea_release_json(target: &str, body: &str) -> Result<ExternalReleaseInfo> {
    let root: Value = serde_json::from_str(body).context("Invalid Gitea release JSON")?;
    let obj = root
        .as_object()
        .ok_or_else(|| anyhow!("Gitea release response was not a JSON object"))?;
    let version = obj
        .get("tag_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("Gitea release missing tag_name"))?
        .to_string();
    let published_at = obj
        .get("published_at")
        .and_then(Value::as_str)
        .map(str::to_string);
    let page_url = obj
        .get("html_url")
        .and_then(Value::as_str)
        .filter(|u| validate_external_https_url(u).is_ok())
        .map(str::to_string);
    let notes = obj
        .get("body")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut assets = Vec::new();
    if let Some(arr) = obj.get("assets").and_then(Value::as_array) {
        for item in arr {
            let Some(ao) = item.as_object() else {
                continue;
            };
            let name = ao
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let raw_url = ao
                .get("browser_download_url")
                .and_then(Value::as_str)
                .unwrap_or("");
            if name.is_empty() || validate_external_https_url(raw_url).is_err() {
                continue;
            }
            let size_bytes = ao.get("size").and_then(Value::as_u64);
            let is_windows = is_windows_asset_name(&name);
            assets.push(ExternalReleaseAsset {
                name,
                url: raw_url.to_string(),
                size_bytes,
                is_windows,
            });
        }
    }

    Ok(ExternalReleaseInfo {
        source: ExternalReleaseSource::Gitea,
        target: target.to_string(),
        version,
        published_at,
        page_url,
        notes,
        download_mode: if assets.is_empty() {
            ExternalDownloadMode::BrowserOnly
        } else {
            ExternalDownloadMode::DirectAsset
        },
        assets,
    })
}

/// Parses an `itch.io` game page upload listing using bounded string scanning (no regex).
/// Always returns `ExternalDownloadMode::BrowserOnly` with empty `assets` because itch.io
/// downloads require browser/butler session tokens.
pub fn parse_itchio_page_html(
    target: &str,
    page_url: &str,
    html: &str,
    preferred_asset_substr: Option<&str>,
) -> Result<ExternalReleaseInfo> {
    #[derive(Debug)]
    struct UploadItem {
        name: String,
        version: Option<String>,
        date: Option<String>,
        is_windows: bool,
    }

    let marker = "class=\"name\">";
    let mut uploads = Vec::new();
    let mut search_from = 0usize;
    let mut starts = Vec::new();
    while let Some(rel) = html[search_from..].find(marker) {
        let abs = search_from + rel;
        starts.push(abs);
        search_from = abs + marker.len();
    }
    if starts.is_empty() {
        return Err(anyhow!("No downloadable uploads found on itch.io page"));
    }

    for (idx, &start) in starts.iter().enumerate() {
        let end = starts
            .get(idx + 1)
            .copied()
            .unwrap_or_else(|| (start + 4_000).min(html.len()));
        let chunk = &html[start..end];
        let name_start = start + marker.len();
        let Some(name_end_rel) = html[name_start..end].find("</strong>") else {
            continue;
        };
        let raw_name = &html[name_start..name_start + name_end_rel];
        let name = decode_html_entities(&strip_html_tags(raw_name))
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }

        let version = extract_between(chunk, "class=\"version_name\">", "</span>").and_then(|v| {
            let cleaned = decode_html_entities(&strip_html_tags(v)).trim().to_string();
            cleaned
                .strip_prefix("Version ")
                .or_else(|| cleaned.strip_prefix("version "))
                .or(Some(cleaned.as_str()))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        });

        let date = extract_between(chunk, "<abbr title=\"", "\"").and_then(|d| {
            let t = d.trim();
            (!t.is_empty()).then(|| t.to_string())
        });

        let is_windows = chunk.to_ascii_lowercase().contains("icon-windows");
        uploads.push(UploadItem {
            name,
            version,
            date,
            is_windows,
        });
    }

    if uploads.is_empty() {
        return Err(anyhow!("No readable upload entries found on itch.io page"));
    }

    let pref = preferred_asset_substr
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let pick_idx = pref
        .as_deref()
        .and_then(|needle| {
            uploads
                .iter()
                .position(|u| u.name.to_ascii_lowercase().contains(needle))
        })
        .or_else(|| uploads.iter().position(|u| u.is_windows))
        .unwrap_or(0);

    let chosen = &uploads[pick_idx];
    let version = chosen
        .version
        .clone()
        .unwrap_or_else(|| chosen.name.clone());
    Ok(ExternalReleaseInfo {
        source: ExternalReleaseSource::ItchIo,
        target: target.to_string(),
        version,
        published_at: chosen.date.clone(),
        page_url: Some(page_url.to_string()),
        notes: Some(format!(
            "Latest upload: {} (open the itch.io page to download)",
            chosen.name
        )),
        download_mode: ExternalDownloadMode::BrowserOnly,
        assets: Vec::new(),
    })
}

/// Parses a Dolphin Emulator official JSON release feed response (object or 1-element array).
pub fn parse_dolphin_feed_json(target: &str, body: &str) -> Result<ExternalReleaseInfo> {
    let root: Value = serde_json::from_str(body).context("Invalid Dolphin feed JSON")?;
    let obj = root
        .as_object()
        .or_else(|| {
            root.as_array()
                .and_then(|a| a.first())
                .and_then(Value::as_object)
        })
        .ok_or_else(|| anyhow!("Dolphin feed JSON did not contain a release object"))?;
    let version = obj
        .get("shortrev")
        .or_else(|| obj.get("version"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("Dolphin feed entry missing shortrev"))?
        .to_string();
    let published_at = obj.get("date").and_then(Value::as_str).map(str::to_string);
    let notes = obj
        .get("changelog_html")
        .and_then(Value::as_str)
        .map(|raw| {
            decode_html_entities(&strip_html_tags(raw))
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty());

    let mut assets = Vec::new();
    if let Some(arr) = obj.get("artifacts").and_then(Value::as_array) {
        for item in arr {
            let Some(ao) = item.as_object() else {
                continue;
            };
            let system = ao
                .get("system")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_win_sys = system.contains("windows");
            if !is_win_sys {
                continue;
            }
            let raw_url = ao.get("url").and_then(Value::as_str).unwrap_or("");
            if validate_external_https_url(raw_url).is_err() {
                continue;
            }
            let name = raw_url
                .rsplit(['/', '\\'])
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or("dolphin-windows")
                .to_string();
            assets.push(ExternalReleaseAsset {
                name,
                url: raw_url.to_string(),
                size_bytes: None,
                is_windows: true,
            });
        }
    }

    Ok(ExternalReleaseInfo {
        source: ExternalReleaseSource::Dolphin,
        target: target.to_string(),
        version,
        published_at,
        page_url: Some("https://dolphin-emu.org/download/".to_string()),
        notes,
        download_mode: if assets.is_empty() {
            ExternalDownloadMode::BrowserOnly
        } else {
            ExternalDownloadMode::DirectAsset
        },
        assets,
    })
}

/// Fetches the latest release metadata from an external release host over public HTTPS only.
pub async fn fetch_external_release(
    client: &reqwest::Client,
    source: ExternalReleaseSource,
    target: &str,
    preferred_asset_substr: Option<&str>,
) -> Result<ExternalReleaseInfo> {
    let (norm_target, url) = match source {
        ExternalReleaseSource::GitLab => resolve_gitlab_api_url(target)?,
        ExternalReleaseSource::Gitea => resolve_gitea_api_url(target)?,
        ExternalReleaseSource::ItchIo => resolve_itchio_page_url(target)?,
        ExternalReleaseSource::Dolphin => resolve_dolphin_feed_url(target)?,
    };

    let accept = if matches!(source, ExternalReleaseSource::ItchIo) {
        "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"
    } else {
        "application/json"
    };
    let resp = client
        .get(&url)
        .timeout(EXTERNAL_API_TIMEOUT)
        .header(reqwest::header::ACCEPT, accept)
        .send()
        .await
        .with_context(|| format!("Request to {} failed", source.display_name()))?;
    let final_url = resp.url().clone();
    validate_external_https_url(final_url.as_str())
        .context("Redirected to disallowed external URL")?;
    let status = resp.status();
    if !status.is_success() {
        return Err(anyhow!(
            "{} returned HTTP {} for '{}'",
            source.display_name(),
            status,
            norm_target
        ));
    }
    let body = read_bounded_utf8(resp, MAX_EXTERNAL_BODY_BYTES).await?;

    match source {
        ExternalReleaseSource::GitLab => parse_gitlab_release_json(&norm_target, &body),
        ExternalReleaseSource::Gitea => parse_gitea_release_json(&norm_target, &body),
        ExternalReleaseSource::ItchIo => parse_itchio_page_html(
            &norm_target,
            final_url.as_str(),
            &body,
            preferred_asset_substr,
        ),
        ExternalReleaseSource::Dolphin => parse_dolphin_feed_json(&norm_target, &body),
    }
}

const MAX_EXTERNAL_ASSET_BYTES: u64 = 250 * 1024 * 1024;
const EXTERNAL_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);

/// Picks the best Windows asset from an `ExternalReleaseInfo`, honoring an optional
/// case-insensitive substring hint first.
pub fn pick_preferred_windows_asset<'a>(
    info: &'a ExternalReleaseInfo,
    preferred_substr: Option<&str>,
) -> Option<&'a ExternalReleaseAsset> {
    if info.download_mode == ExternalDownloadMode::BrowserOnly || info.assets.is_empty() {
        return None;
    }
    let needle = preferred_substr
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    if let Some(ref pat) = needle
        && let Some(matched) = info
            .assets
            .iter()
            .find(|a| a.is_windows && a.name.to_ascii_lowercase().contains(pat))
    {
        return Some(matched);
    }
    info.assets
        .iter()
        .find(|a| a.is_windows && a.name.to_ascii_lowercase().ends_with(".msi"))
        .or_else(|| {
            info.assets
                .iter()
                .find(|a| a.is_windows && a.name.to_ascii_lowercase().ends_with(".exe"))
        })
        .or_else(|| {
            info.assets
                .iter()
                .find(|a| a.is_windows && a.name.to_ascii_lowercase().ends_with(".zip"))
        })
        .or_else(|| info.assets.iter().find(|a| a.is_windows))
}

/// Sanitizes an untrusted release asset filename into a safe single path component.
pub fn sanitize_download_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    let mut cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+' | '(' | ')' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    cleaned = cleaned.trim_matches(['.', ' ']).to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "altair-external-download.bin".to_string()
    } else {
        cleaned.chars().take(128).collect()
    }
}

/// Downloads an external release asset over validated public HTTPS into `dest_dir`,
/// enforcing redirect checks, a 250 MiB cap, and atomic `.part` file replacement.
pub async fn download_external_release_asset(
    client: &reqwest::Client,
    asset_url: &str,
    dest_dir: &std::path::Path,
    raw_name: &str,
) -> Result<std::path::PathBuf> {
    validate_external_https_url(asset_url)?;
    std::fs::create_dir_all(dest_dir)
        .with_context(|| format!("Failed to create download dir {}", dest_dir.display()))?;
    let safe_name = sanitize_download_filename(raw_name);
    let final_path = dest_dir.join(&safe_name);
    let part_path = dest_dir.join(format!("{safe_name}.part"));

    let mut resp = client
        .get(asset_url)
        .timeout(EXTERNAL_DOWNLOAD_TIMEOUT)
        .send()
        .await
        .with_context(|| format!("Failed to start download from {asset_url}"))?;
    validate_external_https_url(resp.url().as_str())
        .context("Download redirected to disallowed external URL")?;
    if !resp.status().is_success() {
        return Err(anyhow!(
            "Download server returned HTTP {} for '{}'",
            resp.status(),
            safe_name
        ));
    }
    if let Some(len) = resp.content_length()
        && len > MAX_EXTERNAL_ASSET_BYTES
    {
        return Err(anyhow!(
            "Asset '{safe_name}' exceeds maximum allowed size ({MAX_EXTERNAL_ASSET_BYTES} bytes)"
        ));
    }

    let mut file = std::fs::File::create(&part_path)
        .with_context(|| format!("Failed to create temp file {}", part_path.display()))?;
    let mut total: u64 = 0;
    let write_res: Result<()> = async {
        use std::io::Write as _;
        while let Some(chunk) = resp.chunk().await? {
            total = total.saturating_add(chunk.len() as u64);
            if total > MAX_EXTERNAL_ASSET_BYTES {
                return Err(anyhow!(
                    "Asset '{safe_name}' exceeded maximum allowed size ({MAX_EXTERNAL_ASSET_BYTES} bytes)"
                ));
            }
            file.write_all(&chunk)?;
        }
        file.sync_all()?;
        Ok(())
    }
    .await;
    drop(file);
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&part_path);
        return Err(err);
    }
    if let Err(err) = altair_core::atomic_replace_file(&part_path, &final_path) {
        let _ = std::fs::remove_file(&part_path);
        return Err(err).with_context(|| format!("Failed to finalize {}", final_path.display()));
    }
    Ok(final_path)
}

async fn read_bounded_utf8(mut resp: reqwest::Response, max_bytes: usize) -> Result<String> {
    if let Some(len) = resp.content_length()
        && len as usize > max_bytes
    {
        return Err(anyhow!(
            "External response exceeded maximum allowed size ({max_bytes} bytes)"
        ));
    }
    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(anyhow!(
                "External response exceeded maximum allowed size ({max_bytes} bytes)"
            ));
        }
        buf.extend_from_slice(&chunk);
    }
    String::from_utf8(buf).context("External response was not valid UTF-8")
}

fn extract_between<'a>(haystack: &'a str, start_pat: &str, end_pat: &str) -> Option<&'a str> {
    let start = haystack.find(start_pat)? + start_pat.len();
    let end = haystack[start..].find(end_pat)?;
    Some(&haystack[start..start + end])
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';')
            && semi <= 12
        {
            let entity = &after[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some(' '),
                s if s.starts_with("#x") || s.starts_with("#X") => u32::from_str_radix(&s[2..], 16)
                    .ok()
                    .and_then(char::from_u32),
                s if s.starts_with('#') => s[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_https_urls_and_blocks_ssrf_targets() {
        assert!(validate_external_https_url("https://gitlab.com/org/app").is_ok());
        assert!(validate_external_https_url("http://gitlab.com/org/app").is_err());
        assert!(validate_external_https_url("https://user:pass@gitlab.com/org/app").is_err());
        assert!(validate_external_https_url("https://localhost/api").is_err());
        assert!(validate_external_https_url("https://127.0.0.1/api").is_err());
        assert!(validate_external_https_url("https://169.254.169.254/latest").is_err());
        assert!(validate_external_https_url("https://10.0.0.1/api").is_err());
        assert!(validate_external_https_url("https://100.64.0.1/api").is_err());
        assert!(validate_external_https_url("https://[::ffff:127.0.0.1]/api").is_err());
    }

    #[test]
    fn resolves_gitlab_gitea_itch_and_dolphin_targets() {
        let (gl_t, gl_u) = resolve_gitlab_api_url("group/sub/tool").unwrap();
        assert_eq!(gl_t, "gitlab.com/group/sub/tool");
        assert_eq!(
            gl_u,
            "https://gitlab.com/api/v4/projects/group%2Fsub%2Ftool/releases/permalink/latest"
        );
        assert!(resolve_gitlab_api_url("gitlab.com/../secret").is_err());

        let (gt_t, gt_u) = resolve_gitea_api_url("owner/repo").unwrap();
        assert_eq!(gt_t, "codeberg.org/owner/repo");
        assert_eq!(
            gt_u,
            "https://codeberg.org/api/v1/repos/owner/repo/releases/latest"
        );
        let (gt2_t, gt2_u) = resolve_gitea_api_url("git.example.org/org/app").unwrap();
        assert_eq!(gt2_t, "git.example.org/org/app");
        assert_eq!(
            gt2_u,
            "https://git.example.org/api/v1/repos/org/app/releases/latest"
        );

        let (it_t, it_u) = resolve_itchio_page_url("maker.itch.io/cool-tool").unwrap();
        assert_eq!(it_t, "maker.itch.io/cool-tool");
        assert_eq!(it_u, "https://maker.itch.io/cool-tool");
        assert!(resolve_itchio_page_url("evil.example.com/cool-tool").is_err());

        let (do_t, do_u) = resolve_dolphin_feed_url("beta").unwrap();
        assert_eq!(do_t, "dolphin:beta");
        assert_eq!(do_u, DOLPHIN_BETA_FEED_URL);
        assert!(resolve_dolphin_feed_url("nightly").is_err());
    }

    #[test]
    fn parses_gitlab_gitea_dolphin_and_itch_responses() {
        let gl_json = r#"{
            "tag_name": "v2.4.0",
            "released_at": "2026-12-01T10:00:00Z",
            "_links": { "self": "https://gitlab.com/org/app/-/releases/v2.4.0" },
            "description": "Bug fixes",
            "assets": { "links": [
                { "name": "app-win-x64.zip", "direct_asset_url": "https://gitlab.com/org/app/uploads/app-win-x64.zip" },
                { "name": "app-linux.AppImage", "url": "https://gitlab.com/org/app/uploads/app-linux.AppImage" }
            ]}
        }"#;
        let gl = parse_gitlab_release_json("gitlab.com/org/app", gl_json).unwrap();
        assert_eq!(gl.version, "v2.4.0");
        assert_eq!(gl.download_mode, ExternalDownloadMode::DirectAsset);
        assert_eq!(gl.assets.len(), 2);
        assert!(gl.assets[0].is_windows);
        assert!(!gl.assets[1].is_windows);

        let gt_json = r#"{
            "tag_name": "1.9.1",
            "published_at": "2026-12-02T12:00:00Z",
            "html_url": "https://codeberg.org/org/app/releases/tag/1.9.1",
            "body": "Release notes",
            "assets": [
                { "name": "app-setup.exe", "size": 4200, "browser_download_url": "https://codeberg.org/org/app/releases/download/1.9.1/app-setup.exe" }
            ]
        }"#;
        let gt = parse_gitea_release_json("codeberg.org/org/app", gt_json).unwrap();
        assert_eq!(gt.version, "1.9.1");
        assert_eq!(gt.assets[0].size_bytes, Some(4200));
        assert!(gt.assets[0].is_windows);

        let dolphin_json = r#"[{
            "shortrev": "2512",
            "date": "2026-12-10T08:00:00Z",
            "changelog_html": "<p>Fix audio &amp; &quot;stutter&quot;.</p>",
            "artifacts": [
                { "system": "Windows x64", "url": "https://dl.dolphin-emu.org/builds/dolphin-2512-x64.7z" },
                { "system": "macOS (ARM/Intel Universal)", "url": "https://dl.dolphin-emu.org/builds/dolphin-2512.dmg" }
            ]
        }]"#;
        let dol = parse_dolphin_feed_json("dolphin:beta", dolphin_json).unwrap();
        assert_eq!(dol.version, "2512");
        assert_eq!(dol.assets.len(), 1);
        assert_eq!(dol.assets[0].name, "dolphin-2512-x64.7z");
        assert_eq!(dol.notes.as_deref(), Some("Fix audio & \"stutter\"."));

        let itch_html = r#"
            <div class="upload">
                <strong class="name">tool-linux.tar.gz</strong>
                <span class="version_name">Version 3.0.1</span>
                <abbr title="10 December 2026 @ 09:00 UTC">10 days ago</abbr>
            </div>
            <div class="upload">
                <strong class="name">tool-win64.zip</strong>
                <span class="version_name">Version 3.1.0</span>
                <abbr title="12 December 2026 @ 14:30 UTC">8 days ago</abbr>
                <span class="icon-windows"></span>
            </div>
        "#;
        let itch = parse_itchio_page_html(
            "maker.itch.io/tool",
            "https://maker.itch.io/tool",
            itch_html,
            None,
        )
        .unwrap();
        assert_eq!(itch.version, "3.1.0");
        assert_eq!(itch.download_mode, ExternalDownloadMode::BrowserOnly);
        assert!(itch.assets.is_empty());
        assert!(itch.notes.unwrap().contains("tool-win64.zip"));
    }

    #[test]
    fn sanitizes_filenames_and_picks_windows_asset() {
        assert_eq!(
            sanitize_download_filename("../../evil/app:setup?.exe"),
            "app_setup_.exe"
        );
        assert_eq!(
            sanitize_download_filename(".."),
            "altair-external-download.bin"
        );
        assert_eq!(
            sanitize_download_filename(""),
            "altair-external-download.bin"
        );

        let info = ExternalReleaseInfo {
            source: ExternalReleaseSource::Gitea,
            target: "codeberg.org/org/app".into(),
            version: "1.0.0".into(),
            published_at: None,
            page_url: None,
            notes: None,
            download_mode: ExternalDownloadMode::DirectAsset,
            assets: vec![
                ExternalReleaseAsset {
                    name: "app-linux.AppImage".into(),
                    url: "https://codeberg.org/org/app/app-linux.AppImage".into(),
                    size_bytes: None,
                    is_windows: false,
                },
                ExternalReleaseAsset {
                    name: "app-portable-x64.zip".into(),
                    url: "https://codeberg.org/org/app/app-portable-x64.zip".into(),
                    size_bytes: None,
                    is_windows: true,
                },
                ExternalReleaseAsset {
                    name: "app-setup-x64.msi".into(),
                    url: "https://codeberg.org/org/app/app-setup-x64.msi".into(),
                    size_bytes: None,
                    is_windows: true,
                },
            ],
        };
        assert_eq!(
            pick_preferred_windows_asset(&info, None).unwrap().name,
            "app-setup-x64.msi"
        );
        assert_eq!(
            pick_preferred_windows_asset(&info, Some("portable"))
                .unwrap()
                .name,
            "app-portable-x64.zip"
        );
    }
}
