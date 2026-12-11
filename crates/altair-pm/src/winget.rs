use crate::process::{
    BoundedOutputTail, CREATE_NO_WINDOW, ChildJobGuard, MAX_CAPTURED_LOG_BYTES,
    validate_package_identifier,
};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use altair_core::{InstallScope, InstalledApp, PackageSourceKind, TargetArch};
use anyhow::{Context, Result, anyhow};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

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

    /// Builds exact `winget install` CLI arguments from `InstallRequest`.
    pub fn build_install_args(req: &InstallRequest) -> Vec<String> {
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
        args
    }

    /// Builds exact `winget upgrade` CLI arguments.
    pub fn build_upgrade_args(package_id: &str) -> Vec<String> {
        Self::build_upgrade_args_with_options(package_id, None, false, false)
    }

    /// Builds `winget upgrade` CLI arguments with auto-detected scope, optional `ALLUSERS=1`, or `--uninstall-previous`.
    pub fn build_upgrade_args_with_options(
        package_id: &str,
        scope: Option<InstallScope>,
        force_allusers: bool,
        uninstall_previous: bool,
    ) -> Vec<String> {
        let mut args = vec![
            "upgrade".into(),
            "--id".into(),
            package_id.to_string(),
            "--exact".into(),
            "--silent".into(),
            "--accept-package-agreements".into(),
            "--accept-source-agreements".into(),
            "--disable-interactivity".into(),
        ];
        if let Some(sc) = scope {
            args.push("--scope".into());
            args.push(sc.as_winget_arg().into());
        }
        if force_allusers {
            args.push("--custom".into());
            args.push("ALLUSERS=1".into());
        }
        if uninstall_previous {
            args.push("--uninstall-previous".into());
        }
        args
    }

    /// Builds exact `winget uninstall` CLI arguments.
    pub fn build_uninstall_args(package_id: &str) -> Vec<String> {
        vec![
            "uninstall".into(),
            "--id".into(),
            package_id.to_string(),
            "--exact".into(),
            "--silent".into(),
            "--disable-interactivity".into(),
        ]
    }

    /// Runs `winget upgrade` with detected scope, optional `ALLUSERS=1`, or `--uninstall-previous`.
    pub async fn upgrade_with_options(
        &self,
        package_id: &str,
        scope: Option<InstallScope>,
        force_allusers: bool,
        uninstall_previous: bool,
        tx: mpsc::Sender<ProgressEvent>,
    ) -> Result<()> {
        let id = validate_package_identifier(package_id, "package ID")?;
        Self::run_streaming(
            Self::build_upgrade_args_with_options(&id, scope, force_allusers, uninstall_previous),
            tx,
        )
        .await
    }

    /// Performs a two-step clean upgrade (`winget uninstall` then `winget install`), skipping leftover deletion so user settings are preserved.
    pub async fn clean_upgrade(
        &self,
        package_id: &str,
        scope: InstallScope,
        tx: mpsc::Sender<ProgressEvent>,
    ) -> Result<()> {
        let id = validate_package_identifier(package_id, "package ID")?;
        let _ = tx
            .send(ProgressEvent::LogLine(
                "[altair] Clean Upgrade (step 1/2): Removing older installer while preserving your %AppData% settings...".to_string(),
            ))
            .await;
        Self::run_streaming(Self::build_uninstall_args(&id), tx.clone()).await?;
        let _ = tx
            .send(ProgressEvent::LogLine(
                "[altair] Clean Upgrade (step 2/2): Installing latest release...".to_string(),
            ))
            .await;
        let req = InstallRequest {
            package_id: id,
            source: PackageSourceKind::Winget,
            scope,
            arch: TargetArch::Auto,
            interactive: false,
            custom_location: None,
            custom_args: None,
            version: None,
        };
        Self::run_streaming(Self::build_install_args(&req), tx).await
    }

    /// Queries the live WinGet catalog via `winget search`.
    pub async fn search_packages(&self, query: &str, limit: usize) -> Result<Vec<WingetSearchHit>> {
        let trimmed = query.trim();
        if trimmed.len() < 2 {
            return Ok(Vec::new());
        }
        let wg_exe = crate::tool_paths::resolve_winget_program();
        let mut cmd = Command::new(&wg_exe);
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
        let id = validate_package_identifier(package_id, "package ID")?;
        let output = Self::run_capture(&[
            "show",
            "--id",
            &id,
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
        self.fetch_show_info_version(package_id, None).await
    }

    /// Fetches package metadata via `winget show --id <id> --exact [--version <ver>]`.
    pub async fn fetch_show_info_version(
        &self,
        package_id: &str,
        version: Option<&str>,
    ) -> Result<String> {
        let id = validate_package_identifier(package_id, "package ID")?;
        if let Some(raw_ver) = version {
            let ver = validate_package_identifier(raw_ver, "version")?;
            return Self::run_capture(&[
                "show",
                "--id",
                &id,
                "--exact",
                "--version",
                &ver,
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
            .await;
        }
        Self::run_capture(&[
            "show",
            "--id",
            &id,
            "--exact",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .await
    }

    async fn run_capture(args: &[&str]) -> Result<String> {
        let wg_exe = crate::tool_paths::resolve_winget_program();
        let mut cmd = Command::new(&wg_exe);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = match cmd.output().await {
            Ok(out) => out,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(ProviderError::Unavailable("WinGet".into()).into());
            }
            Err(err) => return Err(err).context("Failed to execute winget"),
        };
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() && stdout.trim().is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ProviderError::CommandFailed {
                program: "winget".into(),
                code: output.status.code(),
                summary: format!(
                    "WinGet failed{}",
                    output
                        .status
                        .code()
                        .map(|c| format!(" (exit {c})"))
                        .unwrap_or_default()
                ),
                detail: stderr.into_owned(),
            }
            .into());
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

        let wg_exe = crate::tool_paths::resolve_winget_program();
        let mut cmd = Command::new(&wg_exe);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(ProviderError::Unavailable("WinGet".into()).into());
            }
            Err(err) => return Err(err).context("Failed to spawn winget process"),
        };
        let _job = ChildJobGuard::attach(&child);
        let stdout = child.stdout.take().context("Missing stdout")?;
        let stderr = child.stderr.take().context("Missing stderr")?;

        let tx_out = tx.clone();
        let out_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            let mut prev_sample: Option<(f32, std::time::Instant)> = None;
            let mut failure_hint: Option<String> = None;
            let mut installer_log: Option<String> = None;
            let mut tail = BoundedOutputTail::new(MAX_CAPTURED_LOG_BYTES / 2);
            while let Ok(n) = reader.read_until(b'\n', &mut buf).await {
                if n == 0 {
                    break;
                }
                let lossy = String::from_utf8_lossy(&buf);
                for segment in lossy.split('\r') {
                    let clean = segment.trim();
                    if clean.is_empty() || is_spinner_noise(clean) {
                        continue;
                    }
                    tail.push(clean.to_string());
                    if let Some(path) = extract_installer_log_path(clean) {
                        installer_log = Some(path.to_string());
                    }
                    if is_winget_failure_line(clean) {
                        failure_hint = Some(clean.to_string());
                    }
                    if let Some(status_label) = classify_winget_status(clean) {
                        let _ = tx_out
                            .send(ProgressEvent::Status(status_label.to_string()))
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
                            .send(ProgressEvent::bounded_progress(pct, speed_mbps))
                            .await;
                    }
                    let _ = tx_out.send(ProgressEvent::LogLine(clean.to_string())).await;
                }
                buf.clear();
            }
            (failure_hint, installer_log, tail)
        });

        let tx_err = tx.clone();
        let err_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut buf = Vec::new();
            let mut last_err: Option<String> = None;
            let mut tail = BoundedOutputTail::new(MAX_CAPTURED_LOG_BYTES / 2);
            while let Ok(n) = reader.read_until(b'\n', &mut buf).await {
                if n == 0 {
                    break;
                }
                let lossy = String::from_utf8_lossy(&buf);
                let clean = lossy.trim();
                if !clean.is_empty() {
                    last_err = Some(clean.to_string());
                    tail.push(clean.to_string());
                    let _ = tx_err
                        .send(ProgressEvent::LogLine(format!("[stderr] {clean}")))
                        .await;
                }
                buf.clear();
            }
            (last_err, tail)
        });

        let status = child.wait().await?;
        let (out_hint, installer_log, out_tail) = out_task
            .await
            .unwrap_or_else(|_| (None, None, BoundedOutputTail::new(1024)));
        let (err_hint, err_tail) = err_task
            .await
            .unwrap_or_else(|_| (None, BoundedOutputTail::new(1024)));

        if !status.success() {
            let msi_detail = installer_log.as_deref().and_then(read_msi_failure_detail);
            let summary = format_winget_error(status, out_hint, err_hint, msi_detail.as_deref());
            return Err(ProviderError::CommandFailed {
                program: "winget".into(),
                code: status.code(),
                summary,
                detail: format!("{}\n{}", out_tail.join(), err_tail.join()),
            }
            .into());
        }
        let _ = tx.send(ProgressEvent::bounded_progress(100.0, None)).await;
        Ok(())
    }

    /// Lists WinGet pins (`winget pin list`) so pinned apps stay synchronized.
    pub async fn list_pins(&self) -> Result<Vec<WingetPinEntry>> {
        let output = Self::run_capture(&[
            "pin",
            "list",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .await?;
        Ok(parse_winget_pin_table(&output))
    }

    /// Resets and updates WinGet sources to recover from corrupted `source2.msix` / `msstore` caches.
    pub async fn repair_sources(prefer_pwsh7: bool) -> Result<String> {
        use crate::elevated::{ElevatedBatchEvent, ElevatedCommandSpec, run_elevated_batch};
        let winget_exe = crate::tool_paths::resolve_winget_program();
        if crate::startup::is_running_elevated() {
            let _ = Self::run_capture(&["source", "reset", "--force"]).await?;
        } else {
            let spec = ElevatedCommandSpec {
                display_cmd: "winget source reset --force".to_string(),
                program: winget_exe,
                args: vec!["source".into(), "reset".into(), "--force".into()],
                machine_fallback_args: None,
                follow_up_args: Some(vec![
                    "source".into(),
                    "update".into(),
                    "--disable-interactivity".into(),
                ]),
                note: Some("[winget] Resetting and updating WinGet sources...".into()),
                skip_desktop_shortcut: false,
                skip_start_menu_shortcuts: false,
            };
            let (tx, mut rx) = mpsc::unbounded_channel();
            run_elevated_batch(vec![spec], prefer_pwsh7, tx).await;
            while let Some(ev) = rx.recv().await {
                if let ElevatedBatchEvent::Finished { result, .. } = ev {
                    result?;
                    return Ok("WinGet sources reset and updated.".to_string());
                }
            }
            anyhow::bail!("WinGet source repair exited unexpectedly.");
        }
        Self::run_capture(&["source", "update", "--disable-interactivity"]).await?;
        Ok("WinGet sources reset and updated.".to_string())
    }
}

impl PackageProvider for WingetProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Winget
    }

    fn requires_elevation(
        &self,
        _package_id: &str,
        scope: Option<altair_core::InstallScope>,
    ) -> bool {
        matches!(scope, Some(altair_core::InstallScope::Machine))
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
        let mut clean_req = req.clone();
        clean_req.package_id = validate_package_identifier(&req.package_id, "package ID")?;
        if let Some(ver) = &req.version {
            clean_req.version = Some(validate_package_identifier(ver, "version")?);
        }
        Self::run_streaming(Self::build_install_args(&clean_req), tx).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let id = validate_package_identifier(package_id, "package ID")?;
        Self::run_streaming(Self::build_upgrade_args(&id), tx).await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let id = validate_package_identifier(package_id, "package ID")?;
        Self::run_streaming(Self::build_uninstall_args(&id), tx).await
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
            install_scope: None,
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

/// Classifies a WinGet output line into a progress status label.
/// Checks `"uninstall"` tokens before `"install"` so `"uninstalling"` is never misclassified.
pub fn classify_winget_status(line: &str) -> Option<&'static str> {
    let lower = line.to_ascii_lowercase();
    if lower.contains("starting package uninstall") || lower.contains("uninstalling") {
        Some("Uninstalling...")
    } else if lower.contains("downloading") || lower.contains("found ") {
        Some("Downloading...")
    } else if lower.contains("starting package install")
        || lower.contains("installing")
        || lower.contains("extracting")
    {
        Some("Installing...")
    } else {
        None
    }
}

