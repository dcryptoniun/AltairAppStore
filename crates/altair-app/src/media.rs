use std::path::Path;

/// Recursively computes total bytes used inside `dir`.
pub fn dir_size_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| {
            // On Windows DirEntry already has the metadata from directory enumeration.
            let Ok(meta) = entry.metadata() else {
                return 0;
            };
            if meta.is_file() {
                meta.len()
            } else if meta.is_dir() {
                dir_size_bytes(&entry.path())
            } else {
                0
            }
        })
        .sum()
}

/// Validates a remote image or metadata URL before issuing an HTTP request.
/// Rejects embedded credentials, localhost, `.local`, and private/link-local IP literals.
pub fn validate_remote_fetch_url(raw: &str, allow_http_public: bool) -> Option<String> {
    let url = reqwest::Url::parse(raw.trim()).ok()?;
    let scheme = url.scheme();
    if scheme != "https" && !(allow_http_public && scheme == "http") {
        return None;
    }
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let host = url.host_str()?.trim_matches(['[', ']']);
    if host.is_empty()
        || host.eq_ignore_ascii_case("localhost")
        || host.to_ascii_lowercase().ends_with(".local")
        || host.to_ascii_lowercase().ends_with(".internal")
    {
        return None;
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        let canonical = ip.to_canonical();
        let forbidden = match canonical {
            std::net::IpAddr::V4(v4) => {
                v4.is_private()
                    || v4.is_loopback()
                    || v4.is_link_local()
                    || v4.is_broadcast()
                    || v4.is_unspecified()
            }
            std::net::IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_unique_local()
                    || v6.is_unicast_link_local()
            }
        };
        if forbidden {
            return None;
        }
    }
    Some(url.to_string())
}

/// Validates an external URL before passing it to `cx.open_url` (allows only `https://` and `http://`).
pub fn validate_external_open_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let url = reqwest::Url::parse(trimmed).ok()?;
    if matches!(url.scheme(), "https" | "http") {
        Some(url.to_string())
    } else {
        None
    }
}

/// Maximum accepted image dimension (pixels per axis) for untrusted icon/screenshot caches.
pub const MAX_REMOTE_IMAGE_DIM: u32 = 8192;

/// Parses PNG, JPEG, or WebP pixel dimensions directly from header chunks without decoding pixels.
pub fn image_dimensions_from_bytes(bytes: &[u8]) -> Option<(u32, u32)> {
    // PNG: 8-byte signature + IHDR length(4) + "IHDR"(4) + width(4) + height(4) = 24 bytes min.
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        if bytes.len() < 24 || &bytes[12..16] != b"IHDR" {
            return None;
        }
        let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return Some((w, h));
    }

    // WebP: RIFF....WEBP + VP8 / VP8L / VP8X chunk.
    if bytes.len() >= 30 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        match &bytes[12..16] {
            b"VP8X" => {
                let w = 1 + u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0]);
                let h = 1 + u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0]);
                return Some((w, h));
            }
            b"VP8L" if bytes.len() >= 25 && bytes[20] == 0x2f => {
                let b0 = bytes[21] as u32;
                let b1 = bytes[22] as u32;
                let b2 = bytes[23] as u32;
                let b3 = bytes[24] as u32;
                let w = 1 + (b0 | ((b1 & 0x3f) << 8));
                let h = 1 + (((b1 >> 6) | (b2 << 2) | ((b3 & 0x0f) << 10)) & 0x3fff);
                return Some((w, h));
            }
            b"VP8 " if bytes.len() >= 30 && &bytes[23..26] == b"\x9d\x01\x2a" => {
                let w = (u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3fff) as u32;
                let h = (u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3fff) as u32;
                return Some((w, h));
            }
            _ => return None,
        }
    }

    // JPEG: scan SOF0..SOF3 / SOF5..SOF7 / SOF9..SOF11 / SOF13..SOF15 segments.
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        let mut idx = 2;
        while idx + 4 < bytes.len() {
            if bytes[idx] != 0xFF {
                idx += 1;
                continue;
            }
            while idx < bytes.len() && bytes[idx] == 0xFF {
                idx += 1;
            }
            if idx >= bytes.len() {
                break;
            }
            let marker = bytes[idx];
            idx += 1;
            if matches!(marker, 0xD8 | 0xD9 | 0x00 | 0x01 | 0xD0..=0xD7) {
                continue;
            }
            if idx + 2 > bytes.len() {
                break;
            }
            let seg_len = u16::from_be_bytes([bytes[idx], bytes[idx + 1]]) as usize;
            if seg_len < 2 || idx + seg_len > bytes.len() {
                break;
            }
            let is_sof = matches!(
                marker,
                0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
            );
            if is_sof && seg_len >= 7 {
                let h = u16::from_be_bytes([bytes[idx + 3], bytes[idx + 4]]) as u32;
                let w = u16::from_be_bytes([bytes[idx + 5], bytes[idx + 6]]) as u32;
                return Some((w, h));
            }
            idx += seg_len;
        }
    }
    None
}

