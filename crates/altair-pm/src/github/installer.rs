use super::{
    ExeInstallerFlavor, GitHubAssetKind, GitHubReleaseAsset, GitHubReleaseInfo, MAX_CHECKSUM_BYTES,
    fetch_trusted_release_bytes,
};
use altair_core::{InstallScope, TargetArch};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Classifies a GitHub release asset filename into its package format.
pub fn classify_github_asset(name: &str) -> GitHubAssetKind {
    let lower = name.trim().to_ascii_lowercase();
    if lower.ends_with(".msi") {
        GitHubAssetKind::Msi
    } else if lower.ends_with(".msix") || lower.ends_with(".msixbundle") {
        GitHubAssetKind::Msix
    } else if lower.ends_with(".zip") {
        GitHubAssetKind::PortableZip
    } else if lower.contains("setup")
        || lower.contains("install")
        || lower.contains("bootstrap")
        || lower.contains("update")
    {
        GitHubAssetKind::InstallerExe
    } else {
        GitHubAssetKind::PortableExe
    }
}

fn effective_target_arch(arch: TargetArch) -> TargetArch {
    match arch {
        TargetArch::Auto => {
            if cfg!(target_arch = "aarch64") {
                TargetArch::Arm64
            } else {
                TargetArch::X64
            }
        }
        other => other,
    }
}

fn is_excluded_non_windows_asset_for_arch(name_lower: &str, arch: TargetArch) -> bool {
    const EXCLUDE_EXTS: &[&str] = &[
        ".sig",
        ".asc",
        ".minisig",
        ".sha256",
        ".sha256sum",
        ".sha512",
        ".pdb",
        ".blockmap",
        ".nupkg",
        ".appimage",
        ".deb",
        ".rpm",
        ".dmg",
        ".pkg",
        ".ipa",
        ".apk",
        ".tar.gz",
        ".tar.xz",
        ".tar.zst",
        ".txt",
        ".json",
    ];
    if EXCLUDE_EXTS.iter().any(|ext| name_lower.ends_with(ext)) {
        return true;
    }
    let supported_ext = name_lower.ends_with(".msi")
        || name_lower.ends_with(".msix")
        || name_lower.ends_with(".msixbundle")
        || name_lower.ends_with(".exe")
        || name_lower.ends_with(".zip");
    if !supported_ext {
        return true;
    }
    let has_non_win_marker = [
        "linux",
        "macos",
        "darwin",
        "osx",
        "freebsd",
        "android",
        "symbols",
        "-src.",
        "_src.",
        "-source.",
        "_source.",
        "source-code",
        "source.zip",
        "chrome-web-store",
        "extension-",
        "firefox",
        "chromium",
        "functions-windows",
    ]
    .iter()
    .any(|bad| name_lower.contains(bad));
    if has_non_win_marker {
        return true;
    }

    let is_arm64 = name_lower.contains("arm64") || name_lower.contains("aarch64");
    let is_x64 = name_lower.contains("x86_64")
        || name_lower.contains("amd64")
        || name_lower.contains("win64")
        || name_lower.contains("x64");
    let is_x86 = name_lower.contains("win32")
        || name_lower.contains("x86.")
        || name_lower.contains("-x86-")
        || name_lower.contains("_x86_")
        || name_lower.contains("-x86.")
        || name_lower.contains("ia32")
        || name_lower.contains("386");

    match effective_target_arch(arch) {
        TargetArch::Arm64 => is_x64 || is_x86,
        TargetArch::X86 => is_arm64 || is_x64,
        TargetArch::X64 | TargetArch::Auto => is_arm64,
    }
}

fn asset_preference_score(name_lower: &str, arch: TargetArch, prefer_portable: bool) -> i32 {
    let kind = classify_github_asset(name_lower);
    let mut score = if prefer_portable {
        match kind {
            GitHubAssetKind::PortableZip => 120,
            GitHubAssetKind::PortableExe => 105,
            GitHubAssetKind::InstallerExe => 60,
            GitHubAssetKind::Msi => 50,
            GitHubAssetKind::Msix => 45,
        }
    } else {
        match kind {
            GitHubAssetKind::Msi => 110,
            GitHubAssetKind::InstallerExe => 100,
            GitHubAssetKind::Msix => 90,
            GitHubAssetKind::PortableExe => 65,
            GitHubAssetKind::PortableZip => 40,
        }
    };

    if name_lower.contains("portable") {
        score += if prefer_portable { 30 } else { -5 };
    }
    if name_lower.contains("setup") || name_lower.contains("installer") {
        score += if prefer_portable { -15 } else { 18 };
    }
    if name_lower.contains("windows")
        || name_lower.contains("-win-")
        || name_lower.contains("win64")
    {
        score += 12;
    }

    match effective_target_arch(arch) {
        TargetArch::Arm64 => {
            if name_lower.contains("arm64") || name_lower.contains("aarch64") {
                score += 25;
            }
        }
        TargetArch::X86 => {
            if name_lower.contains("x86") || name_lower.contains("win32") {
                score += 25;
            }
        }
        TargetArch::X64 | TargetArch::Auto => {
            if name_lower.contains("windows-x64")
                || name_lower.contains("win64")
                || name_lower.contains("x86_64")
                || name_lower.contains("amd64")
                || name_lower.contains("x64")
            {
                score += 20;
            }
            if name_lower.contains("win7") {
                score -= 12;
            }
            if name_lower.contains("win32")
                || name_lower.contains("x86.")
                || name_lower.contains("-x86-")
                || name_lower.contains("-x86.")
            {
                score -= 15;
            }
        }
    }
    score
}

