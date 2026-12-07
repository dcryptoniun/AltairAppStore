use crate::elevated::{ElevatedBatchEvent, ElevatedCommandSpec, run_elevated_batch};
use crate::startup::is_running_elevated;
use anyhow::{Context, Result, anyhow};
use std::path::PathBuf;
use std::process::Stdio;
use tokio::process::Command;
use tokio::sync::mpsc;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Core & optional system package managers Altair depends on or integrates with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PackageManagerKind {
    Winget,
    PowerShell7,
    Scoop,
    Chocolatey,
    Git,
}

impl PackageManagerKind {
    pub const fn all() -> [Self; 5] {
        [
            Self::Winget,
            Self::PowerShell7,
            Self::Scoop,
            Self::Chocolatey,
            Self::Git,
        ]
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Winget => "WinGet (App Installer)",
            Self::PowerShell7 => "PowerShell 7 (pwsh)",
            Self::Scoop => "Scoop",
            Self::Chocolatey => "Chocolatey",
            Self::Git => "Git for Windows",
        }
    }

    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Winget => "WinGet",
            Self::PowerShell7 => "PowerShell 7",
            Self::Scoop => "Scoop",
            Self::Chocolatey => "Chocolatey",
            Self::Git => "Git",
        }
    }

    pub const fn is_core_dependency(self) -> bool {
        matches!(self, Self::Winget)
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Winget => {
                "Primary Windows package manager required for Altair's store installs & updates."
            }
            Self::PowerShell7 => {
                "Modern cross-platform PowerShell 7.x used preferentially for faster elevated batches and UTF-8 hooks (falls back to built-in 5.1)."
            }
            Self::Scoop => "User-space portable CLI/app manager (zero UAC prompts).",
            Self::Chocolatey => {
                "Enterprise / PowerShell system package manager (requires UAC admin)."
            }
            Self::Git => "Required by Scoop buckets to sync manifests cleanly.",
        }
    }
}

/// Detected runtime availability and version of a system package manager dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageManagerStatus {
    pub kind: PackageManagerKind,
    pub installed: bool,
    pub version: Option<String>,
    pub exe_path: Option<PathBuf>,
    pub note: String,
}

