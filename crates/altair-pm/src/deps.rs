use crate::elevated::{ElevatedBatchEvent, ElevatedCommandSpec, run_elevated_batch};
use crate::startup::is_running_elevated;
use crate::tool_paths::{
    ToolId, get_tool_custom_paths, read_fresh_windows_env, resolve_tool_candidates,
    resolve_winget_program,
};
use anyhow::{Context, Result, anyhow};
use std::collections::HashMap;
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
    WindowsPowerShell,
    Scoop,
    Chocolatey,
    Git,
    Node,
    Pipx,
    Uv,
    DotNet,
    Cargo,
    Bun,
    Pip,
    Vcpkg,
}

impl PackageManagerKind {
    pub const fn all() -> [Self; 14] {
        [
            Self::Winget,
            Self::PowerShell7,
            Self::WindowsPowerShell,
            Self::Scoop,
            Self::Chocolatey,
            Self::Git,
            Self::Node,
            Self::Pipx,
            Self::Uv,
            Self::DotNet,
            Self::Cargo,
            Self::Bun,
            Self::Pip,
            Self::Vcpkg,
        ]
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Winget => "WinGet (App Installer)",
            Self::PowerShell7 => "PowerShell 7 (pwsh)",
            Self::WindowsPowerShell => "Windows PowerShell (5.1 Fallback)",
            Self::Scoop => "Scoop",
            Self::Chocolatey => "Chocolatey",
            Self::Git => "Git for Windows",
            Self::Node => "Node.js & npm",
            Self::Pipx => "pipx (Python CLI)",
            Self::Uv => "uv (Python Tooling)",
            Self::DotNet => ".NET SDK / CLI",
            Self::Cargo => "Rust & Cargo",
            Self::Bun => "Bun Runtime",
            Self::Pip => "Python pip (Global)",
            Self::Vcpkg => "vcpkg (C/C++ Classic)",
        }
    }

    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Winget => "WinGet",
            Self::PowerShell7 => "PowerShell 7",
            Self::WindowsPowerShell => "PowerShell 5.1",
            Self::Scoop => "Scoop",
            Self::Chocolatey => "Chocolatey",
            Self::Git => "Git",
            Self::Node => "Node / npm",
            Self::Pipx => "pipx",
            Self::Uv => "uv",
            Self::DotNet => ".NET CLI",
            Self::Cargo => "Cargo",
            Self::Bun => "Bun",
            Self::Pip => "pip",
            Self::Vcpkg => "vcpkg",
        }
    }

    /// Returns a concise tooltip describing how Altair installs or updates this dependency.
    pub const fn install_tooltip(self, installed: bool) -> &'static str {
        match (self, installed) {
            (Self::Winget, false) => "Download & install Microsoft App Installer (WinGet)",
            (Self::Winget, true) => "Update WinGet / Microsoft.AppInstaller",
            (Self::PowerShell7, false) => {
                "Install PowerShell 7 (Microsoft.PowerShell) via WinGet or Scoop"
            }
            (Self::PowerShell7, true) => "Upgrade PowerShell 7 (pwsh) via WinGet or Scoop",
            (Self::Scoop, false) => "Install Scoop via official get.scoop.sh PowerShell script",
            (Self::Scoop, true) => "Run 'scoop update' to refresh Scoop and buckets",
            (Self::Chocolatey, false) => "Install Chocolatey via UAC-elevated official script",
            (Self::Chocolatey, true) => "Upgrade Chocolatey via UAC ('choco upgrade chocolatey')",
            (Self::Git, false) => "Install Git.Git via WinGet or Scoop",
            (Self::Git, true) => "Upgrade Git for Windows",
            (Self::Node, false) => "Install Node.js LTS & npm via WinGet or Scoop",
            (Self::Node, true) => "Upgrade Node.js LTS & npm",
            (Self::Pipx, false) => "Install pipx via Scoop, Python pip (--user), or uv",
            (Self::Pipx, true) => "Upgrade pipx",
            (Self::Uv, false) => "Install uv via WinGet or Scoop",
            (Self::Uv, true) => "Upgrade uv",
            (Self::DotNet, false) => "Install .NET SDK via WinGet or Scoop",
            (Self::DotNet, true) => "Upgrade .NET SDK",
            (Self::Cargo, false) => "Install Rustup toolchain & Cargo via WinGet or Scoop",
            (Self::Cargo, true) => "Update Rustup toolchain & Cargo",
            (Self::Bun, false) => "Install Bun runtime via WinGet or Scoop",
            (Self::Bun, true) => "Upgrade Bun runtime (`bun upgrade` / WinGet)",
            (Self::Pip, false) => "Install Python 3 & pip via WinGet or Scoop",
            (Self::Pip, true) => "Upgrade Python pip",
            (Self::Vcpkg, false) => "Configure classic-mode vcpkg via custom path or VCPKG_ROOT",
            (Self::Vcpkg, true) => "Configure vcpkg",
            (Self::WindowsPowerShell, _) => "Built-in Windows PowerShell 5.1 fallback runtime",
        }
    }

    pub const fn is_core_dependency(self) -> bool {
        matches!(self, Self::Winget)
    }

    pub const fn is_os_builtin(self) -> bool {
        matches!(self, Self::WindowsPowerShell)
    }

    pub const fn is_dev_runtime(self) -> bool {
        matches!(
            self,
            Self::Node
                | Self::Pipx
                | Self::Uv
                | Self::DotNet
                | Self::Cargo
                | Self::Bun
                | Self::Pip
                | Self::Vcpkg
        )
    }

    pub const fn tool_id(self) -> Option<ToolId> {
        match self {
            Self::Winget => Some(ToolId::Winget),
            Self::PowerShell7 => Some(ToolId::PowerShell7),
            Self::WindowsPowerShell => None,
            Self::Scoop => Some(ToolId::Scoop),
            Self::Chocolatey => Some(ToolId::Chocolatey),
            Self::Git => Some(ToolId::Git),
            Self::Node => Some(ToolId::Node),
            Self::Pipx => Some(ToolId::Pipx),
            Self::Uv => Some(ToolId::Uv),
            Self::DotNet => Some(ToolId::DotNet),
            Self::Cargo => Some(ToolId::Cargo),
            Self::Bun => Some(ToolId::Bun),
            Self::Pip => Some(ToolId::Pip),
            Self::Vcpkg => Some(ToolId::Vcpkg),
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Winget => {
                "Primary Windows package manager required for Altair's store installs & updates."
            }
            Self::PowerShell7 => {
                "Modern cross-platform PowerShell 7.x used preferentially for faster elevated batches, UTF-8 hooks, and PowerShell Gallery."
            }
            Self::WindowsPowerShell => {
                "Built-in Windows PowerShell 5.x runtime used automatically as a fallback whenever PowerShell 7 is not installed."
            }
            Self::Scoop => "User-space portable CLI/app manager (zero UAC prompts).",
            Self::Chocolatey => {
                "Enterprise / PowerShell system package manager (requires UAC admin)."
            }
            Self::Git => "Required by Scoop buckets and vcpkg ports cleanly.",
            Self::Node => {
                "Prerequisite runtime for managing global npm CLI tools (project node_modules are never scanned)."
            }
            Self::Pipx => {
                "Isolated global Python CLI runner (project virtualenvs are never scanned)."
            }
            Self::Uv => "Fast Rust-based Python package & global `uv tool` manager.",
            Self::DotNet => {
                "Required runtime for managing `.NET` global CLI tools (`dotnet tool list --global`)."
            }
            Self::Cargo => {
                "Rust package manager & crates.io binary runner (`~/.cargo/.crates2.json`)."
            }
            Self::Bun => "Ultra-fast JS/TS runtime supporting global CLI packages (`bun add -g`).",
            Self::Pip => {
                "Advanced opt-in Python `pip` CLI; prefer `pipx`/`uv tool` for CLI apps to avoid PEP 668 dependency conflicts."
            }
            Self::Vcpkg => {
                "Microsoft C/C++ classic library port manager (requires `VCPKG_ROOT` or custom `vcpkg.exe` path)."
            }
        }
    }
}