/// Validates PNG / JPEG / WebP headers, pixel dimensions (`<= 8192x8192`), and skips tiny `< 4 KB` badge/spacer images.
pub fn validate_image_bytes(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 4096 || bytes.len() > 8 * 1024 * 1024 {
        return None;
    }
    let ext = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        return None;
    };
    let (w, h) = image_dimensions_from_bytes(bytes)?;
    if w == 0 || h == 0 || w > MAX_REMOTE_IMAGE_DIM || h > MAX_REMOTE_IMAGE_DIM {
        return None;
    }
    Some(ext)
}

/// Returns `true` when cached screenshot files are missing, undersized, or older than `max_age_secs`.
pub fn cache_files_need_refresh(paths: &[std::path::PathBuf], max_age_secs: u64) -> bool {
    if paths.is_empty() {
        return true;
    }
    let now = std::time::SystemTime::now();
    paths.iter().any(|p| {
        let Ok(meta) = std::fs::metadata(p) else {
            return true;
        };
        if meta.len() < 4096 {
            return true;
        }
        meta.modified()
            .ok()
            .and_then(|m| now.duration_since(m).ok())
            .is_some_and(|age| age.as_secs() >= max_age_secs)
    })
}

/// Extracts likely screenshot or OpenGraph image URLs from README Markdown or HTML meta tags.
pub fn extract_screenshot_urls(base_url: Option<&str>, text: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let resolve = |raw: &str| -> Option<String> {
        let trimmed = raw
            .trim()
            .trim_matches(|c| c == '"' || c == '\'' || c == '<' || c == '>');
        if trimmed.is_empty() || trimmed.starts_with("data:") {
            return None;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("shields.io")
            || lower.contains("badgen.net")
            || lower.contains("/badge")
            || lower.contains("sponsor")
            || lower.contains("buymeacoffee")
            || lower.ends_with(".svg")
        {
            return None;
        }
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            return Some(trimmed.to_string());
        }
        base_url
            .and_then(|b| reqwest::Url::parse(b).ok())
            .and_then(|b| b.join(trimmed).ok())
            .filter(|u| matches!(u.scheme(), "http" | "https"))
            .map(|u| u.to_string())
    };

    // Check OpenGraph / Twitter meta images in HTML pages
    for marker in ["og:image", "twitter:image"] {
        if let Some(pos) = text.find(marker) {
            let mut end = text.len().min(pos + 320);
            while end < text.len() && !text.is_char_boundary(end) {
                end += 1;
            }
            let slice = &text[pos..end];
            if let Some(c_pos) = slice.find("content=") {
                let after = &slice[c_pos + 8..];
                let quote = after.chars().next().unwrap_or('"');
                let rest = if quote == '"' || quote == '\'' {
                    after[1..].split(quote).next().unwrap_or("")
                } else {
                    after.split_whitespace().next().unwrap_or("")
                };
                if let Some(resolved) = resolve(rest)
                    && !urls.contains(&resolved)
                {
                    urls.push(resolved);
                }
            }
        }
    }

    // Check Markdown image syntax `![alt](url)`
    let mut rest = text;
    while let Some(idx) = rest.find("![") {
        rest = &rest[idx + 2..];
        if let Some(mid) = rest.find("](") {
            let after = &rest[mid + 2..];
            if let Some(end) = after.find(')') {
                let raw_target = after[..end].split_whitespace().next().unwrap_or("");
                if let Some(resolved) = resolve(raw_target)
                    && (resolved.contains(".png")
                        || resolved.contains(".jpg")
                        || resolved.contains(".jpeg")
                        || resolved.contains(".webp")
                        || resolved.contains("user-images")
                        || resolved.contains("github.com/user-attachments"))
                    && !urls.contains(&resolved)
                {
                    urls.push(resolved);
                }
                rest = &after[end + 1..];
                continue;
            }
        }
        break;
    }

    // Check HTML `<img ... src="...">` tags often used in GitHub READMEs
    let lower_text = text.to_ascii_lowercase();
    let mut search_from = 0usize;
    while let Some(rel_idx) = lower_text[search_from..].find("<img") {
        let tag_start = search_from + rel_idx;
        let Some(rel_end) = text[tag_start..].find('>') else {
            break;
        };
        let tag = &text[tag_start..tag_start + rel_end];
        let tag_lower = &lower_text[tag_start..tag_start + rel_end];
        if let Some(src_pos) = tag_lower.find("src=") {
            let after = tag[src_pos + 4..].trim_start();
            let raw_src = extract_attr_value(after, true);
            if let Some(resolved) = resolve(raw_src)
                && !resolved.contains("avatars.githubusercontent.com")
                && !urls.contains(&resolved)
            {
                urls.push(resolved);
            }
        }
        search_from = tag_start + rel_end + 1;
    }

    urls.truncate(6);
    urls
}

