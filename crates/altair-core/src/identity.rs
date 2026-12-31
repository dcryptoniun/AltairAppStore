use crate::models::{InstalledApp, PackageSourceKind};
use std::cmp::Ordering;

/// Result of comparing two version strings with SemVer and numeric tuple normalization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionComparison {
    Older,
    Equal,
    Newer,
    Incomparable,
}

/// Returns a namespaced identity key (`npm:@scope/pkg`, `pipx:ruff`, etc.) for ecosystems
/// whose package names could otherwise collide with Windows desktop apps or Registry ARP entries.
pub fn namespaced_package_id(source: PackageSourceKind, raw_id: &str) -> String {
    let trimmed = raw_id.trim();
    match source {
        PackageSourceKind::Npm => format!("npm:{}", trimmed.to_ascii_lowercase()),
        PackageSourceKind::Pipx => format!("pipx:{}", trimmed.to_ascii_lowercase()),
        PackageSourceKind::UvTool => format!("uv:{}", trimmed.to_ascii_lowercase()),
        PackageSourceKind::DotNet => format!("dotnet:{}", trimmed.to_ascii_lowercase()),
        PackageSourceKind::Cargo => format!("cargo:{}", trimmed.to_ascii_lowercase()),
        PackageSourceKind::PowerShellGallery => {
            format!("psgallery:{}", trimmed.to_ascii_lowercase())
        }
        PackageSourceKind::Bun => format!("bun:{}", trimmed.to_ascii_lowercase()),
        PackageSourceKind::Pip => format!("pip:{}", trimmed.to_ascii_lowercase()),
        PackageSourceKind::Vcpkg => format!("vcpkg:{}", trimmed.to_ascii_lowercase()),
        _ => trimmed.to_string(),
    }
}

/// Strips a recognized ecosystem prefix (`npm:`, `pipx:`, `uv:`, `dotnet:`, `cargo:`, etc.) if present.
pub fn split_namespaced_id(raw: &str) -> (Option<PackageSourceKind>, &str) {
    let trimmed = raw.trim();
    for (prefix, kind) in [
        ("npm:", PackageSourceKind::Npm),
        ("pipx:", PackageSourceKind::Pipx),
        ("uv:", PackageSourceKind::UvTool),
        ("dotnet:", PackageSourceKind::DotNet),
        ("cargo:", PackageSourceKind::Cargo),
        ("psgallery:", PackageSourceKind::PowerShellGallery),
        ("bun:", PackageSourceKind::Bun),
        ("pip:", PackageSourceKind::Pip),
        ("vcpkg:", PackageSourceKind::Vcpkg),
        ("msstore:", PackageSourceKind::MsStore),
    ] {
        if let Some(rest) = trimmed
            .get(..prefix.len())
            .filter(|p| p.eq_ignore_ascii_case(prefix))
            .map(|_| &trimmed[prefix.len()..])
        {
            return (Some(kind), rest);
        }
    }
    (None, trimmed)
}

/// Collects all unique lowercase alias keys that can reference an [`InstalledApp`]
/// in settings maps such as `custom_github_repos`, `pinned_packages`, or `ignored_packages`.
pub fn installed_aliases(app: &InstalledApp) -> Vec<String> {
    let mut aliases: Vec<String> = Vec::with_capacity(5);
    let mut push_unique = |cand: &str| {
        let lower = cand.trim().to_ascii_lowercase();
        if !lower.is_empty() && !aliases.iter().any(|existing| existing == &lower) {
            aliases.push(lower);
        }
    };

    if app.source.is_dev_tool() {
        push_unique(&namespaced_package_id(app.source, &app.id));
    }
    push_unique(app.effective_package_id());
    push_unique(&app.id);
    if let Some(wg) = app.winget_id.as_deref() {
        push_unique(wg);
    }
    if let Some(slug) = app.catalog_slug.as_deref() {
        push_unique(slug);
    }
    aliases
}

/// Strips common release tag prefixes (`v1.2.3`, `V1.2`, `app-v1.2.3`, `release_1.2.3`)
/// while preserving prerelease suffixes and returning a clean version string for display/comparison.
pub fn normalize_version_clean(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Direct leading `v`/`V`/`r`/`R` followed by digit (e.g., `v1.2.3`, `v2026.04`)
    let direct = trimmed.trim_start_matches(['v', 'V', 'r', 'R', '-', ' ']);
    if direct.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return direct.to_string();
    }

    // Prefixed tag like `app-v1.2.3`, `cli_v0.9.1`, `release-1.2.3`
    for sep in ["-v", "_v", "-V", "_V", "-", "_"] {
        if let Some(idx) = trimmed.find(sep) {
            let candidate = &trimmed[idx + sep.len()..];
            if candidate.chars().next().is_some_and(|c| c.is_ascii_digit())
                && candidate.contains('.')
            {
                return candidate.to_string();
            }
        }
    }

    direct.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ParsedVersion {
    Semver(semver::Version),
    Tuple4([u64; 4], Option<String>),
}

