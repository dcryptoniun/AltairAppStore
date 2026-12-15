use crate::process::{
    BoundedOutputTail, CREATE_NO_WINDOW, ChildJobGuard, MAX_CAPTURED_LOG_BYTES,
    join_pipe_reader_with_grace, validate_package_identifier,
};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use altair_core::{InstallScope, InstalledApp, PackageSourceKind, TargetArch};
use anyhow::{Context, Result, anyhow};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

/// Structured metadata parsed from `winget show --id ...` output.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WingetShowMetadata {
    pub description: Option<String>,
    pub short_description: Option<String>,
    pub homepage: Option<String>,
    pub publisher: Option<String>,
    pub github_repo: Option<String>,
    pub sha256: Option<String>,
}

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
        Self::build_install_args_with_scope(req, true)
    }

    /// Builds `winget install` CLI arguments without forcing `--scope` (for manifests that only
    /// ship a default/machine or unscoped installer).
    pub fn build_install_args_unscoped(req: &InstallRequest) -> Vec<String> {
        Self::build_install_args_with_scope(req, false)
    }

    fn build_install_args_with_scope(req: &InstallRequest, include_scope: bool) -> Vec<String> {
        let mut args = vec![
            "install".into(),
            "--id".into(),
            req.package_id.clone(),
            "--exact".into(),
            "--accept-package-agreements".into(),
            "--accept-source-agreements".into(),
            "--disable-interactivity".into(),
        ];
        if include_scope {
            args.push("--scope".into());
            args.push(req.scope.as_winget_arg().into());
        }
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
        if req.skip_hash_check {
            args.push("--ignore-security-hash".into());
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
            skip_hash_check: false,
            prefer_portable: false,
        };
        Self::run_streaming(Self::build_install_args(&req), tx).await
    }

    /// Runs `winget install` without forcing `--scope` so packages with unscoped or
    /// machine-only manifests can select their native installer.
    pub async fn install_unscoped(
        &self,
        req: &InstallRequest,
        tx: mpsc::Sender<ProgressEvent>,
    ) -> Result<()> {
        let mut clean_req = req.clone();
        clean_req.package_id = validate_package_identifier(&req.package_id, "package ID")?;
        if let Some(ver) = &req.version {
            clean_req.version = Some(validate_package_identifier(ver, "version")?);
        }
        Self::run_streaming(Self::build_install_args_unscoped(&clean_req), tx).await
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

        let out_state = Arc::new(Mutex::new((
            Option::<String>::None,
            Option::<String>::None,
            BoundedOutputTail::new(MAX_CAPTURED_LOG_BYTES / 2),
        )));
        let out_state_bg = Arc::clone(&out_state);
        let tx_out = tx.clone();
        let out_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            let mut prev_sample: Option<(f32, std::time::Instant)> = None;
            while let Ok(Some(chunk)) = read_cr_or_lf_chunk(&mut reader, &mut buf).await {
                let lossy = String::from_utf8_lossy(chunk);
                let clean = lossy.trim();
                if clean.is_empty() || is_spinner_noise(clean) {
                    continue;
                }
                if let Ok(mut guard) = out_state_bg.lock() {
                    guard.2.push(clean.to_string());
                    if let Some(path) = extract_installer_log_path(clean) {
                        guard.1 = Some(path.to_string());
                    }
                    if is_winget_failure_line(clean) {
                        guard.0 = Some(clean.to_string());
                    }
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

                if let Some(pct) = extract_percentage(clean).or_else(|| extract_mb_ratio(clean)) {
                    let _ = tx_out
                        .send(ProgressEvent::bounded_progress(pct, speed_mbps))
                        .await;
                }
                let _ = tx_out.send(ProgressEvent::LogLine(clean.to_string())).await;
            }
        });

        let err_state = Arc::new(Mutex::new((
            Option::<String>::None,
            BoundedOutputTail::new(MAX_CAPTURED_LOG_BYTES / 2),
        )));
        let err_state_bg = Arc::clone(&err_state);
        let tx_err = tx.clone();
        let err_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut buf = Vec::new();
            while let Ok(n) = reader.read_until(b'\n', &mut buf).await {
                if n == 0 {
                    break;
                }
                let lossy = String::from_utf8_lossy(&buf);
                let clean = lossy.trim();
                if !clean.is_empty() {
                    if let Ok(mut guard) = err_state_bg.lock() {
                        guard.0 = Some(clean.to_string());
                        guard.1.push(clean.to_string());
                    }
                    let _ = tx_err
                        .send(ProgressEvent::LogLine(format!("[stderr] {clean}")))
                        .await;
                }
                buf.clear();
            }
        });

        let status = child.wait().await?;
        join_pipe_reader_with_grace(out_task, 600).await;
        join_pipe_reader_with_grace(err_task, 400).await;
        let (out_hint, installer_log, out_tail) = out_state
            .lock()
            .map(|mut g| {
                (
                    g.0.take(),
                    g.1.take(),
                    std::mem::replace(&mut g.2, BoundedOutputTail::new(1024)),
                )
            })
            .unwrap_or_else(|_| (None, None, BoundedOutputTail::new(1024)));
        let (err_hint, err_tail) = err_state
            .lock()
            .map(|mut g| {
                (
                    g.0.take(),
                    std::mem::replace(&mut g.1, BoundedOutputTail::new(1024)),
                )
            })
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
        try_parse_winget_list_table(&output)
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let output = Self::run_capture(&[
            "upgrade",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .await?;
        try_parse_winget_upgrade_table(&output)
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

/// Parses `winget list` table output, returning an error if table dividers have unrecognizable headers.
pub fn try_parse_winget_list_table(output: &str) -> Result<Vec<InstalledApp>> {
    let rows = parse_fixed_width_table_checked(output)?;
    Ok(rows_to_installed_apps(rows))
}

/// Parses `winget list` fixed-width ASCII table output into `InstalledApp` records.
pub fn parse_winget_list_table(output: &str) -> Vec<InstalledApp> {
    parse_fixed_width_table_checked(output)
        .map(rows_to_installed_apps)
        .unwrap_or_default()
}

fn rows_to_installed_apps(rows: Vec<ParsedRow>) -> Vec<InstalledApp> {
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

/// Parses `winget upgrade` table output, returning an error if table dividers have unrecognizable headers.
pub fn try_parse_winget_upgrade_table(output: &str) -> Result<Vec<PackageUpdateInfo>> {
    let rows = parse_fixed_width_table_checked(output)?;
    Ok(rows_to_updates(rows))
}

/// Parses `winget upgrade` fixed-width ASCII table output into `PackageUpdateInfo` items.
pub fn parse_winget_upgrade_table(output: &str) -> Vec<PackageUpdateInfo> {
    parse_fixed_width_table_checked(output)
        .map(rows_to_updates)
        .unwrap_or_default()
}

fn rows_to_updates(rows: Vec<ParsedRow>) -> Vec<PackageUpdateInfo> {
    rows.into_iter()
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

/// Reads bytes up to the next `\r` or `\n` so WinGet progress updates stream immediately without waiting for `\n`.
async fn read_cr_or_lf_chunk<'a, R: tokio::io::AsyncBufRead + Unpin>(
    reader: &mut R,
    buf: &'a mut Vec<u8>,
) -> std::io::Result<Option<&'a [u8]>> {
    use tokio::io::AsyncBufReadExt;
    buf.clear();
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return if buf.is_empty() {
                Ok(None)
            } else {
                Ok(Some(buf.as_slice()))
            };
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n' || b == b'\r') {
            buf.extend_from_slice(&available[..pos]);
            reader.consume(pos + 1);
            return Ok(Some(buf.as_slice()));
        }
        let len = available.len();
        buf.extend_from_slice(available);
        reader.consume(len);
        if buf.len() >= 16 * 1024 {
            return Ok(Some(buf.as_slice()));
        }
    }
}

