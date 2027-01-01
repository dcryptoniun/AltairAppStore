use crate::github::{GitHubReleaseAsset, GitHubReleaseInfo, fetch_latest_release};
use anyhow::{Context, Result, anyhow};
use semver::Version;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;
use tokio::sync::mpsc;

pub const ALTAIR_GITHUB_REPO: &str = "dcryptoniun/AltairAppStore";
const MAX_SELF_UPDATE_BYTES: u64 = 250 * 1024 * 1024;
const SELF_UPDATE_TIMEOUT: Duration = Duration::from_secs(120);
const TRUSTED_RELEASE_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

static SELF_UPDATE_LOCK: LazyLock<tokio::sync::Mutex<()>> =
    LazyLock::new(|| tokio::sync::Mutex::new(()));

/// Distribution channel detected for the running Altair App Store executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AltairInstallChannel {
    InnoSetup,
    PortableZip,
    Scoop,
}

impl AltairInstallChannel {
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::InnoSetup => "Setup / WinGet",
            Self::PortableZip => "Portable ZIP",
            Self::Scoop => "Scoop",
        }
    }
}

/// Detects the Scoop manifest name (`"altair-app-store"` or `"altair"`) managing an Altair executable.
///
/// Supports both Scoop Extras (`scoop/apps/altair-app-store/...`), the custom bucket
/// (`scoop/apps/altair/...`), and Scoop shims (`altair.exe` / `altair-gui.exe`).
pub fn detect_scoop_altair_package(exe_path: &Path) -> Option<&'static str> {
    let normalized = exe_path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    if normalized.contains("/scoop/apps/altair-app-store/") {
        return Some("altair-app-store");
    }
    if normalized.contains("/scoop/apps/altair/") {
        return Some("altair");
    }
    if normalized.ends_with("/scoop/shims/altair.exe")
        || normalized.ends_with("/scoop/shims/altair-gui.exe")
    {
        if let Some(scoop_root) = exe_path.parent().and_then(Path::parent)
            && scoop_root
                .join("apps")
                .join("altair-app-store")
                .join("current")
                .join("altair.exe")
                .exists()
        {
            return Some("altair-app-store");
        }
        return Some("altair");
    }
    None
}

/// Returns the Scoop package name managing the currently running executable, defaulting to `"altair"`.
pub fn current_scoop_altair_package() -> &'static str {
    std::env::current_exe()
        .ok()
        .and_then(|p| detect_scoop_altair_package(&p))
        .unwrap_or("altair")
}

/// Detects whether an Altair executable lives inside Scoop, runs in portable mode, or uses Inno Setup.
pub fn detect_altair_install_channel(exe_path: &Path, is_portable: bool) -> AltairInstallChannel {
    if detect_scoop_altair_package(exe_path).is_some() {
        return AltairInstallChannel::Scoop;
    }
    if is_portable {
        AltairInstallChannel::PortableZip
    } else {
        AltairInstallChannel::InnoSetup
    }
}

/// Convenience helper detecting the install channel of the currently running executable.
pub fn current_altair_install_channel(is_portable: bool) -> AltairInstallChannel {
    std::env::current_exe()
        .map(|p| detect_altair_install_channel(&p, is_portable))
        .unwrap_or(if is_portable {
            AltairInstallChannel::PortableZip
        } else {
            AltairInstallChannel::InnoSetup
        })
}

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

fn is_valid_sha256_hex(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit())
}

/// Validates that release/checksum URLs strictly use HTTPS on trusted GitHub release hosts.
pub fn validate_release_asset_url(raw_url: &str) -> Result<reqwest::Url> {
    let parsed = reqwest::Url::parse(raw_url.trim())
        .with_context(|| format!("Invalid self-update URL: {raw_url}"))?;
    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    match parsed.scheme() {
        "https" if TRUSTED_RELEASE_HOSTS.iter().any(|allowed| host == *allowed) => Ok(parsed),
        #[cfg(test)]
        "http" if matches!(host.as_str(), "127.0.0.1" | "localhost") => Ok(parsed),
        "https" => Err(anyhow!(
            "Untrusted self-update host '{host}' (expected GitHub release host)"
        )),
        other => Err(anyhow!(
            "Unsupported self-update URL scheme '{other}' (HTTPS required)"
        )),
    }
}