/// Detected runtime availability, installed version, and pending update of a system dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageManagerStatus {
    pub kind: PackageManagerKind,
    pub installed: bool,
    pub version: Option<String>,
    pub available_version: Option<String>,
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
            PackageManagerKind::PowerShell7
            | PackageManagerKind::WindowsPowerShell
            | PackageManagerKind::Node
            | PackageManagerKind::Pipx
            | PackageManagerKind::Uv
            | PackageManagerKind::DotNet
            | PackageManagerKind::Cargo
            | PackageManagerKind::Bun
            | PackageManagerKind::Pip
            | PackageManagerKind::Vcpkg => {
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

async fn probe_single_candidate(
    program: &std::path::Path,
    args: &[&str],
    fresh_path: Option<&str>,
) -> Option<(String, Option<PathBuf>)> {
    let ext = program
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut cmd = if ext == "ps1" {
        let ps_exe = crate::powershell::resolve_powershell_exe(true);
        let mut c = Command::new(ps_exe);
        c.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(program)
        .args(args);
        c
    } else if ext == "cmd" || ext == "bat" {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(program).args(args);
        c
    } else {
        let mut c = Command::new(program);
        c.args(args);
        c
    };

    if let Some(p) = fresh_path
        && !p.is_empty()
    {
        cmd.env("PATH", p);
    }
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
    Some((combined, Some(program.to_path_buf())))
}

async fn probe_tool_candidates(
    tool: ToolId,
    fallback_name: &str,
    args: &[&str],
    custom: &altair_core::ToolCustomPaths,
    env: &HashMap<String, String>,
) -> Option<(String, Option<PathBuf>)> {
    let fresh_path = env.get("PATH").map(String::as_str);
    let candidates = resolve_tool_candidates(tool, custom, env);
    for cand in &candidates {
        if let Some(found) = probe_single_candidate(cand, args, fresh_path).await {
            return Some(found);
        }
    }
    // Final fallback: bare command name (honoring refreshed Registry PATH)
    let fallback_path = std::path::Path::new(fallback_name);
    if let Some((out, _)) = probe_single_candidate(fallback_path, args, fresh_path).await {
        return Some((out, candidates.into_iter().next()));
    }
    None
}

/// Checks system availability and versions for WinGet, PowerShell 7, Scoop, Chocolatey, and Git
/// concurrently using custom overrides, refreshed Windows Registry `PATH`, and canonical paths.
pub async fn check_package_manager_dependencies() -> Vec<PackageManagerStatus> {
    let custom = get_tool_custom_paths();
    let env = tokio::task::spawn_blocking(read_fresh_windows_env)
        .await
        .unwrap_or_default();

    let winget_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Winget, "winget", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Winget, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Winget,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed and ready.".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Winget,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Missing! Click Install or Browse to locate winget.exe.".to_string(),
            }
        }
    };

    let scoop_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Scoop, "scoop.cmd", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Scoop, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Scoop,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (portable user-space apps).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Scoop,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — install or Browse to scoop.ps1 / scoop.cmd.".to_string(),
            }
        }
    };

    let choco_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Chocolatey, "choco", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Chocolatey, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Chocolatey,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (system-level Chocolatey packages).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Chocolatey,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — install or Browse to locate choco.exe.".to_string(),
            }
        }
    };

    let git_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Git, "git", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Git, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Git,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (supports Scoop buckets & Git tools).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Git,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — recommended if you use Scoop buckets.".to_string(),
            }
        }
    };

    let pwsh_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::PowerShell7, "pwsh", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::PowerShell7, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::PowerShell7,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (preferred over legacy Windows PowerShell 5.1).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::PowerShell7,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — using built-in Windows PowerShell 5.1 fallback.".to_string(),
            }
        }
    };

    let winps_fut = async {
        let mut candidates = Vec::new();
        if let Some(win_dir) = env.get("WINDIR").or_else(|| env.get("SYSTEMROOT")) {
            candidates.push(
                PathBuf::from(win_dir)
                    .join("System32")
                    .join("WindowsPowerShell")
                    .join("v1.0")
                    .join("powershell.exe"),
            );
        }
        candidates.push(PathBuf::from(
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
        ));
        candidates.push(PathBuf::from("powershell.exe"));

        let fresh_path = env.get("PATH").map(String::as_str);
        let ps_args = [
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$PSVersionTable.PSVersion.ToString()",
        ];
        for cand in candidates {
            if let Some((out, path)) = probe_single_candidate(&cand, &ps_args, fresh_path).await {
                let version = parse_pm_version_output(PackageManagerKind::WindowsPowerShell, &out);
                return PackageManagerStatus {
                    kind: PackageManagerKind::WindowsPowerShell,
                    installed: true,
                    version,
                    available_version: None,
                    exe_path: path,
                    note: "Built-in OS fallback runtime.".to_string(),
                };
            }
        }
        PackageManagerStatus {
            kind: PackageManagerKind::WindowsPowerShell,
            installed: false,
            version: None,
            available_version: None,
            exe_path: None,
            note: "Windows PowerShell (powershell.exe) not found on PATH.".to_string(),
        }
    };

    let node_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Node, "node", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Node, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Node,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (enables global npm tool management).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Node,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — required only if you enable npm global tools.".to_string(),
            }
        }
    };

    let pipx_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Pipx, "pipx", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Pipx, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Pipx,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (isolated global Python CLI tools).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Pipx,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — required only if you enable pipx tools.".to_string(),
            }
        }
    };

    let uv_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Uv, "uv", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Uv, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Uv,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (global `uv tool` Python CLI management).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Uv,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — required only if you enable uv tools.".to_string(),
            }
        }
    };

    let dotnet_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::DotNet, "dotnet", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::DotNet, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::DotNet,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (enables `.NET` global CLI tools).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::DotNet,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — required only if you enable .NET global tools.".to_string(),
            }
        }
    };

    let cargo_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Cargo, "cargo", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Cargo, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Cargo,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (enables global Rust Cargo crates & crates.io updates)."
                    .to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Cargo,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — click Install to set up Rustup & Cargo.".to_string(),
            }
        }
    };

    let bun_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Bun, "bun", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Bun, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Bun,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (enables global `bun add -g` CLI tools).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Bun,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — click Install to set up Bun.".to_string(),
            }
        }
    };

    let pip_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Pip, "pip", &["--version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Pip, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Pip,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (Advanced opt-in global Python pip; prefer pipx/uv for CLI isolation).".to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Pip,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — requires Python + pip.".to_string(),
            }
        }
    };

    let vcpkg_fut = async {
        if let Some((out, path)) =
            probe_tool_candidates(ToolId::Vcpkg, "vcpkg", &["version"], &custom, &env).await
        {
            let version = parse_pm_version_output(PackageManagerKind::Vcpkg, &out);
            PackageManagerStatus {
                kind: PackageManagerKind::Vcpkg,
                installed: true,
                version,
                available_version: None,
                exe_path: path,
                note: "Installed (classic C/C++ library ports; set VCPKG_ROOT or custom path)."
                    .to_string(),
            }
        } else {
            PackageManagerStatus {
                kind: PackageManagerKind::Vcpkg,
                installed: false,
                version: None,
                available_version: None,
                exe_path: None,
                note: "Optional — install vcpkg or Browse to vcpkg.exe.".to_string(),
            }
        }
    };

    let (
        (mut w, mut pw, mut winps, mut s, mut c, mut g),
        (mut nd, mut px, mut uv, mut dn),
        (mut cg, mut bn, mut pp, mut vc),
    ) = tokio::join!(
        async {
            tokio::join!(
                winget_fut, pwsh_fut, winps_fut, scoop_fut, choco_fut, git_fut
            )
        },
        async { tokio::join!(node_fut, pipx_fut, uv_fut, dotnet_fut) },
        async { tokio::join!(cargo_fut, bun_fut, pip_fut, vcpkg_fut) }
    );
    if winps.installed {
        winps.note = if pw.installed {
            "Standby fallback ready (PowerShell 7 is currently preferred).".to_string()
        } else {
            "Active fallback runtime — currently used because PowerShell 7 is not installed."
                .to_string()
        };
    }
    populate_dependency_updates(&mut [
        &mut w, &mut pw, &mut winps, &mut s, &mut c, &mut g, &mut nd, &mut px, &mut uv, &mut dn,
        &mut cg, &mut bn, &mut pp, &mut vc,
    ])
    .await;
    vec![w, pw, winps, s, c, g, nd, px, uv, dn, cg, bn, pp, vc]
}