struct TableCols {
    id_col: usize,
    ver_col: usize,
    avail_col: Option<usize>,
    source_col: Option<usize>,
}

const ID_HEADERS: &[&str] = &[
    "id",
    "identificador",
    "identyfikator",
    "identifiant",
    "идентификатор",
    "ид",
    "識別子",
    "标识符",
];

const VERSION_HEADERS: &[&str] = &[
    "version",
    "versión",
    "versão",
    "versione",
    "verze",
    "versie",
    "wersja",
    "версия",
    "versiyon",
    "バージョン",
    "版本",
    "버전",
];

const AVAILABLE_HEADERS: &[&str] = &[
    "available",
    "disponible",
    "disponível",
    "disponibile",
    "verfügbar",
    "dostępne",
    "beschikbaar",
    "tillgänglig",
    "tilgjengelig",
    "tilgængelig",
    "k dispozicii",
    "доступно",
    "kullanılabilir",
    "利用可能",
    "可用",
    "사용 가능",
];

const MATCH_HEADERS: &[&str] = &[
    "match",
    "coincidencia",
    "correspondance",
    "correspondência",
    "übereinstimmung",
    "dopasowanie",
    "соответствие",
    "一致",
    "匹配",
];

const SOURCE_HEADERS: &[&str] = &[
    "source",
    "origen",
    "origem",
    "quelle",
    "origine",
    "fonte",
    "bron",
    "źródło",
    "zdroj",
    "källa",
    "kilde",
    "lähde",
    "источник",
    "kaynak",
    "ソース",
    "源",
    "원본",
];

