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
                (Some(a), Some(b)) => b.cmp(&a),
            },
            other => other,
        },
        (ParsedVersion::Semver(i), ParsedVersion::Tuple4(c, _)) => {
            c.cmp(&[i.major, i.minor, i.patch, 0])
        }
        (ParsedVersion::Tuple4(i, _), ParsedVersion::Semver(c)) => {
            [c.major, c.minor, c.patch, 0].cmp(&i)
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
}
