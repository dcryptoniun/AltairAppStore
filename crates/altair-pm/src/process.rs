use crate::provider::ProviderError;
use anyhow::Result;
use std::collections::VecDeque;
use tokio::process::Child;

/// Windows process creation flag suppressing transient console windows.
#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Lowers the calling thread's scheduling priority to `BELOW_NORMAL` on Windows so
/// background maintenance scans never compete with UI rendering, WinGet, or network I/O.
#[cfg(windows)]
pub fn lower_current_thread_priority() {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };
    // SAFETY: `GetCurrentThread` returns a pseudo-handle valid for the calling thread.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

#[cfg(not(windows))]
pub fn lower_current_thread_priority() {}

/// Spawns a dedicated low-priority background OS thread outside Tokio's `spawn_blocking`
/// pool so heavy disk/PowerShell maintenance scans never starve other app operations.
pub fn spawn_low_priority_blocking<T, F>(
    thread_name: &'static str,
    f: F,
) -> tokio::sync::oneshot::Receiver<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (tx, rx) = tokio::sync::oneshot::channel();
    let _ = std::thread::Builder::new()
        .name(thread_name.to_string())
        .spawn(move || {
            lower_current_thread_priority();
            let _ = tx.send(f());
        });
    rx
}

/// Maximum total captured stdout/stderr tail retained per provider command (`192 KiB`).
pub const MAX_CAPTURED_LOG_BYTES: usize = 192 * 1024;

/// Bounded FIFO line buffer that preserves the most recent output lines within `max_bytes`.
#[derive(Debug, Default)]
pub struct BoundedOutputTail {
    lines: VecDeque<String>,
    total_bytes: usize,
    max_bytes: usize,
}

impl BoundedOutputTail {
    pub fn new(max_bytes: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            total_bytes: 0,
            max_bytes: max_bytes.max(1024),
        }
    }

    pub fn push(&mut self, line: String) {
        let len = line.len().saturating_add(1);
        while self.total_bytes.saturating_add(len) > self.max_bytes {
            let Some(oldest) = self.lines.pop_front() else {
                break;
            };
            self.total_bytes = self.total_bytes.saturating_sub(oldest.len() + 1);
        }
        self.total_bytes = self.total_bytes.saturating_add(len);
        self.lines.push_back(line);
    }

    pub fn last_line(&self) -> Option<&str> {
        self.lines.back().map(String::as_str)
    }

    /// Returns all lines concatenated with newlines.
    pub fn join(&self) -> String {
        self.lines.iter().cloned().collect::<Vec<_>>().join("\n")
    }
}

/// Awaits a stdout/stderr streaming task briefly after the parent child exits so pipe
/// buffers drain cleanly without hanging if a launched installer child keeps pipe handles open.
pub(crate) async fn join_pipe_reader_with_grace(
    mut handle: tokio::task::JoinHandle<()>,
    grace_ms: u64,
) {
    if tokio::time::timeout(std::time::Duration::from_millis(grace_ms), &mut handle)
        .await
        .is_err()
    {
        handle.abort();
    }
}

/// Validates package identifiers, versions, and buckets against flag injection (`-`, `/`)
/// and shell metacharacters across WinGet, Scoop, Chocolatey, and GitHub providers.
pub fn validate_package_identifier(raw: &str, field_name: &str) -> Result<String, ProviderError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ProviderError::InvalidInput(format!(
            "{field_name} cannot be empty"
        )));
    }
    if trimmed.starts_with('-') || trimmed.starts_with('/') {
        return Err(ProviderError::InvalidInput(format!(
            "{field_name} cannot start with '-' or '/'"
        )));
    }
    let allow_msix_prefix = trimmed.len() > 5
        && trimmed[..5].eq_ignore_ascii_case("msix\\")
        && !trimmed[5..].contains('\\')
        && !trimmed[5..].contains("..");
    let tail_to_check = if allow_msix_prefix {
        &trimmed[5..]
    } else {
        trimmed
    };
    if tail_to_check.chars().any(|c| {
        c.is_control()
            || c.is_whitespace()
            || matches!(
                c,
                '&' | '|' | ';' | '<' | '>' | '`' | '$' | '(' | ')' | '%' | '"' | '\'' | '\\'
            )
    }) {
        return Err(ProviderError::InvalidInput(format!(
            "{field_name} contains disallowed characters"
        )));
    }
    Ok(trimmed.to_string())
}

