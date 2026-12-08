use crate::powershell::resolve_powershell_exe;
use crate::process::{
    BoundedOutputTail, CREATE_NO_WINDOW, ChildJobGuard, MAX_CAPTURED_LOG_BYTES,
    validate_scoop_target,
};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use altair_core::{InstalledApp, PackageSourceKind};
use anyhow::{Context, Result};
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

/// Scoop invocation mechanism separating direct PowerShell script execution from legacy shim fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ScoopCommand {
    PowerShellScript { ps_exe: String, script: PathBuf },
    ShimCmd(PathBuf),
}

/// Scoop portable package manager provider.
#[derive(Debug, Default, Clone)]
pub struct ScoopProvider;

impl ScoopProvider {
    pub fn new() -> Self {
        Self
    }

    fn resolve_command(prefer_pwsh7: bool) -> ScoopCommand {
        let custom = crate::tool_paths::get_tool_custom_paths();
        let env = crate::tool_paths::read_fresh_windows_env();
        for cand in crate::tool_paths::resolve_tool_candidates(
            crate::tool_paths::ToolId::Scoop,
            &custom,
            &env,
        ) {
            if cand
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("ps1"))
            {
                return ScoopCommand::PowerShellScript {
                    ps_exe: resolve_powershell_exe(prefer_pwsh7),
                    script: cand,
                };
            }
            if cand
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
            {
                return ScoopCommand::ShimCmd(cand);
            }
        }
        ScoopCommand::ShimCmd(PathBuf::from("scoop"))
    }

    fn build_tokio_command(cmd_kind: &ScoopCommand, args: &[String]) -> Command {
        match cmd_kind {
            ScoopCommand::PowerShellScript { ps_exe, script } => {
                let mut cmd = Command::new(ps_exe);
                cmd.args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(script)
                .args(args);
                cmd
            }
            ScoopCommand::ShimCmd(exe) => {
                let mut cmd = Command::new("cmd");
                cmd.arg("/C").arg(exe).args(args);
                cmd
            }
        }
    }

    fn is_already_added_bucket_output(tail: &str) -> bool {
        let lower = tail.to_ascii_lowercase();
        lower.contains("already exists") || lower.contains("already added")
    }

    async fn run_streaming(args: Vec<String>, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let cmd_kind = Self::resolve_command(true);
        let _ = tx
            .send(ProgressEvent::LogLine(format!(
                "> scoop {}",
                args.join(" ")
            )))
            .await;

        let mut cmd = Self::build_tokio_command(&cmd_kind, &args);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(ProviderError::Unavailable("Scoop".into()).into());
            }
            Err(err) => {
                return Err(err).context("Failed to launch Scoop");
            }
        };
        let _job = ChildJobGuard::attach(&child);

        let stdout = child.stdout.take().context("Missing scoop stdout")?;
        let stderr = child.stderr.take().context("Missing scoop stderr")?;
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
                .unwrap_or("Scoop command failed")
                .to_string();
            return Err(ProviderError::CommandFailed {
                program: "scoop".into(),
                code: status.code(),
                summary: format!(
                    "Scoop failed{}: {reason}",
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

impl PackageProvider for ScoopProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Scoop
    }

    async fn is_available(&self) -> bool {
        let cmd_kind = Self::resolve_command(true);
        let mut cmd = Self::build_tokio_command(&cmd_kind, &["--version".to_string()]);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.status().await.map(|s| s.success()).unwrap_or(false)
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let custom = crate::tool_paths::get_tool_custom_paths();
        let env = crate::tool_paths::read_fresh_windows_env();
        let roots = crate::tool_paths::resolve_scoop_roots(custom.scoop.as_deref(), &env);
        let mut installed = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for root in roots {
            let apps_dir = root.join("apps");
            if !apps_dir.exists() {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&apps_dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.eq_ignore_ascii_case("scoop") || !seen.insert(name.to_ascii_lowercase()) {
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
        }
        Ok(installed)
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        Err(ProviderError::Unsupported(
            "Scoop update discovery is not available inside Altair yet.".into(),
        )
        .into())
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let (bucket, pkg) = validate_scoop_target(&req.package_id)?;
        let target = if let Some(b) = bucket {
            if !b.eq_ignore_ascii_case("main")
                && let Err(err) =
                    Self::run_streaming(vec!["bucket".into(), "add".into(), b.into()], tx.clone())
                        .await
            {
                let detail = err.to_string();
                if !Self::is_already_added_bucket_output(&detail) {
                    return Err(anyhow::anyhow!(
                        "Failed to add Scoop bucket '{b}': {}",
                        crate::provider::concise_error(&err)
                    ));
                }
            }
            format!("{b}/{pkg}")
        } else {
            pkg.to_string()
        };
        Self::run_streaming(vec!["install".into(), target], tx).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let (_, short_id) = validate_scoop_target(package_id)?;
        Self::run_streaming(vec!["update".into(), short_id.to_string()], tx).await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let (_, short_id) = validate_scoop_target(package_id)?;
        Self::run_streaming(vec!["uninstall".into(), short_id.to_string()], tx).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn scoop_list_updates_reports_explicit_unsupported() {
        let err = ScoopProvider::new().list_updates().await.unwrap_err();
        assert!(matches!(
            err.downcast_ref::<ProviderError>(),
            Some(ProviderError::Unsupported(_))
        ));
    }

    #[tokio::test]
    async fn scoop_install_rejects_flag_and_shell_injection() {
        let (tx, _rx) = mpsc::channel(4);
        let req = InstallRequest {
            package_id: "extras/app & calc.exe".into(),
            source: PackageSourceKind::Scoop,
            scope: altair_core::InstallScope::User,
            arch: altair_core::TargetArch::Auto,
            interactive: false,
            custom_location: None,
            custom_args: None,
            version: None,
        };
        let err = ScoopProvider::new().install(&req, tx).await.unwrap_err();
        assert!(matches!(
            err.downcast_ref::<ProviderError>(),
            Some(ProviderError::InvalidInput(_))
        ));
    }
}
