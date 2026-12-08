use crate::process::{
    BoundedOutputTail, CREATE_NO_WINDOW, ChildJobGuard, MAX_CAPTURED_LOG_BYTES,
    validate_package_identifier,
};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use altair_core::{InstalledApp, PackageSourceKind};
use anyhow::{Context, Result};
use std::process::Stdio;
use tokio::io::AsyncBufReadExt;
use tokio::io::BufReader;
use tokio::process::Command;
use tokio::sync::mpsc;

/// Chocolatey CLI package manager provider.
#[derive(Debug, Default, Clone)]
pub struct ChocoProvider;

impl ChocoProvider {
    pub fn new() -> Self {
        Self
    }

    async fn run_streaming(args: Vec<String>, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let _ = tx
            .send(ProgressEvent::LogLine(format!(
                "> choco {}",
                args.join(" ")
            )))
            .await;

        let choco_exe = crate::tool_paths::resolve_choco_program();
        let mut cmd = Command::new(&choco_exe);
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
                return Err(ProviderError::Unavailable("Chocolatey".into()).into());
            }
            Err(err) => {
                return Err(err).context("Failed to spawn choco process");
            }
        };
        let _job = ChildJobGuard::attach(&child);

        let stdout = child.stdout.take().context("Missing choco stdout")?;
        let stderr = child.stderr.take().context("Missing choco stderr")?;
        let tx_out = tx.clone();
        let out_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            let mut tail = BoundedOutputTail::new(MAX_CAPTURED_LOG_BYTES / 2);
            while let Ok(n) = reader.read_until(b'\n', &mut buf).await {
                if n == 0 {
                    break;
                }
                let lossy = String::from_utf8_lossy(&buf);
                let clean = lossy.trim();
                if !clean.is_empty() {
                    tail.push(clean.to_string());
                    let _ = tx_out.send(ProgressEvent::LogLine(clean.to_string())).await;
                }
                buf.clear();
            }
            tail
        });
        let tx_err = tx.clone();
        let err_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut buf = Vec::new();
            let mut tail = BoundedOutputTail::new(MAX_CAPTURED_LOG_BYTES / 2);
            while let Ok(n) = reader.read_until(b'\n', &mut buf).await {
                if n == 0 {
                    break;
                }
                let lossy = String::from_utf8_lossy(&buf);
                let clean = lossy.trim();
                if !clean.is_empty() {
                    tail.push(clean.to_string());
                    let _ = tx_err
                        .send(ProgressEvent::LogLine(format!("[stderr] {clean}")))
                        .await;
                }
                buf.clear();
            }
            tail
        });

        let status = child.wait().await?;
        let out_tail = out_task
            .await
            .unwrap_or_else(|_| BoundedOutputTail::new(1024));
        let err_tail = err_task
            .await
            .unwrap_or_else(|_| BoundedOutputTail::new(1024));
        if !status.success() {
            let reason = err_tail
                .last_line()
                .or_else(|| out_tail.last_line())
                .unwrap_or("Chocolatey command failed")
                .to_string();
            return Err(ProviderError::CommandFailed {
                program: "choco".into(),
                code: status.code(),
                summary: format!(
                    "Chocolatey failed{}: {reason}",
                    status
                        .code()
                        .map(|c| format!(" (exit {c})"))
                        .unwrap_or_default()
                ),
                detail: format!("{}\n{}", out_tail.join(), err_tail.join()),
            }
            .into());
        }
        let _ = tx.send(ProgressEvent::bounded_progress(100.0, None)).await;
        Ok(())
    }
}

impl PackageProvider for ChocoProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Chocolatey
    }

    async fn is_available(&self) -> bool {
        let choco_exe = crate::tool_paths::resolve_choco_program();
        let mut cmd = Command::new(&choco_exe);
        cmd.arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.status().await.map(|s| s.success()).unwrap_or(false)
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let choco_exe = crate::tool_paths::resolve_choco_program();
        let mut cmd = Command::new(&choco_exe);
        cmd.args(["list", "--limit-output"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = match cmd.output().await {
            Ok(out) => out,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(ProviderError::Unavailable("Chocolatey".into()).into());
            }
            Err(err) => return Err(err).context("Failed to invoke choco list"),
        };
        if !out.status.success() {
            return Err(ProviderError::CommandFailed {
                program: "choco".into(),
                code: out.status.code(),
                summary: "Chocolatey list failed".into(),
                detail: String::from_utf8_lossy(&out.stdout).into_owned(),
            }
            .into());
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut apps = Vec::new();
        for line in text.lines() {
            if let Some((pkg, ver)) = line.split_once('|') {
                apps.push(InstalledApp {
                    id: pkg.trim().to_string(),
                    name: pkg.trim().to_string(),
                    publisher: "Chocolatey".to_string(),
                    installed_version: ver.trim().to_string(),
                    available_version: None,
                    source: PackageSourceKind::Chocolatey,
                    winget_id: None,
                    catalog_slug: None,
                    install_location: None,
                    uninstall_command: None,
                    install_scope: Some(altair_core::InstallScope::Machine),
                    is_pinned: false,
                    is_ignored: false,
                    is_self_updating: false,
                    estimated_size_kb: None,
                    install_date: None,
                });
            }
        }
        Ok(apps)
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        Err(ProviderError::Unsupported(
            "Chocolatey update discovery is not available inside Altair yet.".into(),
        )
        .into())
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let id = validate_package_identifier(&req.package_id, "package ID")?;
        let mut args = vec!["install".into(), id, "-y".into(), "--no-progress".into()];
        if let Some(ver) = &req.version {
            let clean_ver = validate_package_identifier(ver, "version")?;
            args.push("--version".into());
            args.push(clean_ver);
        }
        Self::run_streaming(args, tx).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let id = validate_package_identifier(package_id, "package ID")?;
        Self::run_streaming(
            vec!["upgrade".into(), id, "-y".into(), "--no-progress".into()],
            tx,
        )
        .await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let id = validate_package_identifier(package_id, "package ID")?;
        Self::run_streaming(vec!["uninstall".into(), id, "-y".into()], tx).await
    }
}