/// Strict allowlist check for Scoop bucket/package targets (`package` or `bucket/package`).
pub fn validate_scoop_target(raw: &str) -> Result<(Option<&str>, &str), ProviderError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.starts_with('/') {
        return Err(ProviderError::InvalidInput(
            "Scoop package identifier is invalid".into(),
        ));
    }
    let valid_segment = |seg: &str| -> bool {
        let mut chars = seg.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        first.is_ascii_alphanumeric()
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };

    if let Some((bucket, pkg)) = trimmed.split_once('/') {
        if pkg.contains('/') || !valid_segment(bucket) || !valid_segment(pkg) {
            return Err(ProviderError::InvalidInput(format!(
                "Invalid Scoop bucket/package '{trimmed}'"
            )));
        }
        Ok((Some(bucket), pkg))
    } else if valid_segment(trimmed) {
        Ok((None, trimmed))
    } else {
        Err(ProviderError::InvalidInput(format!(
            "Invalid Scoop package '{trimmed}'"
        )))
    }
}

/// Strips ANSI CSI/OSC escape sequences and trailing `\r` artifacts from provider console output.
pub fn strip_ansi_escapes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else if ch != '\r' {
            out.push(ch);
        }
    }
    out
}

/// Windows Job Object handle configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
/// Dropping this guard terminates the attached child process tree automatically.
#[cfg(windows)]
pub struct ChildJobGuard {
    handle: windows::Win32::Foundation::HANDLE,
}

#[cfg(not(windows))]
pub struct ChildJobGuard;

#[cfg(windows)]
// SAFETY: Win32 Job Object handle can be sent across async boundaries and closed once on drop.
unsafe impl Send for ChildJobGuard {}

#[cfg(windows)]
impl ChildJobGuard {
    pub fn attach(child: &Child) -> Option<Self> {
        use std::ffi::c_void;
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject,
        };
        use windows::core::PCWSTR;

        let raw_proc = child.raw_handle()?;
        // SAFETY: Creating an unnamed local Win32 Job Object and assigning child PID on Windows.
        unsafe {
            let Ok(job) = CreateJobObjectW(None, PCWSTR::null()) else {
                return None;
            };
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set_res = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&info).cast::<c_void>(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if set_res.is_err() {
                let _ = CloseHandle(job);
                return None;
            }
            let proc_handle = HANDLE(raw_proc);
            if let Err(err) = AssignProcessToJobObject(job, proc_handle) {
                tracing::warn!("AssignProcessToJobObject failed (OS fallback kill active): {err}");
                let _ = CloseHandle(job);
                return None;
            }
            Some(Self { handle: job })
        }
    }
}

#[cfg(not(windows))]
impl ChildJobGuard {
    pub fn attach(_child: &Child) -> Option<Self> {
        None
    }
}

#[cfg(windows)]
impl Drop for ChildJobGuard {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        if !self.handle.is_invalid() {
            // SAFETY: Valid Win32 Job Object handle owned exclusively by this guard.
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(not(windows))]
impl Drop for ChildJobGuard {
    fn drop(&mut self) {}
}

/// Runs a package-manager command with `ChildJobGuard`, `CREATE_NO_WINDOW`, bounded stdout/stderr
/// log retention, ANSI stripping, and streaming `ProgressEvent::LogLine` emission.
pub async fn run_streaming_provider_command(
    program: &std::path::Path,
    args: &[String],
    fresh_path: Option<&str>,
    log_prefix: &str,
    tx: &tokio::sync::mpsc::Sender<crate::provider::ProgressEvent>,
    timeout: std::time::Duration,
) -> Result<(std::process::ExitStatus, BoundedOutputTail)> {
    run_streaming_provider_command_with_env(program, args, fresh_path, &[], log_prefix, tx, timeout)
        .await
}

/// Same as `run_streaming_provider_command`, passing extra validated environment variables
/// to the child process so PowerShell scripts never need string interpolation.
pub(crate) async fn run_streaming_provider_command_with_env(
    program: &std::path::Path,
    args: &[String],
    fresh_path: Option<&str>,
    extra_env: &[(&str, &str)],
    log_prefix: &str,
    tx: &tokio::sync::mpsc::Sender<crate::provider::ProgressEvent>,
    timeout: std::time::Duration,
) -> Result<(std::process::ExitStatus, BoundedOutputTail)> {
    use anyhow::Context as _;
    use std::process::Stdio;
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::process::Command;

    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(p) = fresh_path
        && !p.trim().is_empty()
    {
        cmd.env("PATH", p);
    }
    for &(k, v) in extra_env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to spawn {}", program.display()))?;
    let _job = ChildJobGuard::attach(&child);

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (line_tx, mut line_rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    let out_task = stdout.map(|s| {
        let ltx = line_tx.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(s).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let _ = ltx.send(line);
            }
        })
    });
    let err_task = stderr.map(|s| {
        let ltx = line_tx.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(s).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let _ = ltx.send(line);
            }
        })
    });
    drop(line_tx);

    let mut tail = BoundedOutputTail::new(MAX_CAPTURED_LOG_BYTES);
    let collect_fut = async {
        while let Some(raw_line) = line_rx.recv().await {
            let clean = strip_ansi_escapes(&raw_line).trim().to_string();
            if !clean.is_empty() {
                let _ = tx
                    .send(crate::provider::ProgressEvent::LogLine(format!(
                        "[{log_prefix}] {clean}"
                    )))
                    .await;
                tail.push(clean);
            }
        }
        child.wait().await
    };

    let status = match tokio::time::timeout(timeout, collect_fut).await {
        Ok(res) => res.with_context(|| format!("Failed waiting for {}", program.display()))?,
        Err(_) => {
            let _ = child.kill().await;
            return Err(ProviderError::CommandFailed {
                program: program.to_string_lossy().into_owned(),
                code: None,
                summary: format!(
                    "{log_prefix} command timed out after {}s",
                    timeout.as_secs()
                ),
                detail: tail.join(),
            }
            .into());
        }
    };

    if let Some(h) = out_task {
        join_pipe_reader_with_grace(h, 500).await;
    }
    if let Some(h) = err_task {
        join_pipe_reader_with_grace(h, 500).await;
    }

    Ok((status, tail))
}

