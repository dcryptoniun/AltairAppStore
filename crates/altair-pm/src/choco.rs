use crate::process::{
    BoundedOutputTail, CREATE_NO_WINDOW, ChildJobGuard, MAX_CAPTURED_LOG_BYTES,
    join_pipe_reader_with_grace, strip_ansi_escapes, validate_package_identifier,
};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use altair_core::{InstalledApp, PackageSourceKind};
use anyhow::{Context, Result};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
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
        let out_tail_state = Arc::new(Mutex::new(BoundedOutputTail::new(
            MAX_CAPTURED_LOG_BYTES / 2,
        )));
        let out_tail_bg = Arc::clone(&out_tail_state);
        let tx_out = tx.clone();
        let out_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            while let Ok(n) = reader.read_until(b'\n', &mut buf).await {
                if n == 0 {
                    break;
                }
                let lossy = String::from_utf8_lossy(&buf);
                let stripped = strip_ansi_escapes(&lossy);
                let clean = stripped.trim();
                if !clean.is_empty() {
                    if let Ok(mut guard) = out_tail_bg.lock() {
                        guard.push(clean.to_string());
                    }
                    let _ = tx_out.send(ProgressEvent::LogLine(clean.to_string())).await;
                }
                buf.clear();
            }
        });
        let err_tail_state = Arc::new(Mutex::new(BoundedOutputTail::new(
            MAX_CAPTURED_LOG_BYTES / 2,
        )));
        let err_tail_bg = Arc::clone(&err_tail_state);
        let tx_err = tx.clone();
        let err_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut buf = Vec::new();
            while let Ok(n) = reader.read_until(b'\n', &mut buf).await {
                if n == 0 {
                    break;
                }
                let lossy = String::from_utf8_lossy(&buf);
                let stripped = strip_ansi_escapes(&lossy);
                let clean = stripped.trim();
                if !clean.is_empty() {
                    if let Ok(mut guard) = err_tail_bg.lock() {
                        guard.push(clean.to_string());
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
        let out_tail = out_tail_state
            .lock()
            .map(|mut g| std::mem::replace(&mut *g, BoundedOutputTail::new(1024)))
            .unwrap_or_else(|_| BoundedOutputTail::new(1024));
        let err_tail = err_tail_state
            .lock()
            .map(|mut g| std::mem::replace(&mut *g, BoundedOutputTail::new(1024)))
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

    fn requires_elevation(
        &self,
        _package_id: &str,
        _scope: Option<altair_core::InstallScope>,
    ) -> bool {
        true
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
                    update_source: None,
                    winget_id: None,
                    catalog_slug: None,
                    install_location: None,
                    uninstall_command: None,
                    quiet_uninstall_command: None,
                    registry_key_path: None,
                    bundle_provider_key: None,
                    windows_installer: false,
                    no_remove: false,
                    is_update: false,
                    is_64bit: None,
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
        let choco_exe = crate::tool_paths::resolve_choco_program();
        let mut cmd = Command::new(&choco_exe);
        cmd.args(["outdated", "-r", "--ignore-unfound"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = match cmd.output().await {
            Ok(out) => out,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(ProviderError::Unavailable("Chocolatey".into()).into());
            }
            Err(err) => return Err(err).context("Failed to invoke choco outdated"),
        };
        let stdout = String::from_utf8_lossy(&out.stdout);
        let updates = parse_choco_outdated_output(&stdout);
        if !out.status.success() && !(out.status.code() == Some(2) && !updates.is_empty()) {
            return Err(ProviderError::CommandFailed {
                program: "choco".into(),
                code: out.status.code(),
                summary: "Chocolatey outdated check failed".into(),
                detail: format!("{}\n{}", stdout, String::from_utf8_lossy(&out.stderr)),
            }
            .into());
        }
        Ok(updates)
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let id = validate_package_identifier(&req.package_id, "package ID")?;
        let mut args = vec!["install".into(), id, "-y".into(), "--no-progress".into()];
        if let Some(ver) = &req.version {
            let clean_ver = validate_package_identifier(ver, "version")?;
            args.push("--version".into());
            args.push(clean_ver);
        }
        if req.skip_hash_check {
            args.push("--ignore-checksums".into());
        }
        if let Some(extra) = &req.custom_args {
            let clean_extra = extra.trim();
            if !clean_extra.is_empty() && !clean_extra.chars().any(char::is_control) {
                args.push("--install-arguments".into());
                args.push(clean_extra.to_string());
            }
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

/// Parses `choco outdated -r` output (`name|currentVersion|availableVersion|pinned`), skipping pinned or up-to-date entries.
pub fn parse_choco_outdated_output(output: &str) -> Vec<PackageUpdateInfo> {
    let mut updates = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.is_empty() || !line.contains('|') {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() < 3 {
            continue;
        }
        let id = parts[0].trim();
        let current = parts[1].trim();
        let available = parts[2].trim();
        let pinned = parts
            .get(3)
            .is_some_and(|p| p.trim().eq_ignore_ascii_case("true"));
        if id.is_empty() || altair_core::is_placeholder_version(available) || pinned {
            continue;
        }
        let is_newer = altair_core::is_placeholder_version(current)
            || match altair_core::compare_versions_clean(current, available) {
                altair_core::VersionComparison::Newer => true,
                altair_core::VersionComparison::Older | altair_core::VersionComparison::Equal => {
                    false
                }
                altair_core::VersionComparison::Incomparable => {
                    !altair_core::versions_match_clean(current, available)
                }
            };
        if !is_newer {
            continue;
        }
        updates.push(PackageUpdateInfo {
            package_id: id.to_string(),
            name: id.to_string(),
            current_version: current.to_string(),
            available_version: available.to_string(),
            source: PackageSourceKind::Chocolatey,
        });
    }
    updates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_choco_outdated_pipe_delimited_fixture() {
        let raw = "Chocolatey v2.4.1\n7zip.install|24.08|24.09|false\ngit|2.46.0|2.47.1|false\ncurl|8.10.1|8.11.0|true\nsame|1.0.0|1.0.0|false\n";
        let updates = parse_choco_outdated_output(raw);
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].package_id, "7zip.install");
        assert_eq!(updates[0].current_version, "24.08");
        assert_eq!(updates[0].available_version, "24.09");
        assert_eq!(updates[0].source, PackageSourceKind::Chocolatey);
        assert_eq!(updates[1].package_id, "git");
    }

    #[test]
    fn choco_requires_uac_elevation() {
        assert!(
            ChocoProvider::new().requires_elevation("git", Some(altair_core::InstallScope::User))
        );
    }
}