/// Parses a tag/version like `"v0.5.1"` or `"0.5.1-beta.1"` into a full SemVer `Version`.
pub fn parse_semver(raw: &str) -> Option<Version> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    Version::parse(trimmed).ok()
}

/// Parses a tag/version into `(major, minor, patch)` for callers requiring numeric tuples.
pub fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    parse_semver(raw).map(|v| (v.major, v.minor, v.patch))
}

/// Returns `true` if `candidate` represents a strictly higher SemVer release than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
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
        let clean_file = file
            .trim_start_matches('*')
            .trim_start_matches("./")
            .trim_start_matches(".\\")
            .to_ascii_lowercase();
        let file_base = clean_file.rsplit(['/', '\\']).next().unwrap_or(&clean_file);
        if is_valid_sha256_hex(hash) && (clean_file == target || file_base == target) {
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
    } else {
        release
            .assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
    }
}

/// Checks GitHub Releases for a newer Altair App Store version and fetches its mandatory SHA-256 sum.
/// Fails closed if `SHA256SUMS.txt` is unavailable, untrusted, or lacks a digest for the chosen asset.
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
    validate_release_asset_url(&asset.browser_download_url)?;

    let sums_asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .ok_or_else(|| anyhow!("Release verification unavailable: SHA256SUMS.txt is missing"))?;
    let sums_bytes = crate::github::fetch_trusted_release_bytes(
        client,
        &sums_asset.browser_download_url,
        512 * 1024,
    )
    .await
    .context("Failed to download SHA256SUMS.txt for release verification")?;
    let sums_text = String::from_utf8(sums_bytes).context("Failed to decode SHA256SUMS.txt")?;

    let expected_sha256 = parse_sha256sums_for(&sums_text, &asset.name).ok_or_else(|| {
        anyhow!(
            "Release verification unavailable: SHA256SUMS.txt has no valid digest for {}",
            asset.name
        )
    })?;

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
        expected_sha256: Some(expected_sha256),
    }))
}

/// Computes SHA-256 digest of raw bytes and verifies against a required 64-character hex hash.
pub fn verify_sha256_bytes(bytes: &[u8], expected_hex: &str) -> Result<String> {
    let expected = expected_hex.trim();
    if !is_valid_sha256_hex(expected) {
        return Err(anyhow!("Invalid expected SHA-256 digest format"));
    }
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(anyhow!(
            "SHA-256 verification failed: expected {expected}, got {actual}"
        ));
    }
    Ok(actual)
}

struct PartCleanupGuard(Option<PathBuf>);

impl Drop for PartCleanupGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take()
            && p.exists()
        {
            let _ = fs::remove_file(p);
        }
    }
}