fn parse_tool_version_key(raw: &str) -> Option<(Vec<u64>, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("unknown") {
        return None;
    }
    let (core, win_patch) = match trimmed.split_once(".windows.") {
        Some((head, tail)) => (head, tail.trim().parse::<u64>().unwrap_or(0)),
        None => (trimmed, 0),
    };
    let clean_core = core.split(['-', '+', ' ']).next().unwrap_or(core);
    let mut nums = Vec::new();
    for seg in clean_core.split('.') {
        nums.push(seg.parse::<u64>().ok()?);
    }
    if nums.is_empty() {
        return None;
    }
    Some((nums, win_patch))
}

/// Returns `true` strictly when `candidate` parses cleanly as a newer version than `installed`.
pub fn is_newer_tool_version(installed: &str, candidate: &str) -> bool {
    let Some((inst_nums, inst_win)) = parse_tool_version_key(installed) else {
        return false;
    };
    let Some((cand_nums, cand_win)) = parse_tool_version_key(candidate) else {
        return false;
    };
    let max_len = inst_nums.len().max(cand_nums.len());
    for i in 0..max_len {
        let a = *inst_nums.get(i).unwrap_or(&0);
        let b = *cand_nums.get(i).unwrap_or(&0);
        if b != a {
            return b > a;
        }
    }
    cand_win > inst_win
}