fn parse_comparable_version(raw: &str) -> Option<ParsedVersion> {
    let norm = normalize_version_clean(raw);
    if norm.is_empty() || norm.eq_ignore_ascii_case("unknown") {
        return None;
    }

    // Drop build metadata (`+...`) per SemVer precedence.
    let without_build = norm.split('+').next().unwrap_or(&norm);
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) => (c.trim(), Some(p.trim().to_string())),
        None => (without_build.trim(), None),
    };

    let parts: Vec<u64> = core
        .split('.')
        .map(|p| p.parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;

    if parts.is_empty() {
        return None;
    }

    if parts.len() <= 3 {
        let major = parts[0];
        let minor = parts.get(1).copied().unwrap_or(0);
        let patch = parts.get(2).copied().unwrap_or(0);
        let sv_str = match pre {
            Some(ref p) if !p.is_empty() => format!("{major}.{minor}.{patch}-{p}"),
            _ => format!("{major}.{minor}.{patch}"),
        };
        if let Ok(sv) = semver::Version::parse(&sv_str) {
            return Some(ParsedVersion::Semver(sv));
        }
        if pre.is_some_and(|p| !p.is_empty()) {
            return None;
        }
        return Some(ParsedVersion::Semver(semver::Version::new(
            major, minor, patch,
        )));
    }

    if parts.len() == 4 {
        return Some(ParsedVersion::Tuple4(
            [parts[0], parts[1], parts[2], parts[3]],
            pre.filter(|p| !p.is_empty()),
        ));
    }

    None
}