/// Wildcard `*` and `{version}`/`{tag}` case-insensitive matcher for GitHub asset patterns.
pub fn github_asset_pattern_matches(asset_name: &str, pattern: &str, tag_name: &str) -> bool {
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        return false;
    }
    let clean_ver = tag_name
        .trim()
        .strip_prefix(['v', 'V'])
        .unwrap_or(tag_name.trim());
    let expanded = trimmed
        .replace("{version}", clean_ver)
        .replace("{tag}", tag_name.trim());
    wildcard_match_icase(
        &expanded.to_ascii_lowercase(),
        &asset_name.to_ascii_lowercase(),
    )
}

fn wildcard_match_icase(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Returns all compatible Windows release assets ordered best-first, prioritizing any
/// catalog-specified setup/portable/ARM64 exact filenames or glob patterns first.
pub fn list_compatible_windows_assets_with_hints<'a>(
    release: &'a GitHubReleaseInfo,
    arch: TargetArch,
    prefer_portable: bool,
    hints: Option<&altair_core::GitHubAssetHints>,
) -> Vec<&'a GitHubReleaseAsset> {
    let eff_arch = effective_target_arch(arch);
    let active_pattern = hints.and_then(|h| {
        if eff_arch == TargetArch::Arm64 {
            h.arm64_asset.as_deref()
        } else if prefer_portable {
            h.portable_asset.as_deref()
        } else {
            h.setup_asset.as_deref()
        }
    });

    let mut items: Vec<&GitHubReleaseAsset> = release
        .assets
        .iter()
        .filter(|a| !is_excluded_non_windows_asset_for_arch(&a.name.to_ascii_lowercase(), arch))
        .collect();
    items.sort_by(|a, b| {
        let hint_boost = |name: &str| -> i32 {
            match active_pattern {
                Some(pat) if github_asset_pattern_matches(name, pat, &release.tag_name) => {
                    if pat.contains('*') { 100_000 } else { 200_000 }
                }
                _ => 0,
            }
        };
        let sb = hint_boost(&b.name)
            + asset_preference_score(&b.name.to_ascii_lowercase(), arch, prefer_portable);
        let sa = hint_boost(&a.name)
            + asset_preference_score(&a.name.to_ascii_lowercase(), arch, prefer_portable);
        sb.cmp(&sa).then_with(|| a.name.cmp(&b.name))
    });
    items
}

/// Returns all compatible Windows release assets ordered best-first for `(arch, prefer_portable)`.
pub fn list_compatible_windows_assets(
    release: &GitHubReleaseInfo,
    arch: TargetArch,
    prefer_portable: bool,
) -> Vec<&GitHubReleaseAsset> {
    list_compatible_windows_assets_with_hints(release, arch, prefer_portable, None)
}

/// Picks the best Windows asset from `release` honoring `arch`, `prefer_portable`, and optional catalog filename hints.
pub fn pick_windows_asset_with_hints<'a>(
    release: &'a GitHubReleaseInfo,
    arch: TargetArch,
    prefer_portable: bool,
    hints: Option<&altair_core::GitHubAssetHints>,
) -> Option<&'a GitHubReleaseAsset> {
    list_compatible_windows_assets_with_hints(release, arch, prefer_portable, hints)
        .into_iter()
        .next()
}

/// Picks the best Windows asset from `release` honoring `arch` and `prefer_portable`.
pub fn pick_windows_asset_with_options(
    release: &GitHubReleaseInfo,
    arch: TargetArch,
    prefer_portable: bool,
) -> Option<&GitHubReleaseAsset> {
    pick_windows_asset_with_hints(release, arch, prefer_portable, None)
}

