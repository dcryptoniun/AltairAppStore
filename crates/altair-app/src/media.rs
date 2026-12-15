use std::path::Path;

/// Recursively computes total bytes used inside `dir`.
pub fn dir_size_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| {
            let p = e.path();
            if p.is_dir() {
                dir_size_bytes(&p)
            } else {
                e.metadata().map(|m| m.len()).unwrap_or(0)
            }
        })
        .sum()
}

/// Validates PNG / JPEG / WebP headers and skips tiny `< 4 KB` badge/spacer images.
pub fn validate_image_bytes(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 4096 || bytes.len() > 4 * 1024 * 1024 {
        return None;
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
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
            .map(|u| u.to_string())
    };

    // Check OpenGraph / Twitter meta images in HTML pages
    for marker in ["og:image", "twitter:image"] {
        if let Some(pos) = text.find(marker) {
            let slice = &text[pos..text.len().min(pos + 320)];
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
            let start = pos.saturating_sub(120);
            let end = html.len().min(pos + 400);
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
        let mut valid_png = b"\x89PNG\r\n\x1a\n".to_vec();
        valid_png.resize(5000, 0x42);
        assert_eq!(validate_image_bytes(&valid_png), Some("png"));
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
