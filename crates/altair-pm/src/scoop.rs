use crate::powershell::resolve_powershell_exe;
use crate::process::{
    BoundedOutputTail, CREATE_NO_WINDOW, ChildJobGuard, MAX_CAPTURED_LOG_BYTES,
    join_pipe_reader_with_grace, strip_ansi_escapes, validate_scoop_target,
};
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use altair_core::{InstalledApp, PackageSourceKind};
use anyhow::{Context, Result};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

/// Scoop invocation mechanism separating direct PowerShell script execution from legacy shim fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ScoopCommand {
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

    pub(crate) fn resolve_command(prefer_pwsh7: bool) -> ScoopCommand {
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

    /// Timeout applied to every Scoop bucket git refresh (`scoop update`).
    pub const REFRESH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
    /// Minimum interval between automatic Scoop bucket refreshes (bypassed when `force == true`).
    pub const REFRESH_TTL: std::time::Duration = std::time::Duration::from_secs(30 * 60);

    pub(crate) fn should_refresh_buckets(
        last_refresh: Option<std::time::Instant>,
        now: std::time::Instant,
        ttl: std::time::Duration,
        force: bool,
    ) -> bool {
        force
            || match last_refresh {
                None => true,
                Some(prev) => now.saturating_duration_since(prev) >= ttl,
            }
    }

    fn last_refresh_slot() -> &'static Mutex<Option<std::time::Instant>> {
        static LAST_REFRESH: std::sync::OnceLock<Mutex<Option<std::time::Instant>>> =
            std::sync::OnceLock::new();
        LAST_REFRESH.get_or_init(|| Mutex::new(None))
    }

    /// Refreshes local Scoop bucket git clones only when stale (`>= 30 min`) or `force` is `true`.
    /// Returns `Ok(true)` when a refresh ran and succeeded, `Ok(false)` when skipped via TTL.
    pub async fn refresh_buckets_if_stale(force: bool) -> Result<bool> {
        let now = std::time::Instant::now();
        let last = Self::last_refresh_slot().lock().ok().and_then(|g| *g);
        if !Self::should_refresh_buckets(last, now, Self::REFRESH_TTL, force) {
            return Ok(false);
        }
        Self::refresh_buckets().await?;
        Ok(true)
    }

    /// Refreshes local Scoop bucket git clones (`scoop update` without package arguments)
    /// with a bounded 30-second timeout so stalled git remotes never hang scans.
    pub async fn refresh_buckets() -> Result<()> {
        let cmd_kind = Self::resolve_command(true);
        let mut cmd = Self::build_tokio_command(&cmd_kind, &["update".to_string()]);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let output = tokio::time::timeout(Self::REFRESH_TIMEOUT, cmd.output())
            .await
            .map_err(|_| {
                anyhow::anyhow!(
                    "Scoop bucket refresh timed out after {}s",
                    Self::REFRESH_TIMEOUT.as_secs()
                )
            })?
            .context("Failed to refresh Scoop buckets")?;
        if !output.status.success() {
            let err_clean = strip_ansi_escapes(&String::from_utf8_lossy(&output.stderr));
            let out_clean = strip_ansi_escapes(&String::from_utf8_lossy(&output.stdout));
            let reason = err_clean
                .lines()
                .rev()
                .chain(out_clean.lines().rev())
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("Scoop bucket refresh failed");
            return Err(ProviderError::CommandFailed {
                program: "scoop".into(),
                code: output.status.code(),
                summary: format!("Scoop bucket refresh failed: {reason}"),
                detail: format!("{out_clean}\n{err_clean}"),
            }
            .into());
        }
        if let Ok(mut guard) = Self::last_refresh_slot().lock() {
            *guard = Some(std::time::Instant::now());
        }
        Ok(())
    }

    /// Reads installed `<root>/apps/<app>/current/{manifest,install}.json` files and compares
    /// versions against local bucket manifests `<root>/buckets/<bucket>/bucket/<app>.json`.
    pub fn discover_updates_in_roots(roots: &[PathBuf]) -> Vec<PackageUpdateInfo> {
        Self::discover_updates_and_host_changes_in_roots(roots).0
    }

    /// Discovers `(package_id, old_host, new_host)` transitions for pending Scoop updates whose
    /// upstream download host changed between the installed manifest and the bucket manifest.
    pub fn discover_host_changes_in_roots(roots: &[PathBuf]) -> Vec<(String, String, String)> {
        Self::discover_updates_and_host_changes_in_roots(roots).1
    }

    /// Queries pending Scoop updates asynchronously for installer host changes.
    pub async fn list_host_changes(&self) -> Vec<(String, String, String)> {
        let custom = crate::tool_paths::get_tool_custom_paths();
        let env = crate::tool_paths::read_fresh_windows_env();
        let roots = crate::tool_paths::resolve_scoop_roots(custom.scoop.as_deref(), &env);
        tokio::task::spawn_blocking(move || Self::discover_host_changes_in_roots(&roots))
            .await
            .unwrap_or_default()
    }

    /// Extracts the primary download URL hostname from a Scoop JSON manifest.
    pub fn extract_scoop_manifest_host(manifest: &serde_json::Value) -> Option<String> {
        fn url_from_val(val: &serde_json::Value) -> Option<&str> {
            val.as_str()
                .or_else(|| val.as_array().and_then(|arr| arr.first()?.as_str()))
        }
        if let Some(url) = manifest.get("url").and_then(url_from_val)
            && let Some(host) = crate::winget::extract_url_host(url)
        {
            return Some(host);
        }
        for arch_key in ["64bit", "arm64", "32bit"] {
            if let Some(url) = manifest
                .get("architecture")
                .and_then(|a| a.get(arch_key))
                .and_then(|entry| entry.get("url"))
                .and_then(url_from_val)
                && let Some(host) = crate::winget::extract_url_host(url)
            {
                return Some(host);
            }
        }
        None
    }

    fn discover_updates_and_host_changes_in_roots(
        roots: &[PathBuf],
    ) -> (Vec<PackageUpdateInfo>, Vec<(String, String, String)>) {
        let mut updates = Vec::new();
        let mut host_changes = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for root in roots {
            let apps_dir = root.join("apps");
            let Ok(entries) = std::fs::read_dir(&apps_dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let app_dir = entry.path();
                if !app_dir.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.eq_ignore_ascii_case("scoop") || !seen.insert(name.to_ascii_lowercase()) {
                    continue;
                }

                let current_dir = app_dir.join("current");
                let Ok(manifest_raw) = std::fs::read_to_string(current_dir.join("manifest.json"))
                else {
                    continue;
                };
                let Ok(manifest_json) = serde_json::from_str::<serde_json::Value>(&manifest_raw)
                else {
                    continue;
                };
                let Some(current_version) = manifest_json
                    .get("version")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                if current_version.eq_ignore_ascii_case("nightly") {
                    continue;
                }

                let install_json = std::fs::read_to_string(current_dir.join("install.json"))
                    .ok()
                    .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok());
                if install_json
                    .as_ref()
                    .and_then(|v| v.get("hold"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    continue;
                }
                let bucket = install_json
                    .as_ref()
                    .and_then(|v| v.get("bucket"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| {
                        !s.is_empty() && !s.contains("..") && !s.contains('/') && !s.contains('\\')
                    })
                    .unwrap_or("main");

                let bucket_manifest_path = roots
                    .iter()
                    .map(|r| {
                        r.join("buckets")
                            .join(bucket)
                            .join("bucket")
                            .join(format!("{name}.json"))
                    })
                    .find(|p| p.is_file());
                let Some(bucket_path) = bucket_manifest_path else {
                    continue;
                };
                let Ok(bucket_raw) = std::fs::read_to_string(&bucket_path) else {
                    continue;
                };
                let Ok(bucket_json) = serde_json::from_str::<serde_json::Value>(&bucket_raw) else {
                    continue;
                };
                let Some(available_version) = bucket_json
                    .get("version")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };

                let is_update = !altair_core::is_placeholder_version(available_version)
                    && (altair_core::is_placeholder_version(current_version)
                        || match altair_core::compare_versions_clean(
                            current_version,
                            available_version,
                        ) {
                            altair_core::VersionComparison::Newer => true,
                            altair_core::VersionComparison::Older
                            | altair_core::VersionComparison::Equal => false,
                            altair_core::VersionComparison::Incomparable => {
                                !altair_core::versions_match_clean(
                                    current_version,
                                    available_version,
                                )
                            }
                        });
                if is_update {
                    if let (Some(old_host), Some(new_host)) = (
                        Self::extract_scoop_manifest_host(&manifest_json),
                        Self::extract_scoop_manifest_host(&bucket_json),
                    ) && !old_host.eq_ignore_ascii_case(&new_host)
                    {
                        host_changes.push((name.clone(), old_host, new_host));
                    }
                    updates.push(PackageUpdateInfo {
                        package_id: name.clone(),
                        name,
                        current_version: current_version.to_string(),
                        available_version: available_version.to_string(),
                        source: PackageSourceKind::Scoop,
                    });
                }
            }
        }
        (updates, host_changes)
    }
}