/// Streams a verified release asset into `dest_dir`, requiring a valid SHA-256 checksum,
/// trusted release host, byte-size match, and `.part` cleanup on every failure path.
pub async fn download_and_verify_self_update(
    client: &reqwest::Client,
    release: &SelfUpdateRelease,
    dest_dir: &Path,
    progress_tx: mpsc::UnboundedSender<f32>,
) -> Result<PathBuf> {
    let _flight = SELF_UPDATE_LOCK.lock().await;

    let expected_sha = release
        .expected_sha256
        .as_deref()
        .map(str::trim)
        .filter(|s| is_valid_sha256_hex(s))
        .ok_or_else(|| {
            anyhow!(
                "Cannot apply update for {}: missing valid SHA-256 verification digest",
                release.asset_name
            )
        })?;
    let download_url = validate_release_asset_url(&release.download_url)?;

    fs::create_dir_all(dest_dir)?;
    let safe_asset_name = Path::new(&release.asset_name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| anyhow!("Invalid release asset filename"))?;
    let final_path = dest_dir.join(safe_asset_name);
    let part_path = dest_dir.join(format!("{safe_asset_name}.part"));
    let mut part_guard = PartCleanupGuard(Some(part_path.clone()));

    let mut resp = client
        .get(download_url)
        .timeout(SELF_UPDATE_TIMEOUT)
        .send()
        .await
        .context("Failed to connect to GitHub release asset URL")?
        .error_for_status()
        .context("GitHub release asset returned error status")?;
    validate_release_asset_url(resp.url().as_str())?;

    if let Some(len) = resp.content_length()
        && len > MAX_SELF_UPDATE_BYTES
    {
        return Err(anyhow!(
            "Release asset exceeds size cap ({len} > {MAX_SELF_UPDATE_BYTES} bytes)"
        ));
    }

    let expected_size = resp
        .content_length()
        .or((release.asset_size > 0).then_some(release.asset_size));
    let total = expected_size.unwrap_or(0);
    let mut hasher = Sha256::new();
    let mut file = fs::File::create(&part_path)?;
    let mut downloaded = 0u64;

    while let Some(chunk) = resp.chunk().await? {
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > MAX_SELF_UPDATE_BYTES {
            return Err(anyhow!(
                "Release asset exceeded maximum size ({MAX_SELF_UPDATE_BYTES} bytes)"
            ));
        }
        file.write_all(&chunk)?;
        hasher.update(&chunk);
        if total > 0 {
            let pct = ((downloaded as f32 / total as f32) * 100.0).clamp(1.0, 99.0);
            let _ = progress_tx.send(pct);
        }
    }
    file.sync_all()?;
    drop(file);

    if downloaded == 0 {
        return Err(anyhow!("Downloaded release asset is empty"));
    }
    if let Some(expected_len) = expected_size
        && downloaded != expected_len
    {
        return Err(anyhow!(
            "Downloaded {} size mismatch (expected {expected_len} bytes, received {downloaded})",
            release.asset_name
        ));
    }

    let actual_hex = hex::encode(hasher.finalize());
    if !actual_hex.eq_ignore_ascii_case(expected_sha) {
        return Err(anyhow!(
            "Downloaded {} failed SHA-256 check (expected {expected_sha}, got {actual_hex})",
            release.asset_name
        ));
    }

    let backup_existing = final_path
        .exists()
        .then(|| dest_dir.join(format!("{safe_asset_name}.bak")));
    if let Some(bak) = &backup_existing {
        if bak.exists() {
            let _ = fs::remove_file(bak);
        }
        fs::rename(&final_path, bak)?;
    }

    if let Err(err) = fs::rename(&part_path, &final_path) {
        if let Some(bak) = &backup_existing {
            let _ = fs::rename(bak, &final_path);
        }
        return Err(err.into());
    }
    if let Some(bak) = backup_existing
        && bak.exists()
    {
        let _ = fs::remove_file(bak);
    }
    part_guard.0 = None;

    let _ = progress_tx.send(100.0);
    Ok(final_path)
}

/// Safely extracts `altair.exe` from a ZIP archive guarding against Zip Slip (`enclosed_name`)
/// and uncompressed size bombs (`<= MAX_SELF_UPDATE_BYTES`).
pub fn extract_portable_exe_from_zip(zip_path: &Path, staged_new: &Path) -> Result<()> {
    let zip_file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(zip_file)?;
    let mut tmp_guard = PartCleanupGuard(Some(staged_new.to_path_buf()));

    for idx in 0..archive.len() {
        let entry = archive.by_index(idx)?;
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let is_altair_exe = enclosed
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("altair.exe"));
        if !is_altair_exe {
            continue;
        }
        if entry.size() > MAX_SELF_UPDATE_BYTES {
            return Err(anyhow!(
                "Portable archive executable exceeds size limit ({} bytes)",
                entry.size()
            ));
        }

        let mut out = fs::File::create(staged_new)?;
        let mut bounded = entry.take(MAX_SELF_UPDATE_BYTES + 1);
        let copied = std::io::copy(&mut bounded, &mut out)?;
        if copied > MAX_SELF_UPDATE_BYTES {
            return Err(anyhow!("Extracted portable executable exceeded size cap"));
        }
        out.sync_all()?;
        tmp_guard.0 = None;
        return Ok(());
    }

    Err(anyhow!(
        "Portable update archive did not contain a safe altair.exe entry"
    ))
}