fn is_divider_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.len() >= 10 && trimmed.chars().all(|c| c == '-')
}

/// Finds the first matching header token and returns its **character offset** in `header`.
fn find_header_char_offset(header: &str, candidates: &[&str]) -> Option<usize> {
    let header_chars: Vec<(usize, char)> = header.char_indices().collect();
    let lower_header = header.to_lowercase();

    for cand in candidates {
        let mut search_from = 0;
        while let Some(rel) = lower_header[search_from..].find(cand) {
            let byte_pos = search_from + rel;
            let char_pos = header[..byte_pos].chars().count();
            let cand_chars = cand.chars().count();
            let before_ok = char_pos == 0 || header_chars[char_pos - 1].1.is_whitespace();
            let after_idx = char_pos + cand_chars;
            let after_ok =
                after_idx >= header_chars.len() || header_chars[after_idx].1.is_whitespace();
            if before_ok && after_ok {
                return Some(char_pos);
            }
            let step = header[byte_pos..].chars().next().map_or(1, char::len_utf8);
            search_from = byte_pos + step;
        }
    }
    None
}

/// Splits a header line into whitespace-delimited column start char positions (joining single-space multi-word headers like `Pin type`).
fn header_token_starts(header: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut prev_spaces = 2usize;
    let mut in_word = false;
    for (ci, ch) in header.chars().enumerate() {
        if ch.is_whitespace() {
            if in_word {
                in_word = false;
                prev_spaces = 1;
            } else {
                prev_spaces += 1;
            }
        } else {
            if !in_word && (starts.is_empty() || prev_spaces >= 2) {
                starts.push(ci);
            }
            in_word = true;
            prev_spaces = 0;
        }
    }
    if starts.len() < 3 {
        // Fallback if WinGet narrowed padding to single spaces between short columns.
        starts.clear();
        let mut was_ws = true;
        for (ci, ch) in header.chars().enumerate() {
            if !ch.is_whitespace() && was_ws {
                starts.push(ci);
            }
            was_ws = ch.is_whitespace();
        }
    }
    starts
}