pub(crate) fn is_winget_failure_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("failed with exit code")
        || lower.contains("install technology is different")
        || lower.contains("no applicable upgrade")
        || lower.contains("no applicable installer")
        || lower.contains("hash does not match")
        || lower.contains("requires administrator")
        || lower.contains("must be run as administrator")
        || lower.contains("installer failed")
        || lower.contains("uninstall failed")
        || lower.contains("0x80072ee2")
        || lower.contains("0x80072ee7")
        || lower.contains("0x80072efd")
        || lower.contains("0x8a15000f")
        || lower.contains("0x8a150011")
        || lower.contains("0x8a150014")
        || lower.contains("0x8a15002b")
}

pub(crate) fn extract_installer_log_path(line: &str) -> Option<&str> {
    line.strip_prefix("Installer log is available at:")
        .map(str::trim)
        .filter(|p| !p.is_empty())
}

/// Reads an MSI / WinGet diagnostic log file (UTF-8 or UTF-16LE) and extracts the root cause line.
pub fn read_msi_failure_detail(log_path: &str) -> Option<String> {
    let bytes = std::fs::read(log_path).ok()?;
    let text = if bytes.starts_with(&[0xFF, 0xFE]) {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let u16s: Vec<u16> = pairs.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };

    for line in text.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("already installed for everyone") || lower.contains("allusers=1") {
            let clean = trimmed
                .split_once("-- ")
                .map(|(_, rhs)| rhs.trim())
                .unwrap_or(trimmed);
            return Some(clean.to_string());
        }
    }

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((_, msg)) = trimmed.split_once("-- ") {
            let lower = msg.to_ascii_lowercase();
            if lower.contains("error")
                || lower.contains("another version")
                || lower.contains("cannot ")
                || lower.contains("failed")
            {
                return Some(msg.trim().to_string());
            }
        }
    }
    None
}