fn compare_prerelease(candidate: &str, installed: &str) -> Ordering {
    if let (Ok(c_pre), Ok(i_pre)) = (
        semver::Prerelease::new(candidate),
        semver::Prerelease::new(installed),
    ) {
        return c_pre.cmp(&i_pre);
    }
    let mut c_parts = candidate.split('.');
    let mut i_parts = installed.split('.');
    loop {
        match (c_parts.next(), i_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(i)) => {
                let ord = match (c.parse::<u64>(), i.parse::<u64>()) {
                    (Ok(cn), Ok(in_)) => cn.cmp(&in_),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => c.cmp(i),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

/// Compares `candidate` against `installed` cleanly without treating incomparable non-SemVer
/// strings as newer updates.
pub fn compare_versions_clean(installed: &str, candidate: &str) -> VersionComparison {
    let Some(inst_p) = parse_comparable_version(installed) else {
        return VersionComparison::Incomparable;
    };
    let Some(cand_p) = parse_comparable_version(candidate) else {
        return VersionComparison::Incomparable;
    };

    let ord = match (inst_p, cand_p) {
        (ParsedVersion::Semver(i), ParsedVersion::Semver(c)) => c.cmp(&i),
        (ParsedVersion::Tuple4(i, ip), ParsedVersion::Tuple4(c, cp)) => match c.cmp(&i) {
            Ordering::Equal => match (ip, cp) {
                (None, None) => Ordering::Equal,
                (Some(_), None) => Ordering::Greater,
                (None, Some(_)) => Ordering::Less,
                (Some(a), Some(b)) => compare_prerelease(&b, &a),
            },
            other => other,
        },
        (ParsedVersion::Semver(i), ParsedVersion::Tuple4(c, cp)) => {
            match c.cmp(&[i.major, i.minor, i.patch, 0]) {
                Ordering::Equal => match (!i.pre.is_empty(), cp) {
                    (false, None) => Ordering::Equal,
                    (true, None) => Ordering::Greater,
                    (false, Some(_)) => Ordering::Less,
                    (true, Some(b)) => compare_prerelease(&b, i.pre.as_str()),
                },
                other => other,
            }
        }
        (ParsedVersion::Tuple4(i, ip), ParsedVersion::Semver(c)) => {
            match [c.major, c.minor, c.patch, 0].cmp(&i) {
                Ordering::Equal => match (ip, !c.pre.is_empty()) {
                    (None, false) => Ordering::Equal,
                    (Some(_), false) => Ordering::Greater,
                    (None, true) => Ordering::Less,
                    (Some(a), true) => compare_prerelease(c.pre.as_str(), &a),
                },
                other => other,
            }
        }
    };

    match ord {
        Ordering::Greater => VersionComparison::Newer,
        Ordering::Equal => VersionComparison::Equal,
        Ordering::Less => VersionComparison::Older,
    }
}

/// Returns `true` when a version string is empty or a placeholder such as `"Unknown"` or `"N/A"`.
pub fn is_placeholder_version(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.is_empty()
        || matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "unknown" | "n/a" | "na" | "none" | "null" | "-" | "--"
        )
}

/// Normalizes a version string for consistent badge/row display (`"v0.9.0"` / `"0.9.0"` -> `"0.9.0"`),
/// returning an empty string for empty or placeholder values (`"Unknown"`, `"N/A"`).
pub fn normalize_display_version(raw: &str) -> String {
    if is_placeholder_version(raw) {
        return String::new();
    }
    let cleaned = normalize_version_clean(raw);
    if cleaned.is_empty() || is_placeholder_version(&cleaned) {
        String::new()
    } else {
        cleaned
    }
}

/// Picks the higher non-placeholder version between `a` and `b` using [`compare_versions_clean`].
pub fn prefer_higher_version<'a>(a: &'a str, b: &'a str) -> &'a str {
    match (is_placeholder_version(a), is_placeholder_version(b)) {
        (true, true) => "",
        (true, false) => b.trim(),
        (false, true) => a.trim(),
        (false, false) => match compare_versions_clean(a, b) {
            VersionComparison::Newer => b.trim(),
            VersionComparison::Older
            | VersionComparison::Equal
            | VersionComparison::Incomparable => a.trim(),
        },
    }
}

/// Returns `true` when `a` and `b` represent the same version (either exact trimmed string match
/// or equal normalized SemVer / numeric tuple such as `"1.2"` vs `"v1.2.0"`).
pub fn versions_match_clean(a: &str, b: &str) -> bool {
    let at = a.trim();
    let bt = b.trim();
    if at.eq_ignore_ascii_case(bt) {
        return true;
    }
    compare_versions_clean(at, bt) == VersionComparison::Equal
}

/// Public base URL of the Altair App Store web portal.
pub const ALTAIR_WEB_BASE_URL: &str = "https://altair.gerstudio.com";

/// Percent-encodes a UTF-8 string for safe inclusion as a URL query parameter value (RFC 3986).
pub fn url_encode_query(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(hex_upper(byte >> 4));
            out.push(hex_upper(byte & 0x0F));
        }
    }
    out
}

const fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'A' + (nibble - 10)) as char,
    }
}

fn is_safe_share_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 128
        && !slug.starts_with('-')
        && !slug.starts_with('.')
        && !slug.ends_with('.')
        && !slug.contains("..")
        && !slug.eq_ignore_ascii_case("open")
        && slug
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn primary_share_source_and_id(app: &crate::models::CatalogApp) -> Option<(&'static str, &str)> {
    if let Some(wg) = app
        .sources
        .winget
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(("winget", wg));
    }
    if let Some(sc) = app
        .sources
        .scoop
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(("scoop", sc));
    }
    if let Some(ch) = app
        .sources
        .choco
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(("choco", ch));
    }
    if let Some(gh) = app
        .sources
        .github_repo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(("github", gh));
    }
    let (prefix_src, bare_id) = split_namespaced_id(&app.slug);
    let src_tag = match prefix_src? {
        PackageSourceKind::Npm => "npm",
        PackageSourceKind::Pipx => "pipx",
        PackageSourceKind::UvTool => "uv",
        PackageSourceKind::DotNet => "dotnet",
        PackageSourceKind::Cargo => "cargo",
        PackageSourceKind::PowerShellGallery => "psgallery",
        PackageSourceKind::Bun => "bun",
        PackageSourceKind::Pip => "pip",
        PackageSourceKind::Vcpkg => "vcpkg",
        PackageSourceKind::MsStore => "msstore",
        _ => return None,
    };
    let clean_id = bare_id.trim();
    (!clean_id.is_empty()).then_some((src_tag, clean_id))
}