fn resolve_table_cols(header: &str, data_sample: &[&str]) -> Option<TableCols> {
    if let (Some(id_col), Some(ver_col)) = (
        find_header_char_offset(header, ID_HEADERS),
        find_header_char_offset(header, VERSION_HEADERS),
    ) && id_col < ver_col
    {
        let avail_col = find_header_char_offset(header, AVAILABLE_HEADERS)
            .or_else(|| find_header_char_offset(header, MATCH_HEADERS))
            .filter(|&c| c > ver_col);
        let source_col = find_header_char_offset(header, SOURCE_HEADERS)
            .filter(|&c| c > avail_col.unwrap_or(ver_col));
        return Some(TableCols {
            id_col,
            ver_col,
            avail_col,
            source_col,
        });
    }

    // Universal header-agnostic fallback for any unlisted Windows display language.
    let mut starts = header_token_starts(header);
    if starts.len() < 3 {
        return None;
    }
    // Check if column 1 actually holds package-ID-like values (Publisher.App, ARP\..., MSIX\...) on data rows.
    let col1 = starts[1];
    let col2 = starts[2];
    let looks_like_winget_table = data_sample.iter().any(|row| {
        let cell = slice_cols(row, col1, col2);
        !cell.is_empty() && (cell.contains('.') || cell.contains('\\'))
    });
    if !looks_like_winget_table {
        return None;
    }
    starts.truncate(5);
    match starts.len() {
        3 => Some(TableCols {
            id_col: starts[1],
            ver_col: starts[2],
            avail_col: None,
            source_col: None,
        }),
        4 => Some(TableCols {
            id_col: starts[1],
            ver_col: starts[2],
            avail_col: None,
            source_col: Some(starts[3]),
        }),
        _ => Some(TableCols {
            id_col: starts[1],
            ver_col: starts[2],
            avail_col: Some(starts[3]),
            source_col: Some(starts[4]),
        }),
    }
}

fn parse_fixed_width_table_checked(output: &str) -> Result<Vec<ParsedRow>> {
    let lines: Vec<String> = output
        .lines()
        .map(|l| {
            // WinGet prefixes spinner updates with \r on the header line
            l.rsplit('\r')
                .next()
                .unwrap_or(l)
                .trim_start_matches('\u{feff}')
                .to_string()
        })
        .collect();

    let sep_indices: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter_map(|(idx, line)| (idx > 0 && is_divider_line(line)).then_some(idx))
        .collect();

    if sep_indices.is_empty() {
        return Ok(Vec::new());
    }

    let mut results = Vec::new();
    let mut parsed_any_header = false;
    for (block_i, &sep_idx) in sep_indices.iter().enumerate() {
        let header = &lines[sep_idx - 1];
        let block_end = sep_indices
            .get(block_i + 1)
            .map(|&next_sep| next_sep.saturating_sub(1))
            .unwrap_or(lines.len());
        let data_slice: Vec<&str> = lines[sep_idx + 1..block_end]
            .iter()
            .map(String::as_str)
            .filter(|l| !l.trim().is_empty())
            .collect();
        let Some(cols) = resolve_table_cols(header, &data_slice) else {
            continue;
        };
        parsed_any_header = true;

        for line in &lines[sep_idx + 1..block_end] {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.ends_with("upgrades available.")
                || trimmed.ends_with("upgrade available.")
                || trimmed.starts_with("The following packages")
            {
                break;
            }
            let name = slice_cols(line, 0, cols.id_col);
            let id = slice_cols(line, cols.id_col, cols.ver_col);
            let (version, available, source) = match (cols.avail_col, cols.source_col) {
                (Some(av), Some(src)) => (
                    slice_cols(line, cols.ver_col, av),
                    slice_cols(line, av, src),
                    slice_cols(line, src, usize::MAX),
                ),
                (Some(av), None) => (
                    slice_cols(line, cols.ver_col, av),
                    slice_cols(line, av, usize::MAX),
                    String::new(),
                ),
                (None, Some(src)) => (
                    slice_cols(line, cols.ver_col, src),
                    String::new(),
                    slice_cols(line, src, usize::MAX),
                ),
                (None, None) => (
                    slice_cols(line, cols.ver_col, usize::MAX),
                    String::new(),
                    String::new(),
                ),
            };
            // Localized footer/summary lines ("3 actualizaciones disponibles.", prose notices) lack Version/Available/Source columns.
            if (id.is_empty() && name.is_empty())
                || (version.is_empty() && available.is_empty() && source.is_empty())
            {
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
    }

    if !parsed_any_header {
        return Err(anyhow!(
            "Unrecognized WinGet table header format across {} divider block(s)",
            sep_indices.len()
        ));
    }
    Ok(results)
}

fn parse_fixed_width_table(output: &str) -> Vec<ParsedRow> {
    parse_fixed_width_table_checked(output).unwrap_or_default()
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
        || lower.contains("does not support upgrading")
        || lower.contains("upgrade is not supported")
        || lower.contains("0x80072ee2")
        || lower.contains("0x80072ee7")
        || lower.contains("0x80072efd")
        || lower.contains("0x8a15000f")
        || lower.contains("0x8a150010")
        || lower.contains("0x8a150011")
        || lower.contains("0x8a150014")
        || lower.contains("0x8a15002b")
        || lower.contains("0x8a150114")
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
    } else if combined.contains("0x8a150010") || combined.contains("no applicable installer") {
        Some(
            "no applicable installer matched the requested scope/architecture (package may require Machine scope or Administrator privileges).",
        )
    } else if combined.contains("0x8a150011") {
        Some(
            "installer SHA-256 hash mismatch — the vendor may have updated the download; retry shortly.",
        )
    } else if combined.contains("0x8a150014") {
        Some("WinGet could not find a matching installer/uninstaller or matched multiple packages.")
    } else if combined.contains("0x8a15002b") {
        Some("package is already installed at the target version.")
    } else if combined.contains("0x8a150114") {
        Some(
            "this installer does not support WinGet in-place upgrades (`UpgradeBehavior: deny`, 0x8A150114) — use Clean Upgrade (or for Chocolatey, run `choco upgrade chocolatey` from Settings → Dependencies and Pin/Ignore it).",
        )
    } else {
        None
    }
}

/// Returns `true` when WinGet failed because no installer matched the requested scope (e.g.
/// passing `--scope user` to a package such as `Ray-lea.Argus` that only publishes a Machine
/// or default-scope installer).
pub fn is_winget_scope_mismatch_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("no applicable installer")
        || lower.contains("0x8a150010")
        || lower.contains("-1978335216")
        || (lower.contains("0x8a150014") && !lower.contains("no package found"))
}