async fn fetch_scoop_latest_tag() -> Option<String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .user_agent("AltairAppStore/DepsCheck")
        .build()
        .ok()?;
    let resp = client
        .get("https://github.com/ScoopInstaller/Scoop/releases/latest")
        .send()
        .await
        .ok()?;
    let url = resp.url().as_str();
    let tag = url
        .rsplit('/')
        .next()?
        .trim()
        .trim_start_matches(['v', 'V']);
    (!tag.is_empty() && tag.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .then(|| tag.to_string())
}

async fn populate_dependency_updates(statuses: &mut [&mut PackageManagerStatus]) {
    use crate::provider::PackageProvider as _;

    let winget_installed = statuses
        .iter()
        .any(|d| d.kind == PackageManagerKind::Winget && d.installed);
    let choco_installed = statuses
        .iter()
        .any(|d| d.kind == PackageManagerKind::Chocolatey && d.installed);
    let scoop_installed = statuses
        .iter()
        .any(|d| d.kind == PackageManagerKind::Scoop && d.installed);
    let is_online = crate::guards::detect_internet_connectivity().is_online();

    let wg_fut = async {
        if winget_installed && is_online {
            crate::winget::WingetProvider::new()
                .list_updates()
                .await
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    };
    let choco_fut = async {
        if choco_installed && is_online {
            crate::choco::ChocoProvider::new()
                .list_updates()
                .await
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    };
    let scoop_pkgs_fut = async {
        if scoop_installed {
            crate::scoop::ScoopProvider::new()
                .list_updates()
                .await
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    };
    let scoop_core_fut = async {
        if scoop_installed && is_online {
            fetch_scoop_latest_tag().await
        } else {
            None
        }
    };

    let (wg_updates, choco_updates, scoop_updates, scoop_latest) =
        tokio::join!(wg_fut, choco_fut, scoop_pkgs_fut, scoop_core_fut);

    for st in statuses.iter_mut() {
        if !st.installed {
            continue;
        }
        let installed_ver = st.version.as_deref().unwrap_or("");
        let candidate: Option<String> = match st.kind {
            PackageManagerKind::Winget => wg_updates
                .iter()
                .find(|u| u.package_id.eq_ignore_ascii_case("Microsoft.AppInstaller"))
                .map(|u| u.available_version.clone()),
            PackageManagerKind::PowerShell7 => wg_updates
                .iter()
                .find(|u| u.package_id.eq_ignore_ascii_case("Microsoft.PowerShell"))
                .or_else(|| {
                    scoop_updates
                        .iter()
                        .find(|u| u.package_id.eq_ignore_ascii_case("pwsh"))
                })
                .map(|u| u.available_version.clone()),
            PackageManagerKind::WindowsPowerShell => None,
            PackageManagerKind::Scoop => scoop_latest.clone(),
            PackageManagerKind::Chocolatey => wg_updates
                .iter()
                .find(|u| u.package_id.eq_ignore_ascii_case("Chocolatey.Chocolatey"))
                .or_else(|| {
                    choco_updates
                        .iter()
                        .find(|u| u.package_id.eq_ignore_ascii_case("chocolatey"))
                })
                .map(|u| u.available_version.clone()),
            PackageManagerKind::Git => wg_updates
                .iter()
                .find(|u| u.package_id.eq_ignore_ascii_case("Git.Git"))
                .or_else(|| {
                    scoop_updates
                        .iter()
                        .find(|u| u.package_id.eq_ignore_ascii_case("git"))
                })
                .map(|u| u.available_version.clone()),
            PackageManagerKind::Node
            | PackageManagerKind::Pipx
            | PackageManagerKind::Uv
            | PackageManagerKind::DotNet
            | PackageManagerKind::Cargo
            | PackageManagerKind::Bun
            | PackageManagerKind::Pip
            | PackageManagerKind::Vcpkg => None,
        };

        if let Some(avail) = candidate {
            let clean_avail = avail.trim().trim_start_matches(['v', 'V']).to_string();
            if is_newer_tool_version(installed_ver, &clean_avail) {
                st.available_version = Some(clean_avail);
            }
        }
    }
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

async fn run_winget_quiet(verb: &str, package_id: &str) -> Result<String> {
    let wg_exe = resolve_winget_program();
    run_quiet_command(
        &wg_exe,
        &[
            verb,
            "--id",
            package_id,
            "--exact",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
    )
    .await
}

async fn run_scoop_quiet(args: &[&str]) -> Result<String> {
    let cmd_kind = tokio::task::spawn_blocking(|| crate::ScoopProvider::resolve_command(true))
        .await
        .unwrap_or_else(|_| crate::scoop::ScoopCommand::ShimCmd(PathBuf::from("scoop")));
    match cmd_kind {
        crate::scoop::ScoopCommand::PowerShellScript { ps_exe, script } => {
            let script_str = script.to_string_lossy().into_owned();
            let mut full_args = vec![
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                script_str.as_str(),
            ];
            full_args.extend_from_slice(args);
            run_quiet_command(&ps_exe, &full_args).await
        }
        crate::scoop::ScoopCommand::ShimCmd(shim) => {
            let exe = shim.to_string_lossy().into_owned();
            if exe.to_ascii_lowercase().ends_with(".cmd")
                || exe.to_ascii_lowercase().ends_with(".bat")
                || exe.eq_ignore_ascii_case("scoop")
            {
                let mut full_args = vec!["/C", exe.as_str()];
                full_args.extend_from_slice(args);
                run_quiet_command("cmd", &full_args).await
            } else {
                run_quiet_command(&exe, args).await
            }
        }
    }
}

async fn install_winget_msixbundle(http: &reqwest::Client) -> Result<String> {
    use std::io::Write as _;

    const MAX_MSIX_BYTES: u64 = 250 * 1024 * 1024;
    let mut resp = http
        .get("https://aka.ms/getwinget")
        .send()
        .await
        .context("Download Microsoft App Installer (aka.ms/getwinget)")?
        .error_for_status()
        .context("Microsoft App Installer download returned error status")?;
    let final_host = resp
        .url()
        .host_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let trusted_host = resp.url().scheme() == "https"
        && (final_host == "github.com"
            || final_host.ends_with(".githubusercontent.com")
            || final_host.ends_with(".microsoft.com")
            || final_host.ends_with(".windowsupdate.com")
            || final_host == "aka.ms");
    if !trusted_host {
        anyhow::bail!(
            "Refusing App Installer download from untrusted final URL: {}",
            resp.url()
        );
    }

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!(
        "Altair_AppInstaller_{}_{nonce}.msixbundle",
        std::process::id()
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .context("Could not create temporary file for App Installer download")?;
    let mut total = 0u64;
    while let Some(chunk) = resp.chunk().await? {
        total = total.saturating_add(chunk.len() as u64);
        if total > MAX_MSIX_BYTES {
            drop(file);
            let _ = std::fs::remove_file(&tmp);
            anyhow::bail!("Microsoft App Installer download exceeded 250 MiB limit");
        }
        file.write_all(&chunk)?;
    }
    file.flush()?;
    drop(file);

    let ps_exe = crate::powershell::resolve_powershell_exe(true);
    let mut cmd = tokio::process::Command::new(&ps_exe);
    cmd.env("ALTAIR_MSIX_PATH", &tmp)
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "Add-AppxPackage -Path $env:ALTAIR_MSIX_PATH -ForceApplicationShutdown",
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        cmd.creation_flags(crate::process::CREATE_NO_WINDOW);
    }
    let out = cmd.output().await;
    let _ = tokio::fs::remove_file(&tmp).await;
    match out {
        Ok(o) if o.status.success() => {
            Ok("Installed/Updated Microsoft App Installer (WinGet).".to_string())
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            Err(anyhow!("Add-AppxPackage failed: {}", err.trim()))
        }
        Err(e) => Err(e.into()),
    }
}

/// Installs or updates a system package manager dependency (`WinGet`, `Scoop`, `Chocolatey`, `Git`).
pub async fn install_or_update_package_manager(
    kind: PackageManagerKind,
    is_update: bool,
    http: &reqwest::Client,
) -> Result<String> {
    match kind {
        PackageManagerKind::WindowsPowerShell => {
            Ok("Windows PowerShell 5.1 is OS-managed via Windows Update.".to_string())
        }
        PackageManagerKind::Winget => {
            if is_update
                && run_winget_quiet("upgrade", "Microsoft.AppInstaller")
                    .await
                    .is_ok()
            {
                return Ok("Updated Microsoft App Installer (WinGet).".to_string());
            }
            install_winget_msixbundle(http).await
        }
        PackageManagerKind::Scoop => {
            if is_update {
                run_scoop_quiet(&["update"]).await?;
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
            if run_winget_quiet(verb, "Microsoft.PowerShell").await.is_ok() {
                return Ok(format!(
                    "{} PowerShell 7 via WinGet.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_scoop_quiet(&[scoop_verb, "pwsh"]).await?;
            Ok(format!(
                "{} PowerShell 7 via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
        PackageManagerKind::Chocolatey => {
            if is_update
                && let Some(choco_exe) = crate::tool_paths::resolve_elevated_choco_program()
            {
                let choco_str = choco_exe.to_string_lossy().into_owned();
                if is_running_elevated() {
                    run_quiet_command(&choco_str, &["upgrade", "chocolatey", "-y"]).await?;
                    return Ok("Updated Chocolatey successfully.".to_string());
                }
                let spec = ElevatedCommandSpec {
                    display_cmd: "choco upgrade chocolatey -y".to_string(),
                    program: choco_str,
                    args: vec![
                        "upgrade".to_string(),
                        "chocolatey".to_string(),
                        "-y".to_string(),
                    ],
                    machine_fallback_args: None,
                    follow_up_args: None,
                    note: None,
                    skip_desktop_shortcut: false,
                    skip_start_menu_shortcuts: false,
                };
                let (tx, mut rx) = mpsc::unbounded_channel();
                run_elevated_batch(vec![spec], true, tx).await;
                while let Some(ev) = rx.recv().await {
                    if let ElevatedBatchEvent::Finished { result, .. } = ev {
                        result?;
                        return Ok("Updated Chocolatey with Administrator privileges.".to_string());
                    }
                }
                return Err(anyhow!(
                    "Elevated Chocolatey update did not report completion"
                ));
            }

            let ps_exe = crate::powershell::resolve_powershell_exe(true);
            let ps_script = "Set-ExecutionPolicy Bypass -Scope Process -Force; [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor 3072; iex ((New-Object System.Net.WebClient).DownloadString('https://community.chocolatey.org/install.ps1'))".to_string();
            let ps_args = [
                "-NoProfile".to_string(),
                "-ExecutionPolicy".to_string(),
                "Bypass".to_string(),
                "-Command".to_string(),
                ps_script,
            ];
            if is_running_elevated() {
                let arg_refs: Vec<&str> = ps_args.iter().map(String::as_str).collect();
                run_quiet_command(&ps_exe, &arg_refs).await?;
                return Ok("Installed Chocolatey successfully.".to_string());
            }

            let code = crate::elevated::run_elevated_executable(
                std::path::Path::new(&ps_exe),
                &ps_args,
                false,
            )
            .await?;
            if code == 0 {
                Ok("Installed Chocolatey with Administrator privileges.".to_string())
            } else {
                Err(anyhow!(
                    "Elevated Chocolatey installer exited with code {code}"
                ))
            }
        }
        PackageManagerKind::Git => {
            let verb = if is_update { "upgrade" } else { "install" };
            if run_winget_quiet(verb, "Git.Git").await.is_ok() {
                return Ok(format!(
                    "{} Git for Windows via WinGet.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_scoop_quiet(&[scoop_verb, "git"]).await?;
            Ok(format!(
                "{} Git via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
        PackageManagerKind::Node => {
            let verb = if is_update { "upgrade" } else { "install" };
            if run_winget_quiet(verb, "OpenJS.NodeJS.LTS").await.is_ok() {
                return Ok(format!(
                    "{} Node.js LTS via WinGet.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_scoop_quiet(&[scoop_verb, "nodejs-lts"]).await?;
            Ok(format!(
                "{} Node.js LTS via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
        PackageManagerKind::Uv => {
            let verb = if is_update { "upgrade" } else { "install" };
            if run_winget_quiet(verb, "astral-sh.uv").await.is_ok() {
                return Ok(format!(
                    "{} uv via WinGet.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_scoop_quiet(&[scoop_verb, "uv"]).await?;
            Ok(format!(
                "{} uv via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
        PackageManagerKind::DotNet => {
            let verb = if is_update { "upgrade" } else { "install" };
            for id in ["Microsoft.DotNet.SDK.9", "Microsoft.DotNet.SDK.8"] {
                if run_winget_quiet(verb, id).await.is_ok() {
                    return Ok(format!(
                        "{} .NET SDK via WinGet ({id}).",
                        if is_update { "Updated" } else { "Installed" }
                    ));
                }
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_scoop_quiet(&[scoop_verb, "dotnet-sdk"]).await?;
            Ok(format!(
                "{} .NET SDK via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
        PackageManagerKind::Pipx => {
            let scoop_verb = if is_update { "update" } else { "install" };
            if run_scoop_quiet(&[scoop_verb, "pipx"]).await.is_ok() {
                return Ok(format!(
                    "{} pipx via Scoop.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let pip_args: &[&str] = if is_update {
                &["-m", "pip", "install", "--user", "--upgrade", "pipx"]
            } else {
                &["-m", "pip", "install", "--user", "pipx"]
            };
            for py in ["py", "python", "python3"] {
                if run_quiet_command(py, pip_args).await.is_ok() {
                    let _ = run_quiet_command(py, &["-m", "pipx", "ensurepath"]).await;
                    return Ok(format!(
                        "{} pipx via {py} (`pip install --user`).",
                        if is_update { "Updated" } else { "Installed" }
                    ));
                }
            }
            if let Some(uv_exe) = tokio::task::spawn_blocking(|| {
                let custom = get_tool_custom_paths();
                let env = read_fresh_windows_env();
                resolve_tool_candidates(ToolId::Uv, &custom, &env)
                    .into_iter()
                    .next()
            })
            .await
            .ok()
            .flatten()
            {
                let uv_str = uv_exe.to_string_lossy().into_owned();
                let uv_args: &[&str] = if is_update {
                    &["tool", "upgrade", "pipx"]
                } else {
                    &["tool", "install", "pipx"]
                };
                if run_quiet_command(&uv_str, uv_args).await.is_ok() {
                    return Ok(format!(
                        "{} pipx via uv.",
                        if is_update { "Updated" } else { "Installed" }
                    ));
                }
            }
            Err(anyhow!(
                "Could not install pipx automatically (tried Scoop, Python pip, and uv). Install Python or Scoop first."
            ))
        }
        PackageManagerKind::Cargo => {
            let verb = if is_update { "upgrade" } else { "install" };
            if run_winget_quiet(verb, "Rustlang.Rustup").await.is_ok() {
                return Ok(format!(
                    "{} Rustup & Cargo via WinGet.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_scoop_quiet(&[scoop_verb, "rustup"]).await?;
            Ok(format!(
                "{} Rustup & Cargo via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
        PackageManagerKind::Bun => {
            let verb = if is_update { "upgrade" } else { "install" };
            if run_winget_quiet(verb, "Oven-sh.Bun").await.is_ok() {
                return Ok(format!(
                    "{} Bun via WinGet.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_scoop_quiet(&[scoop_verb, "bun"]).await?;
            Ok(format!(
                "{} Bun via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
        PackageManagerKind::Pip => {
            let verb = if is_update { "upgrade" } else { "install" };
            if run_winget_quiet(verb, "Python.Python.3.12").await.is_ok() {
                return Ok(format!(
                    "{} Python & pip via WinGet.",
                    if is_update { "Updated" } else { "Installed" }
                ));
            }
            let scoop_verb = if is_update { "update" } else { "install" };
            run_scoop_quiet(&[scoop_verb, "python"]).await?;
            Ok(format!(
                "{} Python & pip via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
        PackageManagerKind::Vcpkg => {
            let scoop_verb = if is_update { "update" } else { "install" };
            run_scoop_quiet(&[scoop_verb, "vcpkg"]).await?;
            Ok(format!(
                "{} vcpkg via Scoop.",
                if is_update { "Updated" } else { "Installed" }
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PackageManagerKind, is_newer_tool_version, parse_pm_version_output};

    #[test]
    fn compares_dependency_versions_without_false_positives() {
        assert!(!is_newer_tool_version("1.30.320", "1.30.320"));
        assert!(!is_newer_tool_version("1.30.320", "Unknown"));
        assert!(is_newer_tool_version("1.30.320", "1.31.0"));
        assert!(is_newer_tool_version("0.6.0", "0.6.1"));
        assert!(!is_newer_tool_version("0.6.0", "v0.6.0"));
        assert!(is_newer_tool_version(
            "2.56.1.windows.2",
            "2.56.1.windows.3"
        ));
        assert!(is_newer_tool_version(
            "2.56.1.windows.2",
            "2.57.0.windows.1"
        ));
        assert!(!is_newer_tool_version(
            "2.56.1.windows.2",
            "2.56.1.windows.2"
        ));
    }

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
        assert_eq!(
            parse_pm_version_output(PackageManagerKind::WindowsPowerShell, "5.1.26100.2161")
                .as_deref(),
            Some("5.1.26100.2161")
        );
    }
}