impl PackageProvider for ScoopProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::Scoop
    }

    fn requires_elevation(
        &self,
        _package_id: &str,
        _scope: Option<altair_core::InstallScope>,
    ) -> bool {
        // Standard Scoop installs live in `%USERPROFILE%\scoop`; elevating them breaks user shims/buckets.
        false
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
                    update_source: None,
                    winget_id: None,
                    catalog_slug: None,
                    install_location: Some(path.to_string_lossy().into_owned()),
                    uninstall_command: None,
                    quiet_uninstall_command: None,
                    registry_key_path: None,
                    bundle_provider_key: None,
                    windows_installer: false,
                    no_remove: false,
                    is_update: false,
                    is_64bit: None,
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
        let custom = crate::tool_paths::get_tool_custom_paths();
        let env = crate::tool_paths::read_fresh_windows_env();
        let roots = crate::tool_paths::resolve_scoop_roots(custom.scoop.as_deref(), &env);
        let updates = tokio::task::spawn_blocking(move || Self::discover_updates_in_roots(&roots))
            .await
            .unwrap_or_default();
        Ok(updates)
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let (bucket, pkg) = validate_scoop_target(&req.package_id)?;
        let target = if let Some(b) = bucket {
            let custom = crate::tool_paths::get_tool_custom_paths();
            let env = crate::tool_paths::read_fresh_windows_env();
            let roots = crate::tool_paths::resolve_scoop_roots(custom.scoop.as_deref(), &env);
            let bucket_exists = roots.iter().any(|r| r.join("buckets").join(b).is_dir());
            if !b.eq_ignore_ascii_case("main")
                && !bucket_exists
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
        let mut args = vec!["install".into(), target];
        match req.arch {
            altair_core::TargetArch::X64 => {
                args.push("--arch".into());
                args.push("64bit".into());
            }
            altair_core::TargetArch::Arm64 => {
                args.push("--arch".into());
                args.push("arm64".into());
            }
            altair_core::TargetArch::X86 => {
                args.push("--arch".into());
                args.push("32bit".into());
            }
            altair_core::TargetArch::Auto => {}
        }
        if req.skip_hash_check {
            args.push("--skip-hash-check".into());
        }
        Self::run_streaming(args, tx).await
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

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let unique = format!(
                "altair_{prefix}_{}_{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            );
            let dir = std::env::temp_dir().join(unique);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn scoop_discover_updates_compares_installed_and_bucket_manifests() {
        let root_guard = TempDirGuard::new("scoop_upd");
        let root = &root_guard.0;

        let make_app = |app: &str, inst_ver: &str, bucket: &str, hold: bool, avail_ver: &str| {
            let cur = root.join("apps").join(app).join("current");
            std::fs::create_dir_all(&cur).unwrap();
            std::fs::write(
                cur.join("manifest.json"),
                format!(r#"{{"version":"{inst_ver}"}}"#),
            )
            .unwrap();
            std::fs::write(
                cur.join("install.json"),
                format!(r#"{{"bucket":"{bucket}","hold":{hold}}}"#),
            )
            .unwrap();

            let bucket_dir = root.join("buckets").join(bucket).join("bucket");
            std::fs::create_dir_all(&bucket_dir).unwrap();
            std::fs::write(
                bucket_dir.join(format!("{app}.json")),
                format!(r#"{{"version":"{avail_ver}"}}"#),
            )
            .unwrap();
        };

        make_app("ripgrep", "14.1.0", "main", false, "14.1.1");
        make_app("fd", "10.2.0", "main", false, "10.2.0");
        make_app("heldapp", "1.0.0", "extras", true, "2.0.0");

        let updates = ScoopProvider::discover_updates_in_roots(std::slice::from_ref(root));
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].package_id, "ripgrep");
        assert_eq!(updates[0].current_version, "14.1.0");
        assert_eq!(updates[0].available_version, "14.1.1");
        assert_eq!(updates[0].source, PackageSourceKind::Scoop);
    }

    #[test]
    fn scoop_never_requires_uac_elevation() {
        let p = ScoopProvider::new();
        assert!(!p.requires_elevation("ripgrep", Some(altair_core::InstallScope::User)));
        assert!(!p.requires_elevation("ripgrep", Some(altair_core::InstallScope::Machine)));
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
            skip_hash_check: false,
            prefer_portable: false,
        };
        let err = ScoopProvider::new().install(&req, tx).await.unwrap_err();
        assert!(matches!(
            err.downcast_ref::<ProviderError>(),
            Some(ProviderError::InvalidInput(_))
        ));
    }

    #[test]
    fn scoop_discover_host_changes_flags_changed_installer_host() {
        let root_guard = TempDirGuard::new("scoop_host_chg");
        let root = &root_guard.0;

        let cur = root.join("apps").join("python").join("current");
        std::fs::create_dir_all(&cur).unwrap();
        std::fs::write(
            cur.join("manifest.json"),
            r#"{"version":"3.15.1","architecture":{"64bit":{"url":"https://github.com/python/releases/3.15.1.zip"}}}"#,
        )
        .unwrap();
        std::fs::write(cur.join("install.json"), r#"{"bucket":"main"}"#).unwrap();

        let bucket_dir = root.join("buckets").join("main").join("bucket");
        std::fs::create_dir_all(&bucket_dir).unwrap();
        std::fs::write(
            bucket_dir.join("python.json"),
            r#"{"version":"3.15.2","architecture":{"64bit":{"url":"https://download.microsoft.com/python/3.15.2.zip"}}}"#,
        )
        .unwrap();

        let changes = ScoopProvider::discover_host_changes_in_roots(std::slice::from_ref(root));
        assert_eq!(
            changes,
            vec![(
                "python".to_string(),
                "github.com".to_string(),
                "download.microsoft.com".to_string()
            )]
        );
    }

    #[test]
    fn should_refresh_buckets_respects_ttl_and_force() {
        let now = std::time::Instant::now();
        let ttl = ScoopProvider::REFRESH_TTL;
        assert!(ScoopProvider::should_refresh_buckets(None, now, ttl, false));
        assert!(!ScoopProvider::should_refresh_buckets(
            Some(now),
            now + std::time::Duration::from_secs(60),
            ttl,
            false
        ));
        assert!(ScoopProvider::should_refresh_buckets(
            Some(now),
            now + std::time::Duration::from_secs(60),
            ttl,
            true
        ));
        assert!(ScoopProvider::should_refresh_buckets(
            Some(now),
            now + ttl,
            ttl,
            false
        ));
    }
}