/// Builds a smart HTTPS share link that automatically tries opening **Altair App Store** if
/// installed, and otherwise stays seamlessly on the Altair website:
/// - **Curated catalog apps:** `https://altair.gerstudio.com/apps/<slug>?launch=1`
/// - **Live/non-curated apps:** `https://altair.gerstudio.com/apps/open?launch=1&id=<id>&source=<src>&name=<name>`
///
/// Returns `None` if a curated app lacks a safe slug, or a non-curated app lacks a valid package source ID.
pub fn build_smart_share_url(app: &crate::models::CatalogApp) -> Option<String> {
    if app.is_curated && is_safe_share_slug(&app.slug) {
        return Some(format!("{ALTAIR_WEB_BASE_URL}/apps/{}?launch=1", app.slug));
    }
    if let Some((src, id)) = primary_share_source_and_id(app) {
        let mut url = format!(
            "{ALTAIR_WEB_BASE_URL}/apps/open?launch=1&id={}&source={}",
            url_encode_query(id),
            url_encode_query(src)
        );
        let name: String = app.name.trim().chars().take(100).collect();
        if !name.is_empty() {
            url.push_str("&name=");
            url.push_str(&url_encode_query(&name));
        }
        return Some(url);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_handles_prefixes_two_part_and_prereleases() {
        assert_eq!(
            compare_versions_clean("1.2", "v1.2.0"),
            VersionComparison::Equal
        );
        assert!(versions_match_clean("1.2", "v1.2.0"));
        assert_eq!(
            compare_versions_clean("1.2.3", "app-v1.2.4"),
            VersionComparison::Newer
        );
        assert_eq!(
            compare_versions_clean("1.2.3-rc.1", "v1.2.3"),
            VersionComparison::Newer
        );
        assert_eq!(
            compare_versions_clean("1.2.3", "v1.2.3-rc.1"),
            VersionComparison::Older
        );
        assert_eq!(
            compare_versions_clean("10.0.1.0", "10.0.1.2"),
            VersionComparison::Newer
        );
        assert_eq!(
            compare_versions_clean("1.2.3", "nightly"),
            VersionComparison::Incomparable
        );
        assert_eq!(
            compare_versions_clean("", "v1.2.3"),
            VersionComparison::Incomparable
        );
    }

    #[test]
    fn namespaced_dev_tool_ids_avoid_collisions() {
        assert_eq!(
            namespaced_package_id(PackageSourceKind::Npm, "@Scope/Pkg"),
            "npm:@scope/pkg"
        );
        assert_eq!(
            split_namespaced_id("pipx:ruff"),
            (Some(PackageSourceKind::Pipx), "ruff")
        );
        assert_eq!(split_namespaced_id("Git.Git"), (None, "Git.Git"));
    }

    #[test]
    fn display_version_and_preference_filter_placeholders() {
        assert!(is_placeholder_version(""));
        assert!(is_placeholder_version(" Unknown "));
        assert!(is_placeholder_version("N/A"));
        assert!(!is_placeholder_version("0.9.0"));

        assert_eq!(normalize_display_version("v0.9.0"), "0.9.0");
        assert_eq!(normalize_display_version("0.9.0"), "0.9.0");
        assert_eq!(normalize_display_version("app-v1.4.2"), "1.4.2");
        assert_eq!(normalize_display_version("Unknown"), "");

        assert_eq!(prefer_higher_version("Unknown", "v0.9.0"), "v0.9.0");
        assert_eq!(prefer_higher_version("0.8.2", "v0.9.0"), "v0.9.0");
        assert_eq!(prefer_higher_version("1.2.0", "1.1.9"), "1.2.0");
    }

    #[test]
    fn smart_share_url_handles_curated_and_live_apps() {
        let mut curated = crate::models::CatalogApp {
            slug: "vlc".into(),
            name: "VLC media player".into(),
            publisher: "VideoLAN".into(),
            summary: String::new(),
            description: String::new(),
            categories: vec![],
            tags: vec![],
            badges: vec![],
            license: String::new(),
            homepage: String::new(),
            repository: None,
            version: String::new(),
            size_mb: None,
            installer_type: String::new(),
            self_updating: false,
            no_admin_required: false,
            sources: crate::models::PackageSources {
                winget: Some("VideoLAN.VLC".into()),
                ..Default::default()
            },
            media: Default::default(),
            is_curated: true,
            popularity_score: 0,
            updated_at: None,
        };
        assert_eq!(
            build_smart_share_url(&curated).as_deref(),
            Some("https://altair.gerstudio.com/apps/vlc?launch=1")
        );

        curated.is_curated = false;
        curated.slug = "winget:VideoLAN.VLC".into();
        assert_eq!(
            build_smart_share_url(&curated).as_deref(),
            Some(
                "https://altair.gerstudio.com/apps/open?launch=1&id=VideoLAN.VLC&source=winget&name=VLC%20media%20player"
            )
        );

        curated.sources.winget = None;
        curated.sources.scoop = Some("extras/vlc".into());
        assert_eq!(
            build_smart_share_url(&curated).as_deref(),
            Some(
                "https://altair.gerstudio.com/apps/open?launch=1&id=extras%2Fvlc&source=scoop&name=VLC%20media%20player"
            )
        );

        curated.sources.scoop = None;
        curated.slug = "npm:@scope/pkg".into();
        curated.name = "@scope/pkg".into();
        assert_eq!(
            build_smart_share_url(&curated).as_deref(),
            Some(
                "https://altair.gerstudio.com/apps/open?launch=1&id=%40scope%2Fpkg&source=npm&name=%40scope%2Fpkg"
            )
        );

        curated.slug = "invalid/slug".into();
        assert_eq!(build_smart_share_url(&curated), None);

        curated.is_curated = false;
        curated.slug = "orphan-noncurated".into();
        assert_eq!(build_smart_share_url(&curated), None);

        curated.is_curated = true;
        curated.slug = ".hidden".into();
        assert_eq!(build_smart_share_url(&curated), None);
        curated.slug = "trailing.".into();
        assert_eq!(build_smart_share_url(&curated), None);

        assert_eq!(
            compare_versions_clean("1.2.3-rc.1", "1.2.3.0"),
            VersionComparison::Newer
        );
        assert_eq!(
            compare_versions_clean("1.2.3.0", "1.2.3-rc.1"),
            VersionComparison::Older
        );
        assert_eq!(
            compare_versions_clean("1.2.3.0-alpha", "1.2.3-beta"),
            VersionComparison::Newer
        );
        assert_eq!(
            compare_versions_clean("1.2.3-rc.2", "1.2.3.0-rc.10"),
            VersionComparison::Newer
        );
        assert_eq!(
            compare_versions_clean("1.2.3.0-rc.2", "1.2.3.0-rc.10"),
            VersionComparison::Newer
        );
        assert_eq!(
            compare_versions_clean("1.2.3.0-rc.10", "1.2.3-rc.2"),
            VersionComparison::Older
        );
    }

    #[test]
    fn installed_aliases_preserve_slug_and_do_not_expose_display_name() {
        let mk =
            |id: &str, name: &str, source: crate::models::PackageSourceKind, slug: Option<&str>| {
                crate::models::InstalledApp {
                    id: id.into(),
                    name: name.into(),
                    publisher: "Org".into(),
                    installed_version: "1.0.0".into(),
                    available_version: None,
                    source,
                    update_source: None,
                    winget_id: (source == crate::models::PackageSourceKind::Winget)
                        .then(|| id.into()),
                    catalog_slug: slug.map(str::to_string),
                    install_location: None,
                    uninstall_command: None,
                    quiet_uninstall_command: None,
                    registry_key_path: None,
                    bundle_provider_key: None,
                    windows_installer: false,
                    no_remove: false,
                    is_update: false,
                    is_64bit: None,
                    install_scope: None,
                    is_pinned: false,
                    is_ignored: false,
                    is_self_updating: false,
                    estimated_size_kb: None,
                    install_date: None,
                }
            };
        let winget = mk(
            "Org.App",
            "Common App Name",
            crate::models::PackageSourceKind::Winget,
            Some("org-app"),
        );
        let scoop = mk(
            "extras/org-app",
            "Common App Name",
            crate::models::PackageSourceKind::Scoop,
            Some("org-app"),
        );
        let w_aliases = installed_aliases(&winget);
        let s_aliases = installed_aliases(&scoop);
        assert!(w_aliases.iter().any(|a| a.eq_ignore_ascii_case("Org.App")));
        assert!(w_aliases.iter().any(|a| a.eq_ignore_ascii_case("org-app")));
        assert!(
            s_aliases
                .iter()
                .any(|a| a.eq_ignore_ascii_case("extras/org-app"))
        );
        assert!(
            !w_aliases
                .iter()
                .any(|a| a.eq_ignore_ascii_case("Common App Name"))
        );
        assert!(
            !s_aliases
                .iter()
                .any(|a| a.eq_ignore_ascii_case("Common App Name"))
        );
        assert_ne!(winget.source, scoop.source);
    }
}
