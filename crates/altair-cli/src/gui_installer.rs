//! Fail-closed installer downloader for `altair install gui`.
//!
//! Fetches the official Altair Desktop GUI Inno Setup installer and `SHA256SUMS.txt` from
//! `dcryptoniun/AltairAppStore` GitHub Releases, verifies SHA-256 before executing anything,
//! and cleans up temporary installer files on exit.

use sha2::{Digest as _, Sha256};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
pub const GUI_UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{9F4E8C72-3D61-4C5E-A289-4F0B7C5E8A12}_is1";
const RELEASES_API_BASE: &str = "https://api.github.com/repos/dcryptoniun/AltairAppStore/releases";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiInstallOptions {
    pub version: Option<String>,
    pub silent: bool,
    pub yes: bool,
    pub json: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
}

/// Validates a requested release version/tag (e.g. `0.7.1` or `v0.7.1`).
pub fn validate_release_version(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_start_matches('v');
    if trimmed.is_empty()
        || trimmed.len() > 32
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
    {
        return Err(format!("Invalid release version: `{raw}`"));
    }
    Ok(trimmed.to_string())
}

/// Selects the official Windows x64 GUI setup installer and `SHA256SUMS.txt` assets.
pub fn select_gui_setup_asset(assets: &[ReleaseAsset]) -> Option<(&ReleaseAsset, &ReleaseAsset)> {
    let setup = assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower.starts_with("altair-v")
            && lower.ends_with("-windows-x64-setup.exe")
            && !lower.contains("cli")
            && a.download_url
                .starts_with("https://github.com/dcryptoniun/AltairAppStore/")
    })?;
    let sums = assets.iter().find(|a| {
        a.name.eq_ignore_ascii_case("SHA256SUMS.txt")
            && a.download_url
                .starts_with("https://github.com/dcryptoniun/AltairAppStore/")
    })?;
    Some((setup, sums))
}

/// Extracts the expected 64-character lowercase SHA-256 hex digest for `asset_name`.
pub fn parse_sha256sums_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for line in sums_text.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(raw_name) = parts.next() else {
            continue;
        };
        let clean_name = raw_name.trim_start_matches('*').to_ascii_lowercase();
        if clean_name == target && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Computes SHA-256 of `path` and fails closed if it does not match `expected_hex`.
pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> anyhow::Result<()> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual = hex::encode(hasher.finalize());
    let expected = expected_hex.trim().to_ascii_lowercase();
    if actual != expected {
        anyhow::bail!(
            "SHA-256 mismatch for {}: expected {expected}, got {actual}",
            path.display()
        );
    }
    Ok(())
}

fn is_same_executable(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

/// Finds a sibling GUI `altair.exe` alongside the running CLI executable, guarding against
/// self-recursion when the standalone CLI itself is named `altair.exe`.
pub fn find_sibling_gui_exe() -> Option<PathBuf> {
    let curr = std::env::current_exe().ok()?;
    let candidate = curr.with_file_name("altair.exe");
    if candidate.is_file() && !is_same_executable(&curr, &candidate) {
        return Some(candidate);
    }
    None
}

/// Finds an installed Altair Desktop GUI executable via sibling check or Windows Registry.
pub fn find_gui_exe() -> Option<PathBuf> {
    if let Some(sibling) = find_sibling_gui_exe() {
        return Some(sibling);
    }
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

        let curr = std::env::current_exe().ok();
        for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            let root = RegKey::predef(hive);
            if let Ok(key) = root.open_subkey(GUI_UNINSTALL_KEY)
                && let Ok(dir) = key.get_value::<String, _>("InstallLocation")
            {
                let exe = PathBuf::from(dir.trim()).join("altair.exe");
                if exe.is_file() && curr.as_deref().is_none_or(|c| !is_same_executable(c, &exe)) {
                    return Some(exe);
                }
            }
        }
    }
    None
}

