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

    urls.truncate(6);
    urls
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
}