/// Maps common WinGet HRESULT / exit codes into plain-English recovery advice.
pub fn winget_hresult_hint(code: i32, hint: Option<&str>) -> Option<&'static str> {
    let hex_code = format!("0x{:08x}", code as u32);
    let combined = format!("{} {hex_code}", hint.unwrap_or("").to_ascii_lowercase());
    if combined.contains("0x80072ee2")
        || combined.contains("0x80072ee7")
        || combined.contains("0x80072efd")
    {
        Some(
            "network timeout or DNS failure reaching upstream CDN — check your internet connection / proxy and Retry.",
        )
    } else if combined.contains("0x8a15000f") {
        Some("no compatible installer found for your Windows architecture or OS version.")
    } else if combined.contains("0x8a150011") {
        Some(
            "installer SHA-256 hash mismatch — the vendor may have updated the download; retry shortly.",
        )
    } else if combined.contains("0x8a150014") {
        Some("WinGet could not find an uninstaller or matched multiple packages.")
    } else if combined.contains("0x8a15002b") {
        Some("package is already installed at the target version.")
    } else {
        None
    }
}

/// Formats a captured failure line, optional MSI log detail, and exit code into an actionable message.
pub fn format_winget_error_message(
    code: i32,
    hint: Option<&str>,
    msi_detail: Option<&str>,
) -> String {
    let Some(msg) = hint else {
        if let Some(advice) = winget_hresult_hint(code, None) {
            return format!("winget exited with code 0x{:08X}: {advice}", code as u32);
        }
        return match msi_detail {
            Some(detail) => format!("winget exited with code {code}: {detail}"),
            None => format!("winget exited with code {code}"),
        };
    };
    let lower = msg.to_ascii_lowercase();
    if let Some(detail) = msi_detail {
        let detail_lower = detail.to_ascii_lowercase();
        if detail_lower.contains("already installed for everyone")
            || detail_lower.contains("allusers=1")
        {
            return format!(
                "{msg} ({detail}) — click Retry as Admin to upgrade in Machine Scope (ALLUSERS=1)."
            );
        }
        return format!("{msg} ({detail})");
    }
    if lower.contains("1603") {
        format!("{msg} — close the running app or click Retry as Admin.")
    } else if lower.contains("install technology is different") {
        format!("{msg} — click Clean Upgrade to replace the older installer format automatically.")
    } else if let Some(advice) = winget_hresult_hint(code, Some(msg)) {
        format!("{msg} — {advice}")
    } else {
        format!("{msg} (exit code {code})")
    }
}