/// Extracts an optional `altair-cli.exe` companion binary from a portable update ZIP safely.
fn extract_named_exe_from_zip(
    zip_path: &Path,
    target_name: &str,
    staged_new: &Path,
) -> Result<bool> {
    let zip_file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(zip_file)?;
    let mut tmp_guard = PartCleanupGuard(Some(staged_new.to_path_buf()));

    for idx in 0..archive.len() {
        let entry = archive.by_index(idx)?;
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let matches = enclosed
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(target_name));
        if !matches {
            continue;
        }
        if entry.size() > MAX_SELF_UPDATE_BYTES {
            return Err(anyhow!(
                "Portable archive executable exceeds size limit ({} bytes)",
                entry.size()
            ));
        }
        let mut out = fs::File::create(staged_new)?;
        let mut bounded = entry.take(MAX_SELF_UPDATE_BYTES + 1);
        let copied = std::io::copy(&mut bounded, &mut out)?;
        if copied > MAX_SELF_UPDATE_BYTES {
            return Err(anyhow!("Extracted portable executable exceeded size cap"));
        }
        out.sync_all()?;
        tmp_guard.0 = None;
        return Ok(true);
    }

    Ok(false)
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
    let channel = detect_altair_install_channel(&current_exe, is_portable);
    if channel == AltairInstallChannel::Scoop {
        anyhow::bail!(
            "This Altair installation is managed by Scoop. Use Scoop update handoff instead of overwriting Scoop's app directory."
        );
    }
    let exe_dir = current_exe
        .parent()
        .context("Current executable has no parent directory")?;

    let name_lower = downloaded_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if is_portable && name_lower.ends_with(".zip") {
        if dir_requires_elevation(exe_dir) {
            anyhow::bail!(
                "Portable folder '{}' is read-only. Extract or move Altair to a writable folder (e.g. D:\\Apps\\Altair or %LOCALAPPDATA%\\Programs\\Altair) and retry.",
                exe_dir.display()
            );
        }
        let staged_new = exe_dir.join("altair.new.exe");
        let staged_old = exe_dir.join("altair.old.exe");
        extract_portable_exe_from_zip(downloaded_path, &staged_new)?;

        for companion in ["altair.com", "altair-cli.exe", "altair-elevator.exe"] {
            let target_path = exe_dir.join(companion);
            let staged_companion = exe_dir.join(format!("{companion}.new"));
            let old_companion = exe_dir.join(format!("{companion}.old"));
            let _ = fs::remove_file(&old_companion);
            let found =
                extract_named_exe_from_zip(downloaded_path, companion, &staged_companion)
                    .with_context(|| format!("Failed extracting companion binary {companion}"))?;
            if found && let Err(first_err) = fs::rename(&staged_companion, &target_path) {
                if target_path.exists() {
                    fs::rename(&target_path, &old_companion).with_context(|| {
                        format!("Could not move old companion binary {companion}")
                    })?;
                    if let Err(err) = fs::rename(&staged_companion, &target_path) {
                        let _ = fs::rename(&old_companion, &target_path);
                        return Err(err).with_context(|| {
                            format!("Could not install updated companion binary {companion}")
                        });
                    }
                } else {
                    return Err(first_err).with_context(|| {
                        format!("Could not install companion binary {companion}")
                    });
                }
            }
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
        anyhow::bail!(
            "Refusing portable self-update from unexpected non-zip asset: {}",
            downloaded_path.display()
        );
    }

    let pid = std::process::id();
    let needs_elevation = dir_requires_elevation(exe_dir);
    let verb_clause = if needs_elevation { " -Verb RunAs" } else { "" };
    let script = format!(
        "Wait-Process -Id {pid} -Timeout 20 -ErrorAction SilentlyContinue; \
         $p = Start-Process -FilePath $env:ALTAIR_UPDATE_SETUP -ArgumentList '/SP-','/SILENT','/CLOSEAPPLICATIONS'{verb_clause} -PassThru; \
         if ($p) {{ $p.WaitForExit() }}; \
         if (Test-Path -LiteralPath $env:ALTAIR_UPDATE_EXE) {{ Start-Process -FilePath $env:ALTAIR_UPDATE_EXE -ArgumentList '--open-window' }}"
    );

    let ps_exe = crate::powershell::resolve_powershell_exe(true);
    Command::new(ps_exe)
        .env("ALTAIR_UPDATE_SETUP", downloaded_path)
        .env("ALTAIR_UPDATE_EXE", &current_exe)
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .context("Failed to launch Inno Setup self-updater helper")?;
    Ok(())
}