fn strip_markdown_links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open_b) = rest.find('[') {
        out.push_str(&rest[..open_b]);
        let after_b = &rest[open_b + 1..];
        if let Some(close_b) = after_b.find("](") {
            let label = &after_b[..close_b];
            let after_paren = &after_b[close_b + 2..];
            if let Some(close_p) = after_paren.find(')') {
                out.push_str(label);
                rest = &after_paren[close_p + 1..];
                continue;
            }
        }
        out.push('[');
        rest = after_b;
    }
    out.push_str(rest);
    out
}

fn strip_html_tags(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_tag = false;
    for ch in line.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Extracts readable overview paragraphs from a project `README.md` (stripping badges, HTML wrappers, and code blocks).
pub fn extract_readme_summary(md: &str) -> Option<String> {
    let mut blocks: Vec<String> = Vec::new();
    let mut cur_para: Vec<String> = Vec::new();
    let mut in_code_fence = false;

    let flush_para = |cur: &mut Vec<String>, out: &mut Vec<String>| {
        if !cur.is_empty() {
            let joined = cur.join(" ");
            let normalized = joined.split_whitespace().collect::<Vec<_>>().join(" ");
            if !normalized.is_empty() {
                out.push(normalized);
            }
            cur.clear();
        }
    };

    for raw_line in md.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            flush_para(&mut cur_para, &mut blocks);
            in_code_fence = !in_code_fence;
            continue;
        }
        if in_code_fence {
            continue;
        }
        if trimmed.is_empty() {
            flush_para(&mut cur_para, &mut blocks);
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("shields.io")
            || lower.contains("badgen.net")
            || trimmed.starts_with("[![")
            || trimmed.starts_with("![")
            || trimmed.starts_with("---")
            || trimmed.starts_with("===")
            || trimmed.starts_with('|')
        {
            continue;
        }

        let no_html = strip_html_tags(trimmed);
        let no_links = strip_markdown_links(&no_html);
        let base_trim = no_links.trim();
        let is_bullet = base_trim.starts_with("- ") || base_trim.starts_with("* ");
        let body = if is_bullet {
            base_trim[2..].trim()
        } else {
            base_trim.trim_start_matches(['#', '>']).trim()
        };
        let cleaned = body.replace("**", "").replace("__", "").replace('`', "");
        let cleaned = cleaned.trim();
        if cleaned.is_empty() || cleaned.len() < 3 {
            continue;
        }

        // Start a fresh block for markdown headings or bullet items so formatting stays crisp.
        if trimmed.starts_with('#') || is_bullet {
            flush_para(&mut cur_para, &mut blocks);
            let formatted = if is_bullet {
                format!("• {cleaned}")
            } else {
                cleaned.to_string()
            };
            blocks.push(formatted);
        } else {
            cur_para.push(cleaned.to_string());
        }

        if blocks.len() >= 14 {
            break;
        }
    }
    flush_para(&mut cur_para, &mut blocks);

    if blocks.is_empty() {
        return None;
    }
    let mut joined = blocks.join("\n\n");
    if joined.len() > 1400 {
        let mut end = 1400;
        while !joined.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        joined.truncate(end);
        joined = format!("{}…", joined.trim_end());
    }
    Some(joined)
}