/// Formats a non-zero WinGet exit status alongside its captured failure reason & remediation hint.
pub fn format_winget_error(
    status: std::process::ExitStatus,
    out_hint: Option<String>,
    err_hint: Option<String>,
    msi_detail: Option<&str>,
) -> String {
    let code = status.code().unwrap_or(-1);
    let detail = out_hint.or(err_hint);
    format_winget_error_message(code, detail.as_deref(), msi_detail)
}

pub(crate) fn is_spinner_noise(line: &str) -> bool {
    matches!(line, "-" | "\\" | "|" | "/")
        || line
            .chars()
            .all(|c| matches!(c, '█' | '▒' | '░' | ' ' | '-'))
}

pub(crate) fn extract_percentage(line: &str) -> Option<f32> {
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
pub(crate) fn extract_mb_ratio(line: &str) -> Option<f32> {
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

/// Entry returned by `winget pin list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WingetPinEntry {
    pub id: String,
    pub version: String,
    pub pin_type: String,
}

/// Parses `winget pin list` fixed-width table output.
pub fn parse_winget_pin_table(output: &str) -> Vec<WingetPinEntry> {
    parse_fixed_width_table(output)
        .into_iter()
        .filter(|r| !r.id.is_empty())
        .map(|r| WingetPinEntry {
            id: r.id,
            version: r.version,
            pin_type: r.available,
        })
        .collect()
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
    prefer_pwsh7: bool,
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

    let ps_exe = crate::powershell::resolve_powershell_exe(prefer_pwsh7);
    let mut cmd = Command::new(ps_exe);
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

/// Extracts a normalized HTTP/HTTPS hostname (`example.com`) from a URL string.
pub fn extract_url_host(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    let after_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()?
        .rsplit('@')
        .next()?
        .trim();
    let host = if authority.starts_with('[') {
        authority.split(']').next()?.trim_start_matches('[')
    } else {
        authority.split(':').next()?
    };
    let normalized = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if normalized.is_empty() || (!normalized.contains('.') && normalized != "localhost") {
        return None;
    }
    Some(normalized)
}

/// Extracts `Installer Url:` from `winget show --id ...` output when present.
pub fn parse_winget_installer_url(show_output: &str) -> Option<String> {
    for line in show_output.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some((_, val)) = trimmed.split_once(':')
            && (lower.starts_with("installer url:") || lower.starts_with("installerurl:"))
        {
            let clean = val.trim();
            if extract_url_host(clean).is_some() {
                return Some(clean.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn winget_install_and_upgrade_reject_flag_injection() {
        let (tx, _rx) = mpsc::channel(4);
        let req = InstallRequest {
            package_id: "--force".into(),
            source: PackageSourceKind::Winget,
            scope: InstallScope::User,
            arch: TargetArch::Auto,
            interactive: false,
            custom_location: None,
            custom_args: None,
            version: None,
        };
        let err = WingetProvider::new()
            .install(&req, tx.clone())
            .await
            .unwrap_err();
        assert!(matches!(
            err.downcast_ref::<ProviderError>(),
            Some(ProviderError::InvalidInput(_))
        ));

        let err2 = WingetProvider::new()
            .upgrade("/silent", tx)
            .await
            .unwrap_err();
        assert!(matches!(
            err2.downcast_ref::<ProviderError>(),
            Some(ProviderError::InvalidInput(_))
        ));
    }

    #[test]
    fn parses_winget_installer_url_and_host() {
        let sample = "Found PowerShell [Microsoft.PowerShell]\nVersion: 7.7.1.0\nInstaller:\n  Installer Type: msi\n  Installer Url: https://download.microsoft.com/download/pwsh-7.7.1.msi\n";
        let url = parse_winget_installer_url(sample).unwrap();
        assert_eq!(
            url,
            "https://download.microsoft.com/download/pwsh-7.7.1.msi"
        );
        assert_eq!(
            extract_url_host(&url).as_deref(),
            Some("download.microsoft.com")
        );
        assert_eq!(
            extract_url_host(
                "https://github.com/PowerShell/PowerShell/releases/download/v7.7.0/pwsh.msi"
            )
            .as_deref(),
            Some("github.com")
        );
    }

    #[test]
    fn maps_common_winget_hresult_codes_and_parses_pins() {
        let msg = format_winget_error_message(-1978335215, None, None); // 0x8A150011
        assert!(msg.to_ascii_lowercase().contains("hash mismatch"));
        let net = format_winget_error_message(1, Some("Installer failed: 0x80072EE7"), None);
        assert!(net.to_ascii_lowercase().contains("dns failure"));

        let pin_table = "\
Name           Id                 Version Pin type Source
---------------------------------------------------------
Mozilla Firefox Mozilla.Firefox   130.*   Pinning  winget
";
        let pins = parse_winget_pin_table(pin_table);
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].id, "Mozilla.Firefox");
    }
}