#[cfg(windows)]
fn dir_requires_elevation(dir: &Path) -> bool {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let probe = dir.join(format!(
        ".altair_write_probe_{}_{}",
        std::process::id(),
        nonce
    ));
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

/// Runs a detached `scoop update <pkg>` helper after the current process exits, then relaunches Altair.
#[cfg(windows)]
pub fn launch_scoop_altair_update_and_relaunch(prefer_pwsh7: bool) -> Result<()> {
    use crate::scoop::{ScoopCommand, ScoopProvider};
    use std::io::Write as _;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let current_exe = std::env::current_exe().context("Could not resolve current altair.exe")?;
    let scoop_pkg = detect_scoop_altair_package(&current_exe).unwrap_or("altair");
    let pid = std::process::id();
    let ps_exe = crate::powershell::resolve_powershell_exe(prefer_pwsh7);

    let scoop_target = match ScoopProvider::resolve_command(prefer_pwsh7) {
        ScoopCommand::PowerShellScript { script, .. } => script,
        ScoopCommand::ShimCmd(cmd_path) => cmd_path,
    };

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let helper_path = std::env::temp_dir().join(format!("altair-scoop-update-{pid}-{nonce}.ps1"));
    let script_body = format!(
        "Wait-Process -Id {pid} -Timeout 30 -ErrorAction SilentlyContinue\r\n\
         Start-Sleep -Milliseconds 300\r\n\
         & $env:ALTAIR_SCOOP_TARGET update $env:ALTAIR_SCOOP_PKG | Out-Null\r\n\
         if (Test-Path -LiteralPath $env:ALTAIR_UPDATE_EXE) {{ Start-Process -FilePath $env:ALTAIR_UPDATE_EXE -ArgumentList '--open-window','--relaunch' }}\r\n\
         Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\r\n"
    );
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&helper_path)
        .context("Failed to create detached Scoop update script")?;
    f.write_all(script_body.as_bytes())
        .context("Failed to write detached Scoop update script")?;
    drop(f);

    Command::new(&ps_exe)
        .env("ALTAIR_SCOOP_TARGET", &scoop_target)
        .env("ALTAIR_SCOOP_PKG", scoop_pkg)
        .env("ALTAIR_UPDATE_EXE", &current_exe)
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&helper_path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .context("Failed to launch detached Scoop self-update helper")?;
    Ok(())
}

#[cfg(not(windows))]
pub fn launch_scoop_altair_update_and_relaunch(_prefer_pwsh7: bool) -> Result<()> {
    anyhow::bail!("Scoop self-update handoff is only supported on Windows")
}