/// Extracts a clean version token from `--version` stdout for each supported manager.
pub fn parse_pm_version_output(kind: PackageManagerKind, raw: &str) -> Option<String> {
    for line in raw.lines() {
        let clean = line.trim();
        if clean.is_empty() {
            continue;
        }
        match kind {
            PackageManagerKind::Winget => {
                // e.g. "v1.10.340" or "Windows Package Manager v1.9.25200"
                for tok in clean.split_whitespace().rev() {
                    let trimmed = tok.trim_start_matches(['v', 'V']);
                    if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
                        && trimmed.contains('.')
                    {
                        return Some(trimmed.to_string());
                    }
                }
            }
            PackageManagerKind::Scoop => {
                // e.g. "Current Scoop version:" followed by commit/version line, or "v0.5.2"
                let lower = clean.to_ascii_lowercase();
                if lower.starts_with("current scoop") {
                    continue;
                }
                if let Some(tok) = clean.split_whitespace().next() {
                    let trimmed = tok.trim_start_matches(['v', 'V']);
                    if trimmed
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_alphanumeric())
                    {
                        return Some(trimmed.to_string());
                    }
                }
            }
            PackageManagerKind::Chocolatey => {
                // e.g. "2.4.1" or "Chocolatey v2.4.1"
                for tok in clean.split_whitespace().rev() {
                    let trimmed = tok.trim_start_matches(['v', 'V']);
                    if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
                        && trimmed.contains('.')
                    {
                        return Some(trimmed.to_string());
                    }
                }
            }
            PackageManagerKind::Git => {
                // e.g. "git version 2.47.1.windows.1"
                let cleaned = clean.strip_prefix("git version ").unwrap_or(clean).trim();
                if !cleaned.is_empty() {
                    return Some(cleaned.to_string());
                }
            }
            PackageManagerKind::PowerShell7 => {
                // e.g. "PowerShell 7.5.0"
                for tok in clean.split_whitespace().rev() {
                    let trimmed = tok.trim_start_matches(['v', 'V']);
                    if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
                        && trimmed.contains('.')
                    {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }
    None
}

async fn resolve_exe_path(candidate: &str) -> Option<PathBuf> {
    let mut cmd = Command::new("where.exe");
    cmd.arg(candidate)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().await.ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(PathBuf::from)
}

async fn probe_command_version(
    program: &str,
    args: &[&str],
    via_cmd: bool,
) -> Option<(String, Option<PathBuf>)> {
    let mut cmd = if via_cmd {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(program).args(args);
        c
    } else {
        let mut c = Command::new(program);
        c.args(args);
        c
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output().await.ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let combined = if stdout.trim().is_empty() {
        stderr
    } else {
        stdout
    };
    let path = resolve_exe_path(program).await;
    Some((combined, path))
}

/// Checks system availability and versions for WinGet, Scoop, Chocolatey, and Git concurrently.
pub async fn check_package_manager_dependencies() -> Vec<PackageManagerStatus> {
    let winget_fut = async {
        if let Some((out, path)) = probe_command_version("winget", &["--version"], false).await {
            let version = parse_pm_version_output(PackageManagerKind::Winget, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Winget,
                installed: true,
                version,
                exe_path: path,
                note: "Installed and ready.".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Winget,
                installed: false,
                version: None,
                exe_path: None,
                note: "Missing! Click Install to install Microsoft App Installer (WinGet)."
                    .to_string(),
            }
        }
    };

    let scoop_fut = async {
        let mut shim_path = None;
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let shim = PathBuf::from(profile)
                .join("scoop")
                .join("shims")
                .join("scoop.cmd");
            if shim.exists() {
                shim_path = Some(shim);
            }
        }
        let cmd_target = shim_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "scoop".to_string());
        if let Some((out, resolved)) =
            probe_command_version(&cmd_target, &["--version"], true).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Scoop, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Scoop,
                installed: true,
                version,
                exe_path: shim_path.or(resolved),
                note: "Installed (portable user-space apps).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Scoop,
                installed: false,
                version: None,
                exe_path: None,
                note: "Optional — install for non-admin portable utilities.".to_string(),
            }
        }
    };

    let choco_fut = async {
        if let Some((out, path)) = probe_command_version("choco", &["--version"], false).await {
            let version = parse_pm_version_output(PackageManagerKind::Chocolatey, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Chocolatey,
                installed: true,
                version,
                exe_path: path,
                note: "Installed (system-level Chocolatey packages).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Chocolatey,
                installed: false,
                version: None,
                exe_path: None,
                note: "Optional — install for legacy/enterprise packages (requires UAC)."
                    .to_string(),
            }
        }
    };

    let git_fut = async {
        if let Some((out, path)) = probe_command_version("git", &["--version"], false).await {
            let version = parse_pm_version_output(PackageManagerKind::Git, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Git,
                installed: true,
                version,
                exe_path: path,
                note: "Installed (supports Scoop buckets & Git tools).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Git,
                installed: false,
                version: None,
                exe_path: None,
                note: "Optional — recommended if you use Scoop buckets.".to_string(),
            }
        }
    };

    let pwsh_fut = async {
        let target = crate::powershell::find_pwsh7_path()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "pwsh".to_string());
        if let Some((out, path)) = probe_command_version(&target, &["--version"], false).await {
            let version = parse_pm_version_output(PackageManagerKind::PowerShell7, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::PowerShell7,
                installed: true,
                version,
                exe_path: path.or_else(crate::powershell::find_pwsh7_path),
                note: "Installed (preferred over legacy Windows PowerShell 5.1).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::PowerShell7,
                installed: false,
                version: None,
                exe_path: None,
                note: "Optional — using built-in Windows PowerShell 5.1 fallback.".to_string(),
            }
        }
    };

    let (w, pw, s, c, g) = tokio::join!(winget_fut, pwsh_fut, scoop_fut, choco_fut, git_fut);
    vec![w, pw, s, c, g]
}

