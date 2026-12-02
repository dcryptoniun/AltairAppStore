use crate::provider::{InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent};
use altair_core::{InstalledApp, PackageSourceKind, TargetArch};
use anyhow::{Context, Result, anyhow};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A live search hit returned by `winget search`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WingetSearchHit {
    pub id: String,
    pub name: String,
    pub version: String,
    pub match_hint: String,
    pub source: String,
}

/// WinGet CLI package manager provider.
#[derive(Debug, Default, Clone)]
pub struct WingetProvider;

impl WingetProvider {
    pub fn new() -> Self {
        Self
    }

    /// Queries the live WinGet catalog via `winget search`.
    pub async fn search_packages(&self, query: &str, limit: usize) -> Result<Vec<WingetSearchHit>> {
        let trimmed = query.trim();
        if trimmed.len() < 2 {
            return Ok(Vec::new());
        }
        let mut cmd = Command::new("winget");
        cmd.args([
            "search",
            "--query",
            trimmed,
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd
            .output()
            .await
            .context("Failed to execute winget search")?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() {
            if stdout.contains("No package found") {
                return Ok(Vec::new());
            }
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stdout.trim().is_empty() {
                return Err(anyhow!(
                    "winget search exited with {}: {}",
                    output.status,
                    stderr
                ));
            }
        }
        let mut hits = parse_winget_search_table(&stdout);
        hits.truncate(limit);
        Ok(hits)
    }

    /// Queries available versions for a WinGet package via `winget show --id <id> --versions`.
    pub async fn list_versions(&self, package_id: &str) -> Result<Vec<String>> {
        let output = Self::run_capture(&[
            "show",
            "--id",
            package_id,
            "--exact",
            "--versions",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .await?;
        Ok(parse_winget_versions_table(&output))
    }

    /// Fetches package metadata / release notes summary via `winget show --id <id>`.
    pub async fn fetch_show_info(&self, package_id: &str) -> Result<String> {
        Self::run_capture(&[
            "show",
            "--id",
            package_id,
            "--exact",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .await
    }

    async fn run_capture(args: &[&str]) -> Result<String> {
        let mut cmd = Command::new("winget");
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd.output().await.context("Failed to execute winget")?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() && stdout.trim().is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("winget exited with {}: {}", output.status, stderr));
        }
        Ok(stdout)
    }

    async fn run_streaming(args: Vec<String>, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let _ = tx
            .send(ProgressEvent::LogLine(format!(
                "> winget {}",
                args.join(" ")
            )))
            .await;

        let mut cmd = Command::new("winget");
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().context("Failed to spawn winget process")?;
        let stdout = child.stdout.take().context("Missing stdout")?;
        let stderr = child.stderr.take().context("Missing stderr")?;

        let tx_out = tx.clone();
        let out_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            let mut prev_sample: Option<(f32, std::time::Instant)> = None;
            while let Ok(Some(line)) = reader.next_line().await {
                for segment in line.split('\r') {
                    let clean = segment.trim();
                    if clean.is_empty() || is_spinner_noise(clean) {
                        continue;
                    }
                    let lower = clean.to_ascii_lowercase();
                    if lower.contains("downloading") || lower.contains("found ") {
                        let _ = tx_out
                            .send(ProgressEvent::Status("Downloading...".to_string()))
                            .await;
                    } else if lower.contains("starting package install")
                        || lower.contains("installing")
                        || lower.contains("extracting")
                    {
                        let _ = tx_out
                            .send(ProgressEvent::Status("Installing...".to_string()))
                            .await;
                    } else if lower.contains("starting package uninstall")
                        || lower.contains("uninstalling")
                    {
                        let _ = tx_out
                            .send(ProgressEvent::Status("Uninstalling...".to_string()))
                            .await;
                    }

                    let speed_mbps = if let Some(cur_mb) = extract_mb_downloaded(clean) {
                        let now = std::time::Instant::now();
                        let computed = prev_sample.and_then(|(last_mb, last_t)| {
                            let dt = now.duration_since(last_t).as_secs_f32();
                            if dt >= 0.15 && cur_mb > last_mb {
                                Some((cur_mb - last_mb) / dt)
                            } else {
                                None
                            }
                        });
                        if prev_sample.is_none_or(|(last_mb, _)| cur_mb >= last_mb) {
                            prev_sample = Some((cur_mb, now));
                        }
                        computed
                    } else {
                        None
                    };

                    if let Some(pct) = extract_percentage(clean).or_else(|| extract_mb_ratio(clean))
                    {
                        let _ = tx_out
                            .send(ProgressEvent::Progress {
                                percent: pct,
                                speed_mbps,
                            })
                            .await;
                    }
                    let _ = tx_out.send(ProgressEvent::LogLine(clean.to_string())).await;
                }
            }
        });

        let tx_err = tx.clone();
        let err_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let clean = line.trim();
                if !clean.is_empty() {
                    let _ = tx_err
                        .send(ProgressEvent::LogLine(format!("[stderr] {clean}")))
                        .await;
                }
            }
        });

