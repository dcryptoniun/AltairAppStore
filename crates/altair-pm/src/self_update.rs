use crate::github::{GitHubReleaseAsset, GitHubReleaseInfo, fetch_latest_release};
use anyhow::{Context, Result, anyhow};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

pub const ALTAIR_GITHUB_REPO: &str = "dcryptoniun/AltairAppStore";

/// Metadata for an available newer release of Altair App Store itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfUpdateRelease {
    pub version: String,
    pub tag_name: String,
    pub notes: String,
    pub html_url: String,
    pub asset_name: String,
    pub download_url: String,
    pub asset_size: u64,
    pub expected_sha256: Option<String>,
}

/// Parses a tag/version like `"v0.3.1"` or `"0.3.1-beta.1"` into `(major, minor, patch)`.
pub fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` if `candidate` represents a strictly higher SemVer release than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Extracts the lowercase SHA-256 hex digest for `asset_name` from `SHA256SUMS.txt`.
pub fn parse_sha256sums_for(raw: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for line in raw.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file) = parts.next() else {
            continue;
        };
        let clean_file = file.trim_start_matches('*').to_ascii_lowercase();
        if hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) && clean_file == target {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Picks the best release asset matching Altair's current install mode (Inno Setup vs Portable ZIP).
pub fn pick_self_update_asset(
    release: &GitHubReleaseInfo,
    is_portable: bool,
) -> Option<&GitHubReleaseAsset> {
    if is_portable {
        release
            .assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("-portable.zip"))
            .or_else(|| {
                release.assets.iter().find(|a| {
                    let lower = a.name.to_ascii_lowercase();
                    lower.ends_with("-windows-x64.exe") && !lower.ends_with("-setup.exe")
                })
            })
    } else {
        release
            .assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
            .or_else(|| {
                release
                    .assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
            })
    }
}

/// Checks GitHub Releases for a newer Altair App Store version and fetches its expected SHA-256 sum.
pub async fn check_for_altair_update(
    client: &reqwest::Client,
    current_version: &str,
    is_portable: bool,
) -> Result<Option<SelfUpdateRelease>> {
    let release = fetch_latest_release(client, ALTAIR_GITHUB_REPO).await?;
    if !is_newer_version(current_version, &release.tag_name) {
        return Ok(None);
    }

    let Some(asset) = pick_self_update_asset(&release, is_portable).cloned() else {
        return Ok(None);
    };

    let mut expected_sha256 = None;
    if let Some(sums_asset) = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        && let Ok(resp) = client.get(&sums_asset.browser_download_url).send().await
        && resp.status().is_success()
        && let Ok(sums_text) = resp.text().await
    {
        expected_sha256 = parse_sha256sums_for(&sums_text, &asset.name);
    }

    let clean_ver = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    Ok(Some(SelfUpdateRelease {
        version: clean_ver,
        tag_name: release.tag_name,
        notes: release.body.unwrap_or_default(),
        html_url: release.html_url,
        asset_name: asset.name,
        download_url: asset.browser_download_url,
        asset_size: asset.size,
        expected_sha256,
    }))
}

/// Computes SHA-256 digest of raw bytes and verifies against an expected hex hash.
pub fn verify_sha256_bytes(bytes: &[u8], expected_hex: &str) -> Result<String> {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected_hex.trim()) {
        return Err(anyhow!(
            "SHA-256 verification failed: expected {}, got {actual}",
            expected_hex.trim()
        ));
    }
    Ok(actual)
}

/// Streams a release asset into `dest_dir`, verifies SHA-256 if available, and emits percent `0.0..=100.0`.
pub async fn download_and_verify_self_update(
    client: &reqwest::Client,
    release: &SelfUpdateRelease,
    dest_dir: &Path,
    progress_tx: mpsc::UnboundedSender<f32>,
) -> Result<PathBuf> {
    fs::create_dir_all(dest_dir)?;
    let final_path = dest_dir.join(&release.asset_name);
    let part_path = dest_dir.join(format!("{}.part", release.asset_name));

    let mut resp = client
        .get(&release.download_url)
        .send()
        .await
        .context("Failed to connect to GitHub release asset URL")?
        .error_for_status()
        .context("GitHub release asset returned error status")?;

    let total = resp.content_length().unwrap_or(release.asset_size);
    let mut hasher = Sha256::new();
    let mut file = fs::File::create(&part_path)?;
    let mut downloaded = 0u64;

    while let Some(chunk) = resp.chunk().await? {
        use std::io::Write;
        file.write_all(&chunk)?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        if total > 0 {
            let pct = ((downloaded as f32 / total as f32) * 100.0).clamp(1.0, 99.0);
            let _ = progress_tx.send(pct);
        }
    }
    drop(file);

    let actual_hex = hex::encode(hasher.finalize());
    if let Some(expected) = &release.expected_sha256
        && !actual_hex.eq_ignore_ascii_case(expected.trim())
    {
        let _ = fs::remove_file(&part_path);
        return Err(anyhow!(
            "Downloaded {} failed SHA-256 check (expected {expected}, got {actual_hex})",
            release.asset_name
        ));
    }

    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    fs::rename(&part_path, &final_path)?;
    let _ = progress_tx.send(100.0);
    Ok(final_path)
}

/// Applies a verified self-update download (`-setup.exe` or `-portable.zip`) and schedules relaunch.
/// Caller should immediately exit (`quit_app`) right after this returns `Ok(())`.
#[cfg(windows)]
pub fn install_downloaded_update_and_relaunch(
    downloaded_path: &Path,
    is_portable: bool,
) -> Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let current_exe = std::env::current_exe().context("Could not resolve current altair.exe")?;
    let exe_dir = current_exe
        .parent()
        .context("Current executable has no parent directory")?;

    let name_lower = downloaded_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if is_portable && name_lower.ends_with(".zip") {
        let zip_file = fs::File::open(downloaded_path)?;
        let mut archive = zip::ZipArchive::new(zip_file)?;
        let staged_new = exe_dir.join("altair.new.exe");
        let staged_old = exe_dir.join("altair.old.exe");
        let mut found_exe = false;

        for idx in 0..archive.len() {
            let mut entry = archive.by_index(idx)?;
            if entry.is_dir() {
                continue;
            }
            let Ok(raw_name) = entry.name() else {
                continue;
            };
            let entry_name = Path::new(raw_name.as_ref())
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if entry_name == "altair.exe" {
                let mut out = fs::File::create(&staged_new)?;
                std::io::copy(&mut entry, &mut out)?;
                found_exe = true;
                break;
            }
        }
        if !found_exe {
            return Err(anyhow!(
                "Portable update archive did not contain altair.exe"
            ));
        }

        if staged_old.exists() {
            let _ = fs::remove_file(&staged_old);
        }
        fs::rename(&current_exe, &staged_old)
            .context("Could not rename running altair.exe for portable self-update")?;
        if let Err(err) = fs::rename(&staged_new, &current_exe) {
            let _ = fs::rename(&staged_old, &current_exe);
            return Err(err).context("Could not swap new portable altair.exe into place");
        }
        Command::new(&current_exe)
            .args(["--open-window", "--relaunch"])
            .spawn()?;
        return Ok(());
    }

    if !name_lower.ends_with("-setup.exe") && is_portable {
        // Standalone non-ZIP portable EXE replacement
        let staged_old = exe_dir.join("altair.old.exe");
        if staged_old.exists() {
            let _ = fs::remove_file(&staged_old);
        }
        fs::rename(&current_exe, &staged_old)?;
        if let Err(err) = fs::copy(downloaded_path, &current_exe) {
            let _ = fs::rename(&staged_old, &current_exe);
            return Err(err.into());
        }
        Command::new(&current_exe)
            .args(["--open-window", "--relaunch"])
            .spawn()?;
        return Ok(());
    }

    // Inno Setup installer: wait for current PID exit, run installer silently (elevate only when needed), then reopen Altair.
    let pid = std::process::id();
    let setup_escaped = downloaded_path.to_string_lossy().replace('\'', "''");
    let exe_escaped = current_exe.to_string_lossy().replace('\'', "''");
    let needs_elevation = dir_requires_elevation(exe_dir);
    let verb_clause = if needs_elevation { " -Verb RunAs" } else { "" };
    let script = format!(
        "Wait-Process -Id {pid} -Timeout 20 -ErrorAction SilentlyContinue; \
         $p = Start-Process -FilePath '{setup_escaped}' -ArgumentList '/SP-','/SILENT','/CLOSEAPPLICATIONS'{verb_clause} -PassThru; \
         if ($p) {{ $p.WaitForExit() }}; \
         if (Test-Path '{exe_escaped}') {{ Start-Process -FilePath '{exe_escaped}' -ArgumentList '--open-window' }}"
    );

    let ps_exe = crate::powershell::resolve_powershell_exe(true);
    Command::new(ps_exe)
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .context("Failed to launch Inno Setup self-updater helper")?;
    Ok(())
}

#[cfg(windows)]
fn dir_requires_elevation(dir: &Path) -> bool {
    let probe = dir.join(".altair_write_probe");
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            false
        }
        Err(_) => true,
    }
}

#[cfg(not(windows))]
pub fn install_downloaded_update_and_relaunch(
    _downloaded_path: &Path,
    _is_portable: bool,
) -> Result<()> {
    anyhow::bail!("Self-update installation is only supported on Windows")
}

/// Removes leftover `altair.old.exe` files from previous portable self-updates cleanly.
pub fn cleanup_self_update_leftovers(self_update_dir: &Path) {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for leftover in ["altair.old.exe", "altair.new.exe"] {
            let candidate = dir.join(leftover);
            if candidate.exists() {
                let _ = fs::remove_file(candidate);
            }
        }
    }
    if let Ok(entries) = fs::read_dir(self_update_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("part") {
                let _ = fs::remove_file(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert_eq!(parse_semver_tuple("v0.3.0"), Some((0, 3, 0)));
        assert_eq!(parse_semver_tuple("0.3.1-rc.1"), Some((0, 3, 1)));
        assert!(is_newer_version("0.3.0", "v0.3.1"));
        assert!(is_newer_version("0.3.0", "v1.0.0"));
        assert!(!is_newer_version("0.3.0", "v0.3.0"));
        assert!(!is_newer_version("0.3.1", "v0.3.0"));
    }

    #[test]
    fn sha256sums_parser_and_verification() {
        let payload = b"altair release test payload";
        let mut h = Sha256::new();
        h.update(payload);
        let digest = hex::encode(h.finalize());

        let sums = format!(
            "{digest}  altair-v0.3.1-windows-x64-setup.exe\n\
             aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa *altair-v0.3.1-windows-x64-portable.zip\n"
        );
        assert_eq!(
            parse_sha256sums_for(&sums, "altair-v0.3.1-windows-x64-setup.exe").as_deref(),
            Some(digest.as_str())
        );
        assert!(verify_sha256_bytes(payload, &digest).is_ok());
        assert!(
            verify_sha256_bytes(
                payload,
                "0000000000000000000000000000000000000000000000000000000000000000"
            )
            .is_err()
        );
    }

    #[test]
    fn asset_picker_prefers_setup_or_portable() {
        let rel = GitHubReleaseInfo {
            tag_name: "v0.3.1".into(),
            name: None,
            body: None,
            html_url: String::new(),
            published_at: None,
            assets: vec![
                GitHubReleaseAsset {
                    name: "altair-v0.3.1-windows-x64.exe".into(),
                    size: 100,
                    browser_download_url: "https://example.com/raw.exe".into(),
                },
                GitHubReleaseAsset {
                    name: "altair-v0.3.1-windows-x64-portable.zip".into(),
                    size: 100,
                    browser_download_url: "https://example.com/portable.zip".into(),
                },
                GitHubReleaseAsset {
                    name: "altair-v0.3.1-windows-x64-setup.exe".into(),
                    size: 100,
                    browser_download_url: "https://example.com/setup.exe".into(),
                },
            ],
        };
        assert_eq!(
            pick_self_update_asset(&rel, false).map(|a| a.name.as_str()),
            Some("altair-v0.3.1-windows-x64-setup.exe")
        );
        assert_eq!(
            pick_self_update_asset(&rel, true).map(|a| a.name.as_str()),
            Some("altair-v0.3.1-windows-x64-portable.zip")
        );
    }
}