/// Removes leftover `altair.old.exe` and `.part` files from previous self-updates cleanly.
pub fn cleanup_self_update_leftovers(self_update_dir: &Path) {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for leftover in [
            "altair.old.exe",
            "altair.new.exe",
            "altair.com.old",
            "altair.com.new",
            "altair-cli.exe.old",
            "altair-cli.exe.new",
            "altair-elevator.exe.old",
            "altair-elevator.exe.new",
        ] {
            let candidate = dir.join(leftover);
            if candidate.exists() {
                let _ = fs::remove_file(candidate);
            }
        }
    }
    if let Ok(entries) = fs::read_dir(self_update_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if matches!(p.extension().and_then(|e| e.to_str()), Some("part" | "bak")) {
                let _ = fs::remove_file(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert_eq!(parse_semver_tuple("v0.5.0"), Some((0, 5, 0)));
        assert_eq!(parse_semver_tuple("0.5.1-rc.1"), Some((0, 5, 1)));
        assert!(is_newer_version("0.5.0", "v0.5.1"));
        assert!(is_newer_version("0.5.0", "v1.0.0"));
        assert!(!is_newer_version("0.5.0", "v0.5.0"));
        assert!(!is_newer_version("0.5.1", "v0.5.0"));
        // Prereleases must sort strictly below the stable release.
        assert!(!is_newer_version("0.5.1", "0.5.1-rc.1"));
        assert!(is_newer_version("0.5.1-rc.1", "0.5.1"));
        assert!(is_newer_version("0.5.1-alpha.1", "0.5.1-beta.1"));
    }

    #[test]
    fn sha256sums_parser_and_verification() {
        let payload = b"altair release test payload";
        let mut h = Sha256::new();
        h.update(payload);
        let digest = hex::encode(h.finalize());

        let sums = format!(
            "{digest}  altair-v0.5.1-windows-x64-setup.exe\n\
             aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa *altair-v0.5.1-windows-x64-portable.zip\n"
        );
        assert_eq!(
            parse_sha256sums_for(&sums, "altair-v0.5.1-windows-x64-setup.exe").as_deref(),
            Some(digest.as_str())
        );
        assert!(verify_sha256_bytes(payload, &digest).is_ok());
        assert!(verify_sha256_bytes(payload, "").is_err());
        assert!(
            verify_sha256_bytes(
                payload,
                "0000000000000000000000000000000000000000000000000000000000000000"
            )
            .is_err()
        );
    }

    #[test]
    fn rejects_untrusted_download_hosts_and_http() {
        assert!(
            validate_release_asset_url(
                "https://github.com/dcryptoniun/AltairAppStore/releases/download/v0.5.1/altair-setup.exe"
            )
            .is_ok()
        );
        assert!(validate_release_asset_url("https://evil.example.com/altair-setup.exe").is_err());
        assert!(validate_release_asset_url("http://github.com/evil.exe").is_err());
    }

    #[test]
    fn rejects_zip_slip_entries_in_portable_update() {
        let dir = std::env::temp_dir().join(format!("altair_zipslip_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("bad.zip");
        let out_path = dir.join("altair.new.exe");

        let file = fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        zw.start_file("../altair.exe", SimpleFileOptions::default())
            .unwrap();
        zw.write_all(b"MZ_FAKE").unwrap();
        zw.finish().unwrap();

        assert!(extract_portable_exe_from_zip(&zip_path, &out_path).is_err());
        assert!(!out_path.exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn download_fails_closed_when_checksum_missing() {
        let dir = std::env::temp_dir().join(format!("altair_noshacheck_{}", std::process::id()));
        let release = SelfUpdateRelease {
            version: "0.5.1".into(),
            tag_name: "v0.5.1".into(),
            notes: String::new(),
            html_url: String::new(),
            asset_name: "altair-v0.5.1-windows-x64-setup.exe".into(),
            download_url: "https://github.com/dcryptoniun/AltairAppStore/releases/download/v0.5.1/altair-v0.5.1-windows-x64-setup.exe".into(),
            asset_size: 100,
            expected_sha256: None,
        };
        let (tx, _rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        assert!(
            download_and_verify_self_update(&client, &release, &dir, tx)
                .await
                .is_err()
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn asset_picker_prefers_setup_or_portable() {
        let rel = GitHubReleaseInfo {
            tag_name: "v0.5.5".into(),
            name: None,
            body: None,
            html_url: String::new(),
            published_at: None,
            prerelease: false,
            draft: false,
            assets: vec![
                GitHubReleaseAsset {
                    name: "altair-v0.5.5-windows-x64-portable.zip".into(),
                    size: 100,
                    browser_download_url: "https://github.com/dcryptoniun/AltairAppStore/releases/download/v0.5.5/portable.zip".into(),
                },
                GitHubReleaseAsset {
                    name: "altair-v0.5.5-windows-x64-setup.exe".into(),
                    size: 100,
                    browser_download_url: "https://github.com/dcryptoniun/AltairAppStore/releases/download/v0.5.5/setup.exe".into(),
                },
            ],
        };
        assert_eq!(
            pick_self_update_asset(&rel, false).map(|a| a.name.as_str()),
            Some("altair-v0.5.5-windows-x64-setup.exe")
        );
        assert_eq!(
            pick_self_update_asset(&rel, true).map(|a| a.name.as_str()),
            Some("altair-v0.5.5-windows-x64-portable.zip")
        );
    }

    #[test]
    fn install_channel_detection_distinguishes_scoop_portable_and_setup() {
        assert_eq!(
            detect_altair_install_channel(
                Path::new(r"C:\Users\demo\scoop\apps\altair\current\altair.exe"),
                true,
            ),
            AltairInstallChannel::Scoop
        );
        assert_eq!(
            detect_scoop_altair_package(Path::new(
                r"C:\Users\demo\scoop\apps\altair\current\altair.exe"
            )),
            Some("altair")
        );
        assert_eq!(
            detect_altair_install_channel(
                Path::new(r"C:\Users\demo\scoop\apps\altair-app-store\current\altair.exe"),
                true,
            ),
            AltairInstallChannel::Scoop
        );
        assert_eq!(
            detect_scoop_altair_package(Path::new(
                r"C:\Users\demo\scoop\apps\altair-app-store\current\altair.exe"
            )),
            Some("altair-app-store")
        );
        assert_eq!(
            detect_altair_install_channel(
                Path::new(r"C:\Users\demo\scoop\shims\altair-gui.exe"),
                true,
            ),
            AltairInstallChannel::Scoop
        );
        assert_eq!(
            detect_altair_install_channel(Path::new(r"D:\PortableApps\Altair\altair.exe"), true,),
            AltairInstallChannel::PortableZip
        );
        assert_eq!(
            detect_scoop_altair_package(Path::new(r"D:\PortableApps\Altair\altair.exe")),
            None
        );
        assert_eq!(
            detect_altair_install_channel(
                Path::new(r"C:\Program Files\Altair App Store\altair.exe"),
                false,
            ),
            AltairInstallChannel::InnoSetup
        );
    }

    #[test]
    fn scoop_shim_prefers_altair_app_store_when_installed() {
        let root = std::env::temp_dir().join(format!(
            "altair_scoop_shim_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let scoop_root = root.join("scoop");
        let shim = scoop_root.join("shims").join("altair.exe");
        let extras_exe = scoop_root
            .join("apps")
            .join("altair-app-store")
            .join("current")
            .join("altair.exe");
        fs::create_dir_all(extras_exe.parent().unwrap()).unwrap();
        fs::write(&extras_exe, b"").unwrap();
        assert_eq!(detect_scoop_altair_package(&shim), Some("altair-app-store"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cleanup_self_update_leftovers_removes_only_part_and_bak_in_stage_dir() {
        let dir = std::env::temp_dir().join(format!(
            "altair_selfupd_cleanup_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = fs::create_dir_all(&dir);
        let part = dir.join("setup.exe.part");
        let bak = dir.join("old.bak");
        let keep = dir.join("altair-setup.exe");
        fs::write(&part, b"partial").unwrap();
        fs::write(&bak, b"backup").unwrap();
        fs::write(&keep, b"good").unwrap();

        cleanup_self_update_leftovers(&dir);
        assert!(!part.exists());
        assert!(!bak.exists());
        assert!(keep.exists());
        let _ = fs::remove_dir_all(dir);
    }
}
