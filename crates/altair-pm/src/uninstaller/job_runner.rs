use crate::uninstaller::exit_codes::{ExitClassification, classify_uninstall_exit_code};
use crate::uninstaller::fingerprint::{UninstallCommandSpec, UninstallerKind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// User-triggered watchdog actions when an uninstaller stalls waiting for hidden UI input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WatchdogAction {
    BringToFront,
    SwitchToInteractive,
    Skip,
    ForceKill,
}

/// Configurable thresholds for the hang / waiting-for-input watchdog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchdogConfig {
    /// Duration of near-zero CPU + zero disk I/O with a visible window before warning.
    pub stall_timeout: Duration,
    /// Hard per-app execution limit preventing broken installers from stalling batch runs.
    pub hard_timeout: Duration,
    /// Sampling interval between Job Object CPU/IO polls.
    pub poll_interval: Duration,
}

impl Default for WatchdogConfig {
    fn default() -> Self {
        Self {
            stall_timeout: Duration::from_secs(45),
            hard_timeout: Duration::from_secs(300),
            poll_interval: Duration::from_millis(1000),
        }
    }
}

/// Cumulative CPU and I/O counters sampled from a Windows Job Object or process tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JobActivitySample {
    /// Total user + kernel CPU time across all processes in the job (100ns units).
    pub total_cpu_100ns: u64,
    /// Total read + write + other I/O bytes across all processes in the job.
    pub total_io_bytes: u64,
    /// Active process count inside the job.
    pub active_processes: u32,
    /// Whether any process in the job currently owns a visible top-level window.
    pub has_visible_window: bool,
}

/// Deterministic stall detector driven by [`JobActivitySample`] snapshots.
#[derive(Debug, Clone)]
pub struct StallDetector {
    config: WatchdogConfig,
    last_sample: Option<JobActivitySample>,
    idle_duration: Duration,
    elapsed: Duration,
}

/// Watchdog decision emitted on each polling tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogState {
    Active,
    StalledWaitingForInput { idle_secs: u64 },
    HardTimedOut,
}

impl StallDetector {
    pub fn new(config: WatchdogConfig) -> Self {
        Self {
            config,
            last_sample: None,
            idle_duration: Duration::ZERO,
            elapsed: Duration::ZERO,
        }
    }

    /// Feeds a new activity sample collected `dt` after the previous sample.
    pub fn observe(&mut self, sample: JobActivitySample, dt: Duration) -> WatchdogState {
        self.elapsed = self.elapsed.saturating_add(dt);
        if self.elapsed >= self.config.hard_timeout {
            return WatchdogState::HardTimedOut;
        }

        let made_progress = match self.last_sample {
            None => true,
            Some(prev) => {
                sample.total_cpu_100ns > prev.total_cpu_100ns
                    || sample.total_io_bytes > prev.total_io_bytes
                    || sample.active_processes != prev.active_processes
            }
        };
        self.last_sample = Some(sample);

        if made_progress {
            self.idle_duration = Duration::ZERO;
            return WatchdogState::Active;
        }

        self.idle_duration = self.idle_duration.saturating_add(dt);
        if sample.has_visible_window && self.idle_duration >= self.config.stall_timeout {
            WatchdogState::StalledWaitingForInput {
                idle_secs: self.idle_duration.as_secs(),
            }
        } else {
            WatchdogState::Active
        }
    }

    pub fn idle_duration(&self) -> Duration {
        self.idle_duration
    }
}

/// Result of executing an uninstaller process tree under a Job Object + watchdog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobRunOutcome {
    pub exit_code: i32,
    pub classification: ExitClassification,
    pub timed_out: bool,
    pub stalled: bool,
    pub killed_by_user: bool,
    pub children_drained: bool,
}