fn build_http_client(proxy_url: Option<&str>) -> reqwest::Client {
    let mut builder =
        reqwest::Client::builder().user_agent(concat!("Altair-CLI/", env!("CARGO_PKG_VERSION")));
    if let Some(raw) = proxy_url.map(str::trim).filter(|s| !s.is_empty())
        && let Ok(proxy) = reqwest::Proxy::all(raw)
    {
        builder = builder.proxy(proxy);
    }
    builder.build().unwrap_or_else(|_| reqwest::Client::new())
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub async fn install_gui(opts: GuiInstallOptions, proxy_url: Option<&str>) -> i32 {
    if !cfg!(windows) {
        let msg = "`altair install gui` is only supported on Windows.";
        if opts.json {
            println!("{}", serde_json::json!({ "ok": false, "error": msg }));
        } else {
            eprintln!("altair error: {msg}");
        }
        return 3;
    }

    let client = build_http_client(proxy_url);
    let url = match &opts.version {
        Some(ver) => format!("{RELEASES_API_BASE}/tags/v{ver}"),
        None => format!("{RELEASES_API_BASE}/latest"),
    };

    let release_json: serde_json::Value = match client.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.json().await {
            Ok(v) => v,
            Err(err) => {
                eprintln!("Failed to parse GitHub release metadata: {err}");
                return 1;
            }
        },
        Ok(resp) => {
            eprintln!("GitHub release lookup failed: HTTP {}", resp.status());
            return 1;
        }
        Err(err) => {
            eprintln!("Failed to reach GitHub Releases API: {err}");
            return 1;
        }
    };

    let tag = release_json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let assets: Vec<ReleaseAsset> = release_json
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    Some(ReleaseAsset {
                        name: item.get("name")?.as_str()?.to_string(),
                        download_url: item.get("browser_download_url")?.as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let Some((setup_asset, sums_asset)) = select_gui_setup_asset(&assets) else {
        eprintln!(
            "Release `{tag}` does not contain both the Windows GUI setup installer and SHA256SUMS.txt."
        );
        return 1;
    };

    if !opts.json {
        println!("Downloading {} ({tag})...", setup_asset.name);
    }

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_dir =
        std::env::temp_dir().join(format!("altair-gui-setup-{}-{nonce}", std::process::id()));
    if let Err(err) = std::fs::create_dir_all(&tmp_dir) {
        eprintln!("Failed to create temp download directory: {err}");
        return 1;
    }
    let _guard = TempDirGuard(tmp_dir.clone());

    let sums_text = match client.get(&sums_asset.download_url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.text().await {
            Ok(t) => t,
            Err(err) => {
                eprintln!("Failed to read SHA256SUMS.txt: {err}");
                return 1;
            }
        },
        Ok(resp) => {
            eprintln!("Failed to download SHA256SUMS.txt: HTTP {}", resp.status());
            return 1;
        }
        Err(err) => {
            eprintln!("Failed to download SHA256SUMS.txt: {err}");
            return 1;
        }
    };

    let Some(expected_hash) = parse_sha256sums_for_asset(&sums_text, &setup_asset.name) else {
        eprintln!(
            "Refusing to run installer: no valid SHA-256 entry found for `{}` in SHA256SUMS.txt.",
            setup_asset.name
        );
        return 1;
    };

    let setup_bytes = match client.get(&setup_asset.download_url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.bytes().await {
            Ok(b) => b,
            Err(err) => {
                eprintln!("Failed to download installer payload: {err}");
                return 1;
            }
        },
        Ok(resp) => {
            eprintln!(
                "Failed to download {}: HTTP {}",
                setup_asset.name,
                resp.status()
            );
            return 1;
        }
        Err(err) => {
            eprintln!("Failed to download {}: {err}", setup_asset.name);
            return 1;
        }
    };

    let setup_path = tmp_dir.join(&setup_asset.name);
    if let Err(err) = std::fs::write(&setup_path, &setup_bytes) {
        eprintln!("Failed to write installer to disk: {err}");
        return 1;
    }

    if let Err(err) = verify_file_sha256(&setup_path, &expected_hash) {
        eprintln!("Security check failed: {err}");
        return 1;
    }

    if !opts.json {
        println!(
            "SHA-256 verified ({}). Launching installer...",
            &expected_hash[..12]
        );
    }

    let mut cmd = Command::new(&setup_path);
    if opts.silent || opts.yes {
        cmd.args(["/VERYSILENT", "/NORESTART", "/TASKS=addtopath"]);
    }
    match cmd.status() {
        Ok(status) => {
            let code = status.code().unwrap_or(1);
            if opts.json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": status.success(),
                        "tag": tag,
                        "asset": setup_asset.name,
                        "sha256": expected_hash,
                        "exit_code": code,
                    })
                );
            } else if status.success() {
                println!("Altair Desktop GUI ({tag}) installed successfully.");
            } else {
                eprintln!("Installer exited with code {code}.");
            }
            if status.success() { 0 } else { 1 }
        }
        Err(err) => {
            eprintln!("Failed to launch {}: {err}", setup_path.display());
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ReleaseAsset, parse_sha256sums_for_asset, select_gui_setup_asset, validate_release_version,
        verify_file_sha256,
    };

    #[test]
    fn validates_release_versions() {
        assert_eq!(validate_release_version("v0.7.1").unwrap(), "0.7.1");
        assert_eq!(
            validate_release_version("0.7.2-rc.1").unwrap(),
            "0.7.2-rc.1"
        );
        assert!(validate_release_version("").is_err());
        assert!(validate_release_version("0.7.1/../../evil").is_err());
        assert!(validate_release_version("0.7.1;whoami").is_err());
    }

    #[test]
    fn selects_only_official_gui_setup_and_sums() {
        let base = "https://github.com/dcryptoniun/AltairAppStore/releases/download/v0.7.1";
        let assets = vec![
            ReleaseAsset {
                name: "altair-cli-v0.7.1-windows-x64-setup.exe".into(),
                download_url: format!("{base}/altair-cli-v0.7.1-windows-x64-setup.exe"),
            },
            ReleaseAsset {
                name: "altair-v0.7.1-windows-x64-setup.exe".into(),
                download_url: format!("{base}/altair-v0.7.1-windows-x64-setup.exe"),
            },
            ReleaseAsset {
                name: "SHA256SUMS.txt".into(),
                download_url: format!("{base}/SHA256SUMS.txt"),
            },
        ];
        let (setup, sums) = select_gui_setup_asset(&assets).unwrap();
        assert_eq!(setup.name, "altair-v0.7.1-windows-x64-setup.exe");
        assert_eq!(sums.name, "SHA256SUMS.txt");

        let untrusted = vec![
            ReleaseAsset {
                name: "altair-v0.7.1-windows-x64-setup.exe".into(),
                download_url: "https://evil.example.com/setup.exe".into(),
            },
            ReleaseAsset {
                name: "SHA256SUMS.txt".into(),
                download_url: format!("{base}/SHA256SUMS.txt"),
            },
        ];
        assert!(select_gui_setup_asset(&untrusted).is_none());
    }

    #[test]
    fn parses_and_verifies_sha256_fail_closed() {
        let hash = "7901c01ee4f3ed3e3a274bcdece1c8a41a710aab81d5b50e7cffa2500badbaba";
        let sums = format!(
            "{hash}  *altair-v0.7.1-windows-x64-setup.exe\n\
             952f90490f9e7b0cebead5266ca4b9fd0f9632b0b2ac93c2734bbc110b1cf11a  altair-v0.7.1-windows-x64-portable.zip\n"
        );
        assert_eq!(
            parse_sha256sums_for_asset(&sums, "altair-v0.7.1-windows-x64-setup.exe").as_deref(),
            Some(hash)
        );
        assert!(parse_sha256sums_for_asset(&sums, "missing.exe").is_none());
        assert!(parse_sha256sums_for_asset("notahash  foo.exe", "foo.exe").is_none());

        let tmp = std::env::temp_dir().join(format!("altair-sha-test-{}", std::process::id()));
        std::fs::write(&tmp, b"hello").unwrap();
        let hello_sha = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(verify_file_sha256(&tmp, hello_sha).is_ok());
        assert!(verify_file_sha256(&tmp, hash).is_err());
        let _ = std::fs::remove_file(&tmp);
    }
}
