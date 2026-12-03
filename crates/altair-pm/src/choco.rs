use crate::provider::{InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent};
use altair_core::{InstalledApp, PackageSourceKind};
use anyhow::{Context, Result, anyhow};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

        let mut cmd = Command::new("choco");
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().context("Failed to spawn choco process")?;
        let stdout = child.stdout.take().context("Missing choco stdout")?;
        let stderr = child.stderr.take().context("Missing choco stderr")?;
        let tx_out = tx.clone();
        let out_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let clean = line.trim();
                if !clean.is_empty() {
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
            return Err(anyhow!("choco exited with status {status}"));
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

impl PackageProvider for ChocoProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Chocolatey
    }

    async fn is_available(&self) -> bool {
        let mut cmd = Command::new("choco");
        cmd.arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.status().await.map(|s| s.success()).unwrap_or(false)
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let mut cmd = Command::new("choco");
        cmd.args(["list", "--limit-output"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let Ok(out) = cmd.output().await else {
            return Ok(Vec::new());
        };
        if !out.status.success() {
            return Ok(Vec::new());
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
        Ok(Vec::new())
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let mut args = vec![
            "install".into(),
            req.package_id.clone(),
            "-y".into(),
            "--no-progress".into(),
        ];
        if let Some(ver) = &req.version {
            args.push("--version".into());
            args.push(ver.clone());
        }
        Self::run_streaming(args, tx).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        Self::run_streaming(
            vec![
                "upgrade".into(),
                package_id.to_string(),
                "-y".into(),
                "--no-progress".into(),
            ],
            tx,
        )
        .await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        Self::run_streaming(
            vec!["uninstall".into(), package_id.to_string(), "-y".into()],
            tx,
        )
        .await
    }
}
