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
        Self::build_upgrade_args_with_location(
            package_id,
            scope,
            force_allusers,
            uninstall_previous,
            None,
        )
    }

    /// Builds `winget upgrade` CLI arguments preserving an explicit custom `--location` directory.
    pub fn build_upgrade_args_with_location(
        package_id: &str,
        scope: Option<InstallScope>,
        force_allusers: bool,
        uninstall_previous: bool,
        custom_location: Option<&str>,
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
        if let Some(loc) =
            custom_location.and_then(altair_core::AltairSettings::normalize_location_path)
        {
            args.push("--location".into());
            args.push(loc);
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
        self.upgrade_with_location(
            package_id,
            scope,
            force_allusers,
            uninstall_previous,
            None,
            tx,
        )
        .await
    }

    /// Runs `winget upgrade` preserving an explicit custom install `--location` when provided.
    pub async fn upgrade_with_location(
        &self,
        package_id: &str,
        scope: Option<InstallScope>,
        force_allusers: bool,
        uninstall_previous: bool,
        custom_location: Option<&str>,
        tx: mpsc::Sender<ProgressEvent>,
    ) -> Result<()> {
        let id = validate_package_identifier(package_id, "package ID")?;
        Self::run_streaming(
            Self::build_upgrade_args_with_location(
                &id,
                scope,
                force_allusers,
                uninstall_previous,
                custom_location,
            ),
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
        self.clean_upgrade_with_location(package_id, scope, None, tx)
            .await
    }

    /// Performs a two-step clean upgrade preserving the app's custom install directory and `%AppData%` settings.
    pub async fn clean_upgrade_with_location(
        &self,
        package_id: &str,
        scope: InstallScope,
        custom_location: Option<&str>,
        tx: mpsc::Sender<ProgressEvent>,
    ) -> Result<()> {
        let id = validate_package_identifier(package_id, "package ID")?;
        let _ = tx
            .send(ProgressEvent::LogLine(
                "[altair] Clean Upgrade (step 1/2): Removing older installer while preserving your %AppData% settings...".to_string(),
            ))
            .await;
        Self::run_streaming(Self::build_uninstall_args(&id), tx.clone()).await?;
        let clean_loc = custom_location
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(loc) = clean_loc.as_deref() {
            let _ = tx
                .send(ProgressEvent::LogLine(format!(
                    "[altair] Clean Upgrade (step 2/2): Reinstalling latest release into preserved location {loc}..."
                )))
                .await;
        } else {
            let _ = tx
                .send(ProgressEvent::LogLine(
                    "[altair] Clean Upgrade (step 2/2): Installing latest release...".to_string(),
                ))
                .await;
        }
        let req = InstallRequest {
            package_id: id,
            source: PackageSourceKind::Winget,
            scope,
            arch: TargetArch::Auto,
            interactive: false,
            custom_location: clean_loc,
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

    pub(crate) async fn run_streaming_args(
        args: Vec<String>,
        tx: mpsc::Sender<ProgressEvent>,
    ) -> Result<()> {
        Self::run_streaming(args, tx).await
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
        if crate::startup::is_running_elevated() {
            let _ = Self::run_capture(&["source", "reset", "--force"]).await?;
        } else {
            let winget_exe = crate::tool_paths::resolve_elevated_winget_program()
                .map(|p| p.to_string_lossy().into_owned())
                .ok_or_else(|| {
                    anyhow!(
                        "Could not locate a trusted WindowsApps winget.exe for elevated source repair."
                    )
                })?;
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

mod parser;
pub use parser::*;

#[cfg(test)]
mod tests;