/// Runs a streaming provider command and maps non-zero exits into a contextual error.
pub(crate) async fn run_streaming_checked(
    program: &std::path::Path,
    args: &[String],
    fresh_path: Option<&str>,
    log_prefix: &str,
    tx: &tokio::sync::mpsc::Sender<crate::provider::ProgressEvent>,
    timeout: std::time::Duration,
) -> Result<()> {
    run_streaming_checked_with_env(program, args, fresh_path, &[], log_prefix, tx, timeout).await
}

pub(crate) async fn run_streaming_checked_with_env(
    program: &std::path::Path,
    args: &[String],
    fresh_path: Option<&str>,
    extra_env: &[(&str, &str)],
    log_prefix: &str,
    tx: &tokio::sync::mpsc::Sender<crate::provider::ProgressEvent>,
    timeout: std::time::Duration,
) -> Result<()> {
    let (status, tail) = run_streaming_provider_command_with_env(
        program, args, fresh_path, extra_env, log_prefix, tx, timeout,
    )
    .await?;
    if status.success() {
        return Ok(());
    }
    let detail_line = tail
        .last_line()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| format!(": {line}"))
        .unwrap_or_default();
    let summary = format!("{log_prefix} exited with {status}{detail_line}");
    Err(ProviderError::CommandFailed {
        program: log_prefix.to_string(),
        code: status.code(),
        summary,
        detail: tail.join(),
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_flag_injection_and_shell_metachars() {
        assert!(validate_package_identifier("--force", "package ID").is_err());
        assert!(validate_package_identifier("/quiet", "package ID").is_err());
        assert!(validate_package_identifier("Git.Git & calc.exe", "package ID").is_err());
        assert!(validate_package_identifier("Git.Git|echo", "package ID").is_err());
        assert!(validate_package_identifier("Git.Git;whoami", "package ID").is_err());
        assert!(validate_package_identifier("Git.Git", "package ID").is_ok());
        assert!(validate_package_identifier("extras/pwsh", "package ID").is_ok());
        assert!(
            validate_package_identifier(
                "MSIX\\Microsoft.AV1VideoExtension_2.0.35.0_x64__8wekyb3d8bbwe",
                "package ID"
            )
            .is_ok()
        );
        assert!(validate_package_identifier("ARP\\Machine\\X64\\Foo", "package ID").is_err());
        assert!(validate_package_identifier("MSIX\\..\\escape", "package ID").is_err());
        assert!(validate_package_identifier("MSIX\\nested\\bad", "package ID").is_err());
    }

    #[test]
    fn validates_scoop_targets_strictly() {
        assert_eq!(validate_scoop_target("ripgrep").unwrap(), (None, "ripgrep"));
        assert_eq!(
            validate_scoop_target("extras/obs-studio").unwrap(),
            (Some("extras"), "obs-studio")
        );
        assert!(validate_scoop_target("--global").is_err());
        assert!(validate_scoop_target("extras/a/b").is_err());
        assert!(validate_scoop_target("extras/obs & calc").is_err());
        assert!(validate_scoop_target("main/7zip%PATH%").is_err());
    }

    #[test]
    fn bounded_output_tail_evicts_oldest_lines() {
        let mut tail = BoundedOutputTail::new(1024);
        for i in 0..100 {
            tail.push(format!("line-{i:04}-payload-0123456789abcdef"));
        }
        assert!(tail.total_bytes <= 1024);
        assert!(tail.last_line().unwrap().starts_with("line-0099"));
    }

    #[test]
    fn strips_ansi_color_and_osc_sequences() {
        let raw = "\x1b[32mUpdating\x1b[0m \x1b]0;Scoop\x07ripgrep (14.1.0 -> 14.1.1)\r\n";
        assert_eq!(
            strip_ansi_escapes(raw),
            "Updating ripgrep (14.1.0 -> 14.1.1)\n"
        );
    }
}