/// Picks the best Windows x64 installer or portable asset from a release, rejecting non-Windows,
/// ARM64, debug/signature, and source archives.
pub fn pick_windows_asset(release: &GitHubReleaseInfo) -> Option<&GitHubReleaseAsset> {
    pick_windows_asset_with_options(release, TargetArch::Auto, false)
}

fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

/// Inspects a downloaded `.exe` (bounded header/tail read + filename heuristics) to classify
/// its installer framework (`InnoSetup`, `Nsis`, `SquirrelOrVelopack`, `WixBurn`, `InstallShield`,
/// `PortableStandalone`, or `Unknown`).
pub fn detect_exe_installer_flavor(path: &Path) -> ExeInstallerFlavor {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let mut sample = Vec::new();
    if let Ok(mut file) = fs::File::open(path) {
        const CHUNK: usize = 512 * 1024;
        let len = file.metadata().map(|m| m.len()).unwrap_or(0) as usize;
        let mut head = vec![0u8; len.min(CHUNK)];
        if file.read_exact(&mut head).is_ok() {
            sample.extend_from_slice(&head);
        }
        if len > CHUNK {
            let tail_start = len.saturating_sub(CHUNK);
            if file.seek(SeekFrom::Start(tail_start as u64)).is_ok() {
                let mut tail = Vec::new();
                if file.take(CHUNK as u64).read_to_end(&mut tail).is_ok() {
                    sample.extend_from_slice(&tail);
                }
            }
        }
    }

    if contains_ascii_ci(&sample, b"Inno Setup") || contains_ascii_ci(&sample, b"InnoSetupVersion")
    {
        return ExeInstallerFlavor::InnoSetup;
    }
    if contains_ascii_ci(&sample, b"Nullsoft") || contains_ascii_ci(&sample, b"NSIS Error") {
        return ExeInstallerFlavor::Nsis;
    }
    if contains_ascii_ci(&sample, b"Velopack") || contains_ascii_ci(&sample, b"Squirrel") {
        return ExeInstallerFlavor::SquirrelOrVelopack;
    }
    if contains_ascii_ci(&sample, b"WixBundle") || contains_ascii_ci(&sample, b".wixburn") {
        return ExeInstallerFlavor::WixBurn;
    }
    if contains_ascii_ci(&sample, b"InstallShield") {
        return ExeInstallerFlavor::InstallShield;
    }

    let looks_like_installer_name = fname.contains("setup")
        || fname.contains("install")
        || fname.contains("installer")
        || fname.contains("bootstrap")
        || fname.contains("update");
    if !looks_like_installer_name {
        ExeInstallerFlavor::PortableStandalone
    } else {
        ExeInstallerFlavor::Unknown
    }
}

/// Builds ordered silent/unattended argument candidates for an `.exe` installer of `flavor`.
pub fn build_exe_installer_arg_candidates(
    flavor: ExeInstallerFlavor,
    interactive: bool,
    scope: InstallScope,
    custom_location: Option<&str>,
    custom_args: Option<&str>,
) -> Vec<Vec<String>> {
    let extra = custom_args
        .map(crate::registry::split_cli_args_safe)
        .unwrap_or_default();
    if interactive {
        return vec![extra];
    }

    let clean_loc = custom_location.map(str::trim).filter(|s| !s.is_empty());
    let mut candidates: Vec<Vec<String>> = Vec::new();

    match flavor {
        ExeInstallerFlavor::InnoSetup => {
            let mut args = vec![
                "/VERYSILENT".to_string(),
                "/SUPPRESSMSGBOXES".to_string(),
                "/NORESTART".to_string(),
                "/SP-".to_string(),
                match scope {
                    InstallScope::Machine => "/ALLUSERS".to_string(),
                    InstallScope::User => "/CURRENTUSER".to_string(),
                },
            ];
            if let Some(loc) = clean_loc {
                args.push(format!("/DIR={loc}"));
            }
            args.extend(extra);
            candidates.push(args);
        }
        ExeInstallerFlavor::Nsis => {
            let mut args = vec!["/S".to_string()];
            args.extend(extra);
            if let Some(loc) = clean_loc {
                // NSIS requires `/D=<path>` as the final parameter.
                args.push(format!("/D={loc}"));
            }
            candidates.push(args);
        }
        ExeInstallerFlavor::SquirrelOrVelopack => {
            let mut args = vec!["--silent".to_string()];
            args.extend(extra.clone());
            candidates.push(args);
            let mut fallback = vec!["-s".to_string()];
            fallback.extend(extra);
            candidates.push(fallback);
        }
        ExeInstallerFlavor::WixBurn => {
            let mut args = vec![
                "/install".to_string(),
                "/quiet".to_string(),
                "/norestart".to_string(),
            ];
            args.extend(extra);
            candidates.push(args);
        }
        ExeInstallerFlavor::InstallShield => {
            let mut args = vec!["/s".to_string()];
            args.extend(extra);
            candidates.push(args);
        }
        ExeInstallerFlavor::PortableStandalone => {
            candidates.push(extra);
        }
        ExeInstallerFlavor::Unknown => {
            if !extra.is_empty() {
                candidates.push(extra.clone());
            }
            for base in [
                vec!["/S".to_string()],
                vec![
                    "/VERYSILENT".to_string(),
                    "/SUPPRESSMSGBOXES".to_string(),
                    "/NORESTART".to_string(),
                ],
                vec!["--silent".to_string()],
            ] {
                let mut row = base;
                row.extend(extra.clone());
                candidates.push(row);
            }
        }
    }

    candidates
}