async fn run_quiet_command(program: &str, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .await
        .with_context(|| format!("Failed to start {program}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !out.status.success() {
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(anyhow!(
            "{program} exited with {:?}: {detail}",
            out.status.code()
        ));
    }
    Ok(if stdout.is_empty() { stderr } else { stdout })
}

async fn install_winget_msixbundle(http: &reqwest::Client) -> Result<String> {
    let resp = http
        .get("https://aka.ms/getwinget")
        .send()
        .await
        .context("Download Microsoft App Installer (aka.ms/getwinget)")?
        .error_for_status()
        .context("Microsoft App Installer download returned error status")?;
    let bytes = resp.bytes().await?;
    let tmp = std::env::temp_dir().join("Altair_AppInstaller.msixbundle");
    tokio::fs::write(&tmp, &bytes).await?;

    let escaped = tmp.to_string_lossy().replace('\'', "''");
    let script = format!("Add-AppxPackage -Path '{escaped}' -ForceApplicationShutdown");
    let ps_exe = crate::powershell::resolve_powershell_exe(true);
    let res = run_quiet_command(
        &ps_exe,
        &[
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ],
    )
    .await;
    let _ = tokio::fs::remove_file(&tmp).await;
    res.map(|_| "Installed/Updated Microsoft App Installer (WinGet).".to_string())
}

/// Installs or updates a system package manager dependency (`WinGet`, `Scoop`, `Chocolatey`, `Git`).
pub async fn install_or_update_package_manager(
    kind: PackageManagerKind,
    is_update: bool,
    http: &reqwest::Client,
) -> Result<String> {
    match kind {
        PackageManagerKind::Winget => {
            if is_update
                && run_quiet_command(
                    "winget",
                    &[
                        "upgrade",
                        "--id",
                        "Microsoft.AppInstaller",
                        "--exact",
                        "--silent",
                        "--accept-package-agreements",
                        "--accept-source-agreements",
                        "--disable-interactivity",
                    ],
                )
                .await
                .is_ok()
            {
                return Ok("Updated Microsoft App Installer (WinGet).".to_string());
            }
            install_winget_msixbundle(http).await
        }
        PackageManagerKind::Scoop => {
            if is_update {
                let exe = if let Ok(profile) = std::env::var("USERPROFILE") {
                    let shim = PathBuf::from(profile)
                        .join("scoop")
                        .join("shims")
                        .join("scoop.cmd");
                    if shim.exists() {
                        shim.to_string_lossy().into_owned()
                    } else {
                        "scoop".to_string()
                    }
                } else {
                    "scoop".to_string()
                };
                run_quiet_command("cmd", &["/C", &exe, "update"]).await?;
                Ok("Updated Scoop and default buckets.".to_string())
            } else {
                let ps_exe = crate::powershell::resolve_powershell_exe(true);
                run_quiet_command(
                    &ps_exe,
                    &[
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        "Invoke-RestMethod -Uri https://get.scoop.sh | Invoke-Expression",
                    ],
                )
                .await?;
                Ok("Installed Scoop successfully.".to_string())
            }
        }
        PackageManagerKind::PowerShell7 => {
            let verb = if is_update { "upgrade" } else { "install" };
            if run_quiet_command(
                "winget",
                &[
                    verb,
                    "--id",
                    "Microsoft.PowerShell",
                    "--exact",
                    "--silent",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                    "--disable-interactivity",
                ],
            )
            .await
            .is_ok()
            {
                return Ok(format!(
                    "{} PowerShell 7 via WinGet.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_quiet_command("cmd", &["/C", "scoop", scoop_verb, "pwsh"]).await?;
            Ok(format!(
                "{} PowerShell 7 via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
        PackageManagerKind::Chocolatey => {
            let ps_exe = crate::powershell::resolve_powershell_exe(true);
            let ps_script = if is_update {
                "choco upgrade chocolatey -y".to_string()
            } else {
                "Set-ExecutionPolicy Bypass -Scope Process -Force; [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor 3072; iex ((New-Object System.Net.WebClient).DownloadString('https://community.chocolatey.org/install.ps1'))".to_string()
            };
            if is_running_elevated() {
                run_quiet_command(
                    &ps_exe,
                    &[
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        &ps_script,
                    ],
                )
                .await?;
                return Ok(if is_update {
                    "Updated Chocolatey successfully.".to_string()
                } else {
                    "Installed Chocolatey successfully.".to_string()
                });
            }

            let spec = ElevatedCommandSpec {
                display_cmd: if is_update {
                    "choco upgrade chocolatey -y".to_string()
                } else {
                    "Install Chocolatey (community.chocolatey.org/install.ps1)".to_string()
                },
                program: ps_exe,
                args: vec![
                    "-NoProfile".to_string(),
                    "-ExecutionPolicy".to_string(),
                    "Bypass".to_string(),
                    "-Command".to_string(),
                    ps_script,
                ],
                machine_fallback_args: None,
                follow_up_args: None,
                note: None,
            };
            let (tx, mut rx) = mpsc::unbounded_channel();
            run_elevated_batch(vec![spec], true, tx).await;
            while let Some(ev) = rx.recv().await {
                if let ElevatedBatchEvent::Finished { result, .. } = ev {
                    result?;
                    return Ok(if is_update {
                        "Updated Chocolatey with Administrator privileges.".to_string()
                    } else {
                        "Installed Chocolatey with Administrator privileges.".to_string()
                    });
                }
            }
            Err(anyhow!(
                "Elevated Chocolatey setup did not report completion"
            ))
        }
        PackageManagerKind::Git => {
            let verb = if is_update { "upgrade" } else { "install" };
            if run_quiet_command(
                "winget",
                &[
                    verb,
                    "--id",
                    "Git.Git",
                    "--exact",
                    "--silent",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                    "--disable-interactivity",
                ],
            )
            .await
            .is_ok()
            {
                return Ok(format!(
                    "{} Git for Windows via WinGet.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_quiet_command("cmd", &["/C", "scoop", scoop_verb, "git"]).await?;
            Ok(format!(
                "{} Git via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PackageManagerKind, parse_pm_version_output};

    #[test]
    fn parses_package_manager_versions() {
        assert_eq!(
            parse_pm_version_output(
                PackageManagerKind::Winget,
                "Windows Package Manager v1.10.340"
            )
            .as_deref(),
            Some("1.10.340")
        );
        assert_eq!(
            parse_pm_version_output(PackageManagerKind::Winget, "v1.9.25200").as_deref(),
            Some("1.9.25200")
        );
        assert_eq!(
            parse_pm_version_output(
                PackageManagerKind::Scoop,
                "Current Scoop version:\nv0.5.2 - Released at 2024-08-22"
            )
            .as_deref(),
            Some("0.5.2")
        );
        assert_eq!(
            parse_pm_version_output(PackageManagerKind::Chocolatey, "2.4.1").as_deref(),
            Some("2.4.1")
        );
        assert_eq!(
            parse_pm_version_output(PackageManagerKind::Git, "git version 2.47.1.windows.1")
                .as_deref(),
            Some("2.47.1.windows.1")
        );
    }
}