/// Returns `true` when WinGet could not locate the requested package ID upstream.
pub fn is_winget_package_missing_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("no package found")
        || (lower.contains("0x8a150014") && !lower.contains("applicable installer"))
        || lower.contains("-1978335212")
}

/// Returns `true` when `Chocolatey.Chocolatey` failed under WinGet with `0x8A150114` (`-1978334956`)
/// or an unsupported-upgrade error where `choco upgrade chocolatey` / WinGet Ignore is safer than uninstalling.
pub fn is_chocolatey_winget_conflict(err: Option<&str>, package_id: &str) -> bool {
    if !package_id.eq_ignore_ascii_case("chocolatey.chocolatey") {
        return false;
    }
    let Some(raw) = err else {
        return false;
    };
    let lower = raw.to_ascii_lowercase();
    lower.contains("0x8a150114")
        || lower.contains("-1978334956")
        || lower.contains("does not support upgrading")
        || lower.contains("upgrade is not supported")
}

/// Returns `true` when an upgrade failed for a recoverable installer-mismatch / deny error
/// (`install technology is different` or `0x8A150114` on non-Chocolatey packages) where Clean Upgrade
/// (`winget uninstall` + `winget install`, preserving `%AppData%`) applies cleanly.
pub fn is_clean_upgrade_error(err: Option<&str>, package_id: &str) -> bool {
    let Some(raw) = err else {
        return false;
    };
    let lower = raw.to_ascii_lowercase();
    if lower.contains("install technology is different") {
        return true;
    }
    if package_id.eq_ignore_ascii_case("chocolatey.chocolatey") {
        // Never silently uninstall Chocolatey.Chocolatey MSI cleanly; users should upgrade via
        // `choco upgrade chocolatey` and Pin/Ignore the WinGet entry.
        return false;
    }
    lower.contains("0x8a150114")
        || lower.contains("-1978334956")
        || lower.contains("does not support upgrading")
        || lower.contains("upgrade is not supported")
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
    let val: f32 = tokens[tokens.len() - 2].replace(',', ".").parse().ok()?;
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

/// Extracts `owner/repo` from any GitHub URL if present.
pub fn extract_github_owner_repo(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    let idx = trimmed.to_ascii_lowercase().find("github.com/")?;
    let rest = &trimmed[idx + "github.com/".len()..];
    let mut segs = rest.split(['/', '?', '#']).filter(|s| !s.is_empty());
    let owner = segs.next()?;
    let repo = segs.next()?;
    if matches!(
        owner.to_ascii_lowercase().as_str(),
        "orgs" | "topics" | "collections" | "features" | "sponsors" | "settings" | "explore"
    ) {
        return None;
    }
    let clean_repo = repo.strip_suffix(".git").unwrap_or(repo);
    if owner.is_empty() || clean_repo.is_empty() {
        return None;
    }
    Some(format!("{owner}/{clean_repo}"))
}

/// Parses structured description, homepage, publisher, GitHub repo, and SHA-256 from `winget show` output.
pub fn parse_winget_show_metadata(show_output: &str) -> WingetShowMetadata {
    let mut meta = WingetShowMetadata {
        sha256: crate::github::parse_winget_installer_sha256(show_output),
        ..Default::default()
    };
    let mut in_description_block = false;
    let mut desc_lines: Vec<String> = Vec::new();
    let mut candidate_github_urls: Vec<String> = Vec::new();

    for raw_line in show_output.lines() {
        let trimmed = raw_line.trim();
        let lower = trimmed.to_ascii_lowercase();
        let is_indented = raw_line.starts_with("  ") || raw_line.starts_with('\t');

        if in_description_block {
            let starts_new_field = !is_indented
                && trimmed.split_once(':').is_some_and(|(k, _)| {
                    !k.is_empty()
                        && k.len() <= 32
                        && k.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ')
                });
            if !starts_new_field {
                if !trimmed.is_empty() {
                    desc_lines.push(trimmed.to_string());
                } else if !desc_lines.is_empty() {
                    desc_lines.push(String::new());
                }
                continue;
            }
            in_description_block = false;
        }

        if let Some((key_raw, val_raw)) = trimmed.split_once(':') {
            let key = key_raw.trim().to_ascii_lowercase();
            let val = val_raw.trim();
            match key.as_str() {
                "description" => {
                    if !val.is_empty() {
                        desc_lines.push(val.to_string());
                    }
                    in_description_block = true;
                }
                "short description" | "shortdescription" if !val.is_empty() => {
                    meta.short_description = Some(val.to_string());
                }
                "publisher" if !val.is_empty() => {
                    meta.publisher = Some(val.to_string());
                }
                "homepage" if extract_url_host(val).is_some() => {
                    meta.homepage = Some(val.to_string());
                    candidate_github_urls.push(val.to_string());
                }
                "package url" | "publisher url" | "publisher support url" | "release notes url"
                    if extract_url_host(val).is_some() =>
                {
                    candidate_github_urls.push(val.to_string());
                }
                _ => {}
            }
        } else if lower.contains("github.com/") {
            candidate_github_urls.push(trimmed.to_string());
        }
    }

    if !desc_lines.is_empty() {
        let joined = desc_lines.join("\n").trim().to_string();
        if !joined.is_empty() {
            meta.description = Some(joined);
        }
    }
    meta.github_repo = candidate_github_urls
        .into_iter()
        .find_map(|u| extract_github_owner_repo(&u));
    meta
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
            skip_hash_check: false,
            prefer_portable: false,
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
    fn parses_winget_show_metadata_description_and_github_repo() {
        let sample = concat!(
            "Found PowerToys [Microsoft.PowerToys]\n",
            "Publisher: Microsoft Corporation\n",
            "Description:\n",
            "  Microsoft PowerToys is a set of utilities for power users to tune and\n",
            "  streamline their Windows experience for greater productivity.\n",
            "Homepage: https://github.com/microsoft/PowerToys\n",
            "Installer SHA256: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n",
        );
        let meta = parse_winget_show_metadata(sample);
        assert!(
            meta.description
                .as_deref()
                .unwrap()
                .contains("Microsoft PowerToys is a set of utilities")
        );
        assert_eq!(meta.publisher.as_deref(), Some("Microsoft Corporation"));
        assert_eq!(meta.github_repo.as_deref(), Some("microsoft/PowerToys"));
        assert!(meta.sha256.is_some());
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

        let denied = format_winget_error_message(-1978334956, None, None); // 0x8A150114
        assert!(denied.contains("0x8A150114"));
        assert!(denied.to_ascii_lowercase().contains("in-place upgrades"));
        assert!(is_clean_upgrade_error(Some(&denied), "Vendor.SomeApp"));
        assert!(!is_clean_upgrade_error(
            Some(&denied),
            "Chocolatey.Chocolatey"
        ));
        assert!(is_chocolatey_winget_conflict(
            Some(&denied),
            "Chocolatey.Chocolatey"
        ));
        assert!(!is_chocolatey_winget_conflict(
            Some(&denied),
            "Vendor.SomeApp"
        ));
    }

    #[test]
    fn parses_localized_and_multi_section_winget_tables() {
        // Spanish Windows `winget list` + multi-section `winget upgrade`
        let spanish_list = "\u{feff}\
Nombre                              Id                           Versión        Disponible     Origen
----------------------------------------------------------------------------------------------------------
VLC media player                    VideoLAN.VLC                 3.0.20         3.0.21         winget
Git                                 Git.Git                      2.47.0                        winget
";
        let apps = parse_winget_list_table(spanish_list);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].id, "VideoLAN.VLC");
        assert_eq!(apps[0].installed_version, "3.0.20");
        assert_eq!(apps[0].available_version.as_deref(), Some("3.0.21"));
        assert_eq!(apps[1].id, "Git.Git");
        assert_eq!(apps[1].available_version, None);

        // French uppercase ID + German umlauts + multi-section explicit upgrade table + prose footer
        let french_and_explicit = "\
Nom                                 ID                           Version        Disponible     Source
----------------------------------------------------------------------------------------------------------
7-Zip                               7zip.7zip                    24.08          24.09          winget
1 mise à niveau disponible.

Los siguientes paquetes tienen una actualización disponible, pero requieren especificar explícitamente la actualización:
Name                                Id                           Version        Available      Source
----------------------------------------------------------------------------------------------------------
Chocolatey (Install Only)           Chocolatey.Chocolatey        2.4.0          2.8.0.0        winget
";
        let upds = parse_winget_upgrade_table(french_and_explicit);
        assert_eq!(upds.len(), 2);
        assert_eq!(upds[0].package_id, "7zip.7zip");
        assert_eq!(upds[0].available_version, "24.09");
        assert_eq!(upds[1].package_id, "Chocolatey.Chocolatey");
        assert_eq!(upds[1].available_version, "2.8.0.0");

        // German headers + Unicode app names before Id + 3-column list without Available/Source
        let german_and_unicode = "\
Name                                Id                           Version        Verfügbar      Quelle
----------------------------------------------------------------------------------------------------------
µTorrent Web                        BitTorrent.uTorrent          1.2.3          1.2.4          winget
";
        let de_upds = try_parse_winget_upgrade_table(german_and_unicode).unwrap();
        assert_eq!(de_upds.len(), 1);
        assert_eq!(de_upds[0].name, "µTorrent Web");
        assert_eq!(de_upds[0].package_id, "BitTorrent.uTorrent");
        assert_eq!(de_upds[0].available_version, "1.2.4");

        let minimal_three_col = "\
Name                                Id                           Version
---------------------------------------------------------------------------
Łukasiewicz Tool                    Org.Lukasiewicz              2.0.0
";
        let min_apps = try_parse_winget_list_table(minimal_three_col).unwrap();
        assert_eq!(min_apps.len(), 1);
        assert_eq!(min_apps[0].id, "Org.Lukasiewicz");
        assert_eq!(min_apps[0].installed_version, "2.0.0");
        assert_eq!(min_apps[0].available_version, None);

        // No-updates prose returns empty Ok without error
        let no_updates = "No installed package found matching input criteria.\r\n";
        assert!(
            try_parse_winget_upgrade_table(no_updates)
                .unwrap()
                .is_empty()
        );

        // Divider with unparseable single-column/malformed header produces explicit Err diagnostic
        let malformed = "\
UnparseableHeaderWithoutColumns
---------------------------------------------
JustSomeBrokenLine
";
        assert!(try_parse_winget_list_table(malformed).is_err());

        // Multi-byte UTF-8 headers (Russian) + unlisted header words structural fallback
        let cyrillic_unknown = "\
Имя                                 КолонкаId                    Выпуск         Новое          Где
----------------------------------------------------------------------------------------------------------
Obsidian                            Obsidian.Obsidian            1.6.7          1.7.4          winget
";
        let c_upds = parse_winget_upgrade_table(cyrillic_unknown);
        assert_eq!(c_upds.len(), 1);
        assert_eq!(c_upds[0].package_id, "Obsidian.Obsidian");
        assert_eq!(c_upds[0].available_version, "1.7.4");
    }

    #[tokio::test]
    async fn streams_carriage_return_progress_lines_immediately() {
        let stream = b"10%\r20%\r30%\r  12,4 MB / 24,8 MB\r\n50%\r\nPartialEOF".to_vec();
        let mut reader = tokio::io::BufReader::new(stream.as_slice());
        let mut buf = Vec::new();
        let mut chunks = Vec::new();
        while let Ok(Some(c)) = read_cr_or_lf_chunk(&mut reader, &mut buf).await {
            let clean = String::from_utf8_lossy(c).trim().to_string();
            if !clean.is_empty() {
                chunks.push(clean);
            }
        }
        assert_eq!(
            chunks,
            vec![
                "10%",
                "20%",
                "30%",
                "12,4 MB / 24,8 MB",
                "50%",
                "PartialEOF"
            ]
        );
        assert_eq!(extract_mb_ratio("12,4 MB / 24,8 MB"), Some(37.5));
    }

    #[tokio::test]
    async fn cancellation_terminates_child_process_cleanly() {
        let mut cmd = tokio::process::Command::new(if cfg!(windows) { "cmd" } else { "sh" });
        if cfg!(windows) {
            cmd.args(["/C", "ping -n 10 127.0.0.1 >nul"]);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
        } else {
            cmd.args(["-c", "sleep 10"]);
        }
        cmd.kill_on_drop(true);
        let child = cmd.spawn().expect("spawn child");
        let _guard = ChildJobGuard::attach(&child);
        drop(child);
        drop(_guard);
    }

    #[test]
    fn unscoped_install_args_and_scope_mismatch_detection_work() {
        let req = InstallRequest {
            package_id: "Ray-lea.Argus".into(),
            source: PackageSourceKind::Winget,
            scope: InstallScope::User,
            arch: TargetArch::Auto,
            interactive: false,
            custom_location: None,
            custom_args: None,
            version: None,
            skip_hash_check: false,
            prefer_portable: false,
        };
        let scoped = WingetProvider::build_install_args(&req);
        assert!(scoped.windows(2).any(|w| w == ["--scope", "user"]));
        let unscoped = WingetProvider::build_install_args_unscoped(&req);
        assert!(!unscoped.iter().any(|a| a == "--scope"));
        assert!(unscoped.windows(2).any(|w| w == ["--id", "Ray-lea.Argus"]));

        assert!(is_winget_scope_mismatch_error(
            "No applicable installer found; see logs for more details."
        ));
        assert!(is_winget_scope_mismatch_error(
            "winget exited with code 0x8A150010"
        ));
        assert!(!is_winget_scope_mismatch_error("Cancelled by user"));
        assert!(is_winget_package_missing_error(
            "No package found matching input criteria."
        ));
    }
}