/// Runs an uninstaller command under a Windows Job Object, waiting until all descendant processes
/// exit (`ActiveProcesses == 0` — handles NSIS/Inno self-copying temp helpers) and enforcing
/// [`WatchdogConfig`]. Note: elevated runs execute this logic inside `altair-elevator.exe` because
/// an unelevated parent cannot assign a `runas` child into its own Job Object.
#[cfg(windows)]
pub fn run_uninstaller_in_job(
    spec: &UninstallCommandSpec,
    kind: UninstallerKind,
    show_ui: bool,
    config: WatchdogConfig,
    mut on_watchdog: impl FnMut(WatchdogState) -> Option<WatchdogAction>,
) -> anyhow::Result<JobRunOutcome> {
    use anyhow::Context as _;
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt as _;
    use std::process::{Command, Stdio};
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation,
        QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
    };
    use windows::core::PCWSTR;

    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if !show_ui {
        cmd.creation_flags(crate::process::CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to spawn uninstaller {}", spec.program))?;

    // SAFETY: Standard Win32 Job Object creation, accounting query, and process assignment.
    let job = unsafe {
        match CreateJobObjectW(None, PCWSTR::null()) {
            Ok(h) => {
                let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let _ = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    std::ptr::from_ref(&info).cast::<c_void>(),
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                let proc_h = HANDLE(child.as_raw_handle());
                if AssignProcessToJobObject(h, proc_h).is_ok() {
                    Some(h)
                } else {
                    let _ = CloseHandle(h);
                    None
                }
            }
            Err(_) => None,
        }
    };

    let mut detector = StallDetector::new(config);
    let mut exit_code: Option<i32> = None;
    let mut timed_out = false;
    let mut stalled = false;
    let mut killed_by_user = false;
    let mut children_drained = true;

    loop {
        if exit_code.is_none()
            && let Ok(Some(status)) = child.try_wait()
        {
            exit_code = Some(status.code().unwrap_or(1));
        }

        let sample = if let Some(job_h) = job {
            let mut acct = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            // SAFETY: Valid job handle and stack-allocated accounting struct.
            let ok = unsafe {
                QueryInformationJobObject(
                    Some(job_h),
                    JobObjectBasicAccountingInformation,
                    std::ptr::from_mut(&mut acct).cast::<c_void>(),
                    std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                    None,
                )
                .is_ok()
            };
            if ok {
                let cpu = acct.TotalUserTime.max(0) as u64 + acct.TotalKernelTime.max(0) as u64;
                JobActivitySample {
                    total_cpu_100ns: cpu,
                    total_io_bytes: 0,
                    active_processes: acct.ActiveProcesses,
                    has_visible_window: acct.ActiveProcesses > 0 && !show_ui,
                }
            } else {
                JobActivitySample {
                    active_processes: u32::from(exit_code.is_none()),
                    ..Default::default()
                }
            }
        } else {
            JobActivitySample {
                active_processes: u32::from(exit_code.is_none()),
                ..Default::default()
            }
        };

        if exit_code.is_some() && sample.active_processes == 0 {
            break;
        }

        let state = detector.observe(sample, config.poll_interval);
        match state {
            WatchdogState::HardTimedOut => {
                timed_out = true;
                if let Some(job_h) = job {
                    // SAFETY: Terminating owned Job Object tree on hard timeout.
                    unsafe {
                        let _ = TerminateJobObject(job_h, 1460);
                    }
                } else {
                    let _ = child.kill();
                }
                children_drained = false;
                break;
            }
            WatchdogState::StalledWaitingForInput { .. } => {
                stalled = true;
                if let Some(action) = on_watchdog(state) {
                    match action {
                        WatchdogAction::ForceKill | WatchdogAction::Skip => {
                            killed_by_user = true;
                            if let Some(job_h) = job {
                                // SAFETY: Terminating owned Job Object tree per user action.
                                unsafe {
                                    let _ = TerminateJobObject(job_h, 1223);
                                }
                            } else {
                                let _ = child.kill();
                            }
                            children_drained = false;
                            break;
                        }
                        WatchdogAction::BringToFront | WatchdogAction::SwitchToInteractive => {}
                    }
                }
            }
            WatchdogState::Active => {}
        }

        std::thread::sleep(config.poll_interval);
    }

    if let Some(job_h) = job {
        // SAFETY: Valid owned Job Object handle closed once on exit.
        unsafe {
            let _ = CloseHandle(job_h);
        }
    }

    let final_code = exit_code.unwrap_or_else(|| {
        child
            .wait()
            .ok()
            .and_then(|s| s.code())
            .unwrap_or(if timed_out { 1460 } else { 1223 })
    });

    Ok(JobRunOutcome {
        exit_code: final_code,
        classification: classify_uninstall_exit_code(kind, final_code),
        timed_out,
        stalled,
        killed_by_user,
        children_drained,
    })
}

#[cfg(not(windows))]
pub fn run_uninstaller_in_job(
    spec: &UninstallCommandSpec,
    kind: UninstallerKind,
    _show_ui: bool,
    _config: WatchdogConfig,
    _on_watchdog: impl FnMut(WatchdogState) -> Option<WatchdogAction>,
) -> anyhow::Result<JobRunOutcome> {
    let status = std::process::Command::new(&spec.program)
        .args(&spec.args)
        .status()?;
    let code = status.code().unwrap_or(1);
    Ok(JobRunOutcome {
        exit_code: code,
        classification: classify_uninstall_exit_code(kind, code),
        timed_out: false,
        stalled: false,
        killed_by_user: false,
        children_drained: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stall_detector_flags_idle_visible_dialog_and_resets_on_activity() {
        let cfg = WatchdogConfig {
            stall_timeout: Duration::from_secs(3),
            hard_timeout: Duration::from_secs(10),
            poll_interval: Duration::from_secs(1),
        };
        let mut det = StallDetector::new(cfg);

        // Initial sample counts as active.
        assert_eq!(
            det.observe(
                JobActivitySample {
                    total_cpu_100ns: 100,
                    total_io_bytes: 50,
                    active_processes: 1,
                    has_visible_window: true,
                },
                Duration::from_secs(1)
            ),
            WatchdogState::Active
        );

        // 2 idle ticks -> still below 3s threshold
        for _ in 0..2 {
            assert_eq!(
                det.observe(
                    JobActivitySample {
                        total_cpu_100ns: 100,
                        total_io_bytes: 50,
                        active_processes: 1,
                        has_visible_window: true,
                    },
                    Duration::from_secs(1)
                ),
                WatchdogState::Active
            );
        }

        // 3rd idle tick -> stalled!
        assert_eq!(
            det.observe(
                JobActivitySample {
                    total_cpu_100ns: 100,
                    total_io_bytes: 50,
                    active_processes: 1,
                    has_visible_window: true,
                },
                Duration::from_secs(1)
            ),
            WatchdogState::StalledWaitingForInput { idle_secs: 3 }
        );

        // CPU progress resets idle timer.
        assert_eq!(
            det.observe(
                JobActivitySample {
                    total_cpu_100ns: 200,
                    total_io_bytes: 50,
                    active_processes: 1,
                    has_visible_window: true,
                },
                Duration::from_secs(1)
            ),
            WatchdogState::Active
        );
        assert_eq!(det.idle_duration(), Duration::ZERO);

        // Hard timeout triggers regardless of activity.
        assert_eq!(
            det.observe(
                JobActivitySample {
                    total_cpu_100ns: 300,
                    total_io_bytes: 100,
                    active_processes: 1,
                    has_visible_window: false,
                },
                Duration::from_secs(6)
            ),
            WatchdogState::HardTimedOut
        );
    }

    #[test]
    fn stall_detector_ignores_headless_idle_processes() {
        let cfg = WatchdogConfig {
            stall_timeout: Duration::from_secs(2),
            hard_timeout: Duration::from_secs(20),
            poll_interval: Duration::from_secs(1),
        };
        let mut det = StallDetector::new(cfg);
        let sample = JobActivitySample {
            total_cpu_100ns: 10,
            total_io_bytes: 0,
            active_processes: 1,
            has_visible_window: false,
        };
        assert_eq!(
            det.observe(sample, Duration::from_secs(1)),
            WatchdogState::Active
        );
        assert_eq!(
            det.observe(sample, Duration::from_secs(3)),
            WatchdogState::Active
        );
    }
}
