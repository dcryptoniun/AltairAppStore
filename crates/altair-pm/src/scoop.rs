use crate::provider::{InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent};
use altair_core::{InstalledApp, PackageSourceKind};
use anyhow::{Context, Result, anyhow};
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Scoop portable package manager provider.
#[derive(Debug, Default, Clone)]
pub struct ScoopProvider;

impl ScoopProvider {
    pub fn new() -> Self {
        Self
    }

    fn scoop_executable() -> PathBuf {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let shim = PathBuf::from(profile)
                .join("scoop")
                .join("shims")
                .join("scoop.cmd");
            if shim.exists() {
                return shim;
            }
        }
        PathBuf::from("scoop")
    }

    async fn run_streaming(args: Vec<String>, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let exe = Self::scoop_executable();
        let _ = tx
            .send(ProgressEvent::LogLine(format!(
                "> scoop {}",
                args.join(" ")
            )))
            .await;

        let mut cmd = Command::new("cmd");
        cmd.arg("/C").arg(&exe).args(&args);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().context("Failed to spawn scoop")?;
        let stdout = child.stdout.take().context("Missing scoop stdout")?;
        let stderr = child.stderr.take().context("Missing scoop stderr")?;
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
            return Err(anyhow!("scoop exited with status {status}"));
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

impl PackageProvider for ScoopProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Scoop
    }

    async fn is_available(&self) -> bool {
        let exe = Self::scoop_executable();
        let mut cmd = Command::new("cmd");
        cmd.arg("/C").arg(&exe).arg("--version");
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.status().await.map(|s| s.success()).unwrap_or(false)
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let Ok(profile) = std::env::var("USERPROFILE") else {
            return Ok(Vec::new());
        };
        let apps_dir = PathBuf::from(profile).join("scoop").join("apps");
        if !apps_dir.exists() {
            return Ok(Vec::new());
        }

        let mut installed = Vec::new();
        for entry in std::fs::read_dir(&apps_dir)?.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == "scoop" {
                continue;
            }
            let manifest_path = path.join("current").join("manifest.json");
            let version = std::fs::read_to_string(&manifest_path)
                .ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v| {
                    v.get("version")
                        .and_then(|x| x.as_str())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| "current".to_string());

            installed.push(InstalledApp {
                id: name.clone(),
                name,
                publisher: "Scoop".to_string(),
                installed_version: version,
                available_version: None,
                source: PackageSourceKind::Scoop,
                winget_id: None,
                catalog_slug: None,
                install_location: Some(path.to_string_lossy().into_owned()),
                uninstall_command: None,
                install_scope: Some(altair_core::InstallScope::User),
                is_pinned: false,
                is_ignored: false,
                is_self_updating: false,
                estimated_size_kb: None,
                install_date: None,
            });
        }
        Ok(installed)
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        Ok(Vec::new())
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        if let Some((bucket, _)) = req.package_id.split_once('/')
            && bucket != "main"
        {
            let _ = Self::run_streaming(
                vec!["bucket".into(), "add".into(), bucket.into()],
                tx.clone(),
            )
            .await;
        }
        Self::run_streaming(vec!["install".into(), req.package_id.clone()], tx).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let short_id = package_id.split('/').next_back().unwrap_or(package_id);
        Self::run_streaming(vec!["update".into(), short_id.to_string()], tx).await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let short_id = package_id.split('/').next_back().unwrap_or(package_id);
        Self::run_streaming(vec!["uninstall".into(), short_id.to_string()], tx).await
    }
}