        let status = child.wait().await?;
        let _ = out_task.await;
        let _ = err_task.await;

        if !status.success() {
            return Err(anyhow!("winget exited with status {status}"));
        }
        let _ = tx
            .send(ProgressEvent::Progress {
                percent: 100.0,
                speed_mbps: None,
            })
            .await;
        Ok(())
    }
}

impl PackageProvider for WingetProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Winget
    }

    async fn is_available(&self) -> bool {
        Self::run_capture(&["--version"]).await.is_ok()
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let output = Self::run_capture(&[
            "list",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .await?;
        Ok(parse_winget_list_table(&output))
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let output = Self::run_capture(&[
            "upgrade",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .await?;
        Ok(parse_winget_upgrade_table(&output))
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let mut args = vec![
            "install".into(),
            "--id".into(),
            req.package_id.clone(),
            "--exact".into(),
            "--accept-package-agreements".into(),
            "--accept-source-agreements".into(),
            "--disable-interactivity".into(),
            "--scope".into(),
            req.scope.as_winget_arg().into(),
        ];
        args.push(if req.interactive {
            "--interactive".into()
        } else {
            "--silent".into()
        });
        if let Some(ver) = &req.version {
            args.push("--version".into());
            args.push(ver.clone());
        }
        match req.arch {
            TargetArch::X64 => {
                args.push("--architecture".into());
                args.push("x64".into());
            }
            TargetArch::Arm64 => {
                args.push("--architecture".into());
                args.push("arm64".into());
            }
            TargetArch::X86 => {
                args.push("--architecture".into());
                args.push("x86".into());
            }
            TargetArch::Auto => {}
        }
        if let Some(loc) = &req.custom_location
            && !loc.trim().is_empty()
        {
            args.push("--location".into());
            args.push(loc.clone());
        }
        if let Some(extra) = &req.custom_args
            && !extra.trim().is_empty()
        {
            args.push("--override".into());
            args.push(extra.clone());
        }
        Self::run_streaming(args, tx).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let args = vec![
            "upgrade".into(),
            "--id".into(),
            package_id.to_string(),
            "--exact".into(),
            "--silent".into(),
            "--accept-package-agreements".into(),
            "--accept-source-agreements".into(),
            "--disable-interactivity".into(),
        ];
        Self::run_streaming(args, tx).await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let args = vec![
            "uninstall".into(),
            "--id".into(),
            package_id.to_string(),
            "--exact".into(),
            "--silent".into(),
            "--disable-interactivity".into(),
        ];
        Self::run_streaming(args, tx).await
    }
}

/// Parses `winget list` fixed-width ASCII table output into `InstalledApp` records.
pub fn parse_winget_list_table(output: &str) -> Vec<InstalledApp> {
    let rows = parse_fixed_width_table(output);
    let mut apps = Vec::with_capacity(rows.len());
    for row in rows {
        let id = row.id.trim().to_string();
        if id.is_empty() {
            continue;
        }
        let source = if row.source.eq_ignore_ascii_case("winget") || !id.contains('\\') {
            PackageSourceKind::Winget
        } else {
            PackageSourceKind::Unknown
        };
        let winget_id = if source == PackageSourceKind::Winget && id.contains('.') {
            Some(id.clone())
        } else {
            None
        };
        let publisher = id.split('.').next().unwrap_or("").to_string();

        apps.push(InstalledApp {
            id,
            name: row.name,
            publisher,
            installed_version: row.version,
            available_version: if row.available.is_empty() {
                None
            } else {
                Some(row.available)
            },
            source,
            winget_id,
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        });
    }
    apps
}

/// Parses `winget upgrade` fixed-width ASCII table output into `PackageUpdateInfo` items.
pub fn parse_winget_upgrade_table(output: &str) -> Vec<PackageUpdateInfo> {
    parse_fixed_width_table(output)
        .into_iter()
        .filter(|r| !r.id.is_empty() && !r.available.is_empty())
        .map(|r| PackageUpdateInfo {
            package_id: r.id,
            name: r.name,
            current_version: r.version,
            available_version: r.available,
            source: PackageSourceKind::Winget,
        })
        .collect()
}

/// Parses `winget search` output into `WingetSearchHit` items, prioritizing `winget` source.
pub fn parse_winget_search_table(output: &str) -> Vec<WingetSearchHit> {
    let mut hits: Vec<WingetSearchHit> = parse_fixed_width_table(output)
        .into_iter()
        .filter(|r| !r.id.is_empty())
        .map(|r| WingetSearchHit {
            id: r.id,
            name: r.name,
            version: r.version,
            match_hint: r.available,
            source: if r.source.is_empty() {
                "winget".to_string()
            } else {
                r.source
            },
        })
        .collect();
    hits.sort_by_key(|h| {
        if h.source.eq_ignore_ascii_case("winget") {
            0
        } else {
            1
        }
    });
    hits
}

struct ParsedRow {
    name: String,
    id: String,
    version: String,
    available: String,
    source: String,
}

fn parse_fixed_width_table(output: &str) -> Vec<ParsedRow> {
    let lines: Vec<String> = output
        .lines()
        .map(|l| {
            // WinGet prefixes spinner updates with \r on the header line
            l.rsplit('\r').next().unwrap_or(l).to_string()
        })
        .collect();

    let mut sep_idx = None;
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.len() >= 10 && trimmed.chars().all(|c| c == '-') {
            sep_idx = Some(idx);
            break;
        }
    }

    let Some(sep_idx) = sep_idx else {
        return Vec::new();
    };
    if sep_idx == 0 {
        return Vec::new();
    }

    let header = &lines[sep_idx - 1];
    let Some(id_col) = header.find("Id") else {
        return Vec::new();
    };
    let Some(ver_col) = header.find("Version") else {
        return Vec::new();
    };
    let avail_col = header.find("Available").or_else(|| {
        header
            .match_indices("Match")
            .map(|(i, _)| i)
            .find(|&i| i == 0 || header.as_bytes()[i - 1] == b' ')
    });
    let source_col = header.find("Source");

    let mut results = Vec::new();
    for line in &lines[sep_idx + 1..] {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.ends_with("upgrades available.")
            || trimmed.ends_with("upgrade available.")
            || trimmed.starts_with("The following packages")
        {
            continue;
        }
        // Handle multi-byte Unicode names safely via char offsets
        let name = slice_cols(line, 0, id_col);
        let id = slice_cols(line, id_col, ver_col);
        let (version, available, source) = match (avail_col, source_col) {
            (Some(av), Some(src)) => (
                slice_cols(line, ver_col, av),
                slice_cols(line, av, src),
                slice_cols(line, src, usize::MAX),
            ),
            (Some(av), None) => (
                slice_cols(line, ver_col, av),
                slice_cols(line, av, usize::MAX),
                String::new(),
            ),
            (None, Some(src)) => (
                slice_cols(line, ver_col, src),
                String::new(),
                slice_cols(line, src, usize::MAX),
            ),
            (None, None) => (
                slice_cols(line, ver_col, usize::MAX),
                String::new(),
                String::new(),
            ),
        };
        if id.is_empty() && name.is_empty() {
            continue;
        }
        results.push(ParsedRow {
            name,
            id,
            version,
            available,
            source,
        });
    }
    results
}

fn slice_cols(line: &str, start_col: usize, end_col: usize) -> String {
    let chars: Vec<char> = line.chars().collect();
    if start_col >= chars.len() {
        return String::new();
    }
    let end = end_col.min(chars.len());
    if start_col >= end {
        return String::new();
    }
    chars[start_col..end]
        .iter()
        .collect::<String>()
        .trim()
        .to_string()
}

fn is_spinner_noise(line: &str) -> bool {
    matches!(line, "-" | "\\" | "|" | "/")
        || line
            .chars()
            .all(|c| matches!(c, '█' | '▒' | '░' | ' ' | '-'))
}

fn extract_percentage(line: &str) -> Option<f32> {
    let pct_pos = line.find('%')?;
    let prefix = &line[..pct_pos];
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse::<f32>().ok().map(|v| v.clamp(0.0, 100.0))
}

/// Estimates download percentage from WinGet lines like `12.4 MB / 42.5 MB`.
fn extract_mb_ratio(line: &str) -> Option<f32> {
    let slash_pos = line.find('/')?;
    let left = line[..slash_pos].trim();
    let right = line[slash_pos + 1..].trim();
    let cur = parse_size_mb(left)?;
    let total = parse_size_mb(right)?;
    if total <= 0.0 {
        return None;
    }
    Some(((cur / total) * 75.0).clamp(1.0, 75.0))
}

/// Extracts downloaded megabytes from WinGet progress lines like `12.4 MB / 42.5 MB`.
pub fn extract_mb_downloaded(line: &str) -> Option<f32> {
    let slash_pos = line.find('/')?;
    let left = line[..slash_pos].trim();
    parse_size_mb(left)
}

/// Parses `winget show --id <id> --versions` output into ordered version strings.
pub fn parse_winget_versions_table(raw: &str) -> Vec<String> {
    let mut versions = Vec::new();
    let mut after_sep = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().all(|c| c == '-') && trimmed.len() >= 4 {
            after_sep = true;
            continue;
        }
        if after_sep {
            let ver = trimmed.split_whitespace().next().unwrap_or("");
            if !ver.is_empty() && !versions.contains(&ver.to_string()) {
                versions.push(ver.to_string());
            }
        }
    }
    versions
}

/// Executes an optional PowerShell hook command before or after package installation.
pub async fn run_install_hook(
    script: &str,
    app_name: &str,
    package_id: &str,
    phase: &str,
    tx: &mpsc::Sender<ProgressEvent>,
) -> Result<()> {
    let trimmed = script.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let _ = tx
        .send(ProgressEvent::LogLine(format!(
            "[hook:{phase}] > {trimmed}"
        )))
        .await;

    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", trimmed])
        .env("ALTAIR_APP_NAME", app_name)
        .env("ALTAIR_PACKAGE_ID", package_id)
        .env("ALTAIR_HOOK_PHASE", phase)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .await
        .context("Failed to execute install hook")?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let _ = tx
            .send(ProgressEvent::LogLine(format!("[hook:{phase}] {line}")))
            .await;
    }
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!(
            "{phase}-install hook exited with {}: {}",
            output.status,
            stderr.trim()
        ));
    }
    Ok(())
}

fn parse_size_mb(segment: &str) -> Option<f32> {
    let tokens: Vec<&str> = segment.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let val: f32 = tokens[tokens.len() - 2].parse().ok()?;
    let unit = tokens[tokens.len() - 1].to_ascii_lowercase();
    match unit.as_str() {
        "kb" | "kib" => Some(val / 1024.0),
        "mb" | "mib" => Some(val),
        "gb" | "gib" => Some(val * 1024.0),
        _ => None,
    }
}