fn extract_attr_value(after_eq: &str, allow_unquoted: bool) -> &str {
    if let Some(rest) = after_eq.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else if let Some(rest) = after_eq.strip_prefix('\'') {
        rest.split('\'').next().unwrap_or("")
    } else if allow_unquoted {
        after_eq.split_whitespace().next().unwrap_or("")
    } else {
        ""
    }
}

/// Extracts `<meta name="description">` or `og:description` from a homepage HTML document.
pub fn extract_html_description(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    for marker in [
        "name=\"description\"",
        "name='description'",
        "property=\"og:description\"",
        "property='og:description'",
    ] {
        if let Some(pos) = lower.find(marker) {
            let mut start = pos.saturating_sub(120);
            while start > 0 && (!html.is_char_boundary(start) || !lower.is_char_boundary(start)) {
                start -= 1;
            }
            let mut end = html.len().min(lower.len()).min(pos + 400);
            while end < html.len()
                && end < lower.len()
                && (!html.is_char_boundary(end) || !lower.is_char_boundary(end))
            {
                end += 1;
            }
            let slice = &html[start..end];
            let slice_lower = &lower[start..end];
            if let Some(c_pos) = slice_lower.find("content=") {
                let after = slice[c_pos + 8..].trim_start();
                let val = extract_attr_value(after, false);
                let clean = val.trim();
                if clean.len() >= 20 {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenshot_extractor_skips_badges_and_resolves_relative_paths() {
        let md = r#"
![build](https://img.shields.io/badge/build-passing-green)
![hero](docs/screenshot.png)
![shot2](https://example.org/preview.webp)
"#;
        let found =
            extract_screenshot_urls(Some("https://raw.githubusercontent.com/org/repo/HEAD/"), md);
        assert_eq!(
            found,
            vec![
                "https://raw.githubusercontent.com/org/repo/HEAD/docs/screenshot.png",
                "https://example.org/preview.webp"
            ]
        );
        let mut valid_png =
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x10\x00\x00\x00\x10\x08\x06\x00\x00\x00"
                .to_vec();
        valid_png.resize(5000, 0x42);
        assert_eq!(validate_image_bytes(&valid_png), Some("png"));
        // Oversized dimensions (e.g., 16384x16384) must be rejected cleanly before full decode.
        let mut huge_png =
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x40\x00\x00\x00\x40\x00\x08\x06\x00\x00\x00"
                .to_vec();
        huge_png.resize(5000, 0x42);
        assert_eq!(validate_image_bytes(&huge_png), None);
        assert!(validate_remote_fetch_url("https://example.org/img.png", false).is_some());
        assert!(validate_remote_fetch_url("http://127.0.0.1/img.png", true).is_none());
        assert!(validate_remote_fetch_url("https://169.254.169.254/latest", false).is_none());
        assert!(validate_remote_fetch_url("https://user:pass@example.org/x", false).is_none());
        assert_eq!(validate_image_bytes(b"\x89PNG\r\n\x1a\ntiny"), None);
        assert_eq!(validate_image_bytes(b"<html>not an image</html>"), None);
        assert!(cache_files_need_refresh(&[], 3600));
    }

    #[test]
    fn readme_extractor_handles_html_imgs_and_clean_summary() {
        let md = r#"
# MyTool
<p align="center"><img src="assets/banner.png" width="600"/></p>
[![Build](https://img.shields.io/badge/build-ok-green)]

A fast [Windows utility](https://example.org) built with **Rust** for developers.

```bash
cargo install mytool
```

- Zero telemetry
- Native UI
"#;
        let shots = extract_screenshot_urls(
            Some("https://raw.githubusercontent.com/org/mytool/HEAD/"),
            md,
        );
        assert_eq!(
            shots,
            vec!["https://raw.githubusercontent.com/org/mytool/HEAD/assets/banner.png"]
        );
        let summary = extract_readme_summary(md).expect("summary");
        assert!(summary.contains("A fast Windows utility built with Rust for developers."));
        assert!(summary.contains("• Zero telemetry"));
        assert!(!summary.contains("cargo install"));
        assert!(!summary.contains("shields.io"));
    }
}