/// Finds a companion checksum asset (`SHA256SUMS.txt`, `<asset>.sha256`, `checksums.txt`) in a release.
pub fn find_checksum_asset<'a>(
    release: &'a GitHubReleaseInfo,
    target_asset_name: &str,
) -> Option<&'a GitHubReleaseAsset> {
    let target_lower = target_asset_name.to_ascii_lowercase();
    let per_file = format!("{target_lower}.sha256");
    let per_file_sum = format!("{target_lower}.sha256sum");

    release
        .assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            n == per_file || n == per_file_sum
        })
        .or_else(|| {
            release.assets.iter().find(|a| {
                let n = a.name.to_ascii_lowercase();
                matches!(
                    n.as_str(),
                    "sha256sums.txt" | "sha256sums" | "checksums.txt" | "sha256.txt"
                ) || (n.contains("sha256") && n.ends_with(".txt"))
            })
        })
}

/// Extracts a 64-character SHA-256 hex digest from GitHub release notes matching `asset_name`.
pub fn extract_sha256_from_release_body(body: &str, asset_name: &str) -> Option<String> {
    if let Some(from_sums) = crate::self_update::parse_sha256sums_for(body, asset_name) {
        return Some(from_sums);
    }
    let asset_lower = asset_name.to_ascii_lowercase();
    for line in body.lines() {
        let lower = line.to_ascii_lowercase();
        if !lower.contains(&asset_lower) {
            continue;
        }
        for tok in line.split(|c: char| !c.is_ascii_hexdigit()) {
            if tok.len() == 64 && tok.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Some(tok.to_ascii_lowercase());
            }
        }
    }
    None
}

/// Resolves an expected SHA-256 hex digest for a GitHub release installer asset, returning
/// `(sha256_hex, source_description)` when published in checksum assets or release notes.
pub async fn resolve_release_asset_sha256(
    client: &reqwest::Client,
    release: &GitHubReleaseInfo,
    asset: &GitHubReleaseAsset,
) -> Option<(String, String)> {
    if let Some(sum_asset) = find_checksum_asset(release, &asset.name)
        && let Ok(bytes) =
            fetch_trusted_release_bytes(client, &sum_asset.browser_download_url, MAX_CHECKSUM_BYTES)
                .await
    {
        let text = String::from_utf8_lossy(&bytes);
        if let Some(digest) = crate::self_update::parse_sha256sums_for(&text, &asset.name) {
            return Some((
                digest,
                format!("GitHub checksum asset ({})", sum_asset.name),
            ));
        }
        // Only accept bare `<64-hex>` fallback for per-file `<asset>.sha256` / `<asset>.sha256sum`
        // assets (or single-token files), never grab an unrelated hash from a multi-file SHA256SUMS.txt.
        let sum_lower = sum_asset.name.to_ascii_lowercase();
        let asset_lower = asset.name.to_ascii_lowercase();
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let is_per_file = sum_lower == format!("{asset_lower}.sha256")
            || sum_lower == format!("{asset_lower}.sha256sum");
        if (is_per_file || tokens.len() == 1)
            && let Some(tok) = tokens.first()
            && tok.len() == 64
            && tok.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some((
                tok.to_ascii_lowercase(),
                format!("GitHub checksum asset ({})", sum_asset.name),
            ));
        }
    }
    if let Some(body) = release.body.as_deref()
        && let Some(digest) = extract_sha256_from_release_body(body, &asset.name)
    {
        return Some((digest, "GitHub release notes".to_string()));
    }
    None
}

/// Parses `Installer Sha256:` digest from `winget show --id ...` output when present.
pub fn parse_winget_installer_sha256(show_output: &str) -> Option<String> {
    for line in show_output.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some((_, val)) = trimmed.split_once(':')
            && (lower.starts_with("installer sha256") || lower.starts_with("sha256"))
        {
            let clean = val.trim();
            if clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Some(clean.to_ascii_lowercase());
            }
        }
    }
    None
}
