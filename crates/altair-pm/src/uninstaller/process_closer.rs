use altair_core::InstalledApp;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use crate::guards::{
    CloseProcessOutcome, close_processes_gracefully_then_force, matched_running_processes,
    running_process_names,
};

/// A process holding an open lock on a target file or directory, reported by Windows Restart Manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockingProcessInfo {
    pub pid: u32,
    pub app_name: String,
    pub service_short_name: Option<String>,
    pub restartable: bool,
}

/// Combined pre-uninstall check summarizing both running app executables and Restart Manager file locks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunningLockReport {
    pub matched_process_stems: Vec<String>,
    pub locking_processes: Vec<LockingProcessInfo>,
}

impl RunningLockReport {
    pub fn has_conflicts(&self) -> bool {
        !self.matched_process_stems.is_empty() || !self.locking_processes.is_empty()
    }
}

/// Inspects running process stems (reusing `guards.rs`) and Windows Restart Manager file locks
/// inside `app.install_location` before uninstalling or deleting leftover paths.
pub fn inspect_app_running_and_locks(
    app: &InstalledApp,
    extra_paths: &[PathBuf],
) -> RunningLockReport {
    let procs = running_process_names();
    let matched_process_stems = matched_running_processes(app, &procs);

    let mut lock_targets: Vec<PathBuf> = extra_paths.to_vec();
    if let Some(loc) = app.install_location.as_deref() {
        let p = PathBuf::from(loc);
        if p.is_file() {
            lock_targets.push(p);
        } else if p.is_dir()
            && let Ok(entries) = std::fs::read_dir(&p)
        {
            for entry in entries.take(24).flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("dll"))
                {
                    lock_targets.push(path);
                }
            }
        }
    }

    let locking_processes = find_locking_processes(&lock_targets);
    RunningLockReport {
        matched_process_stems,
        locking_processes,
    }
}

/// Queries the Windows Restart Manager API (`RmStartSession` / `RmRegisterResources` / `RmGetList`)
/// to identify processes holding open handles on `target_files` (works without Administrator rights).
#[cfg(windows)]
pub fn find_locking_processes(target_files: &[PathBuf]) -> Vec<LockingProcessInfo> {
    use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS};
    use windows::Win32::System::RestartManager::{
        CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
        RmStartSession,
    };
    use windows::core::{PCWSTR, PWSTR};

    let files: Vec<Vec<u16>> = target_files
        .iter()
        .filter(|p| p.is_file())
        .take(64)
        .map(|p| {
            p.as_os_str()
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect()
        })
        .collect();
    if files.is_empty() {
        return Vec::new();
    }

    let mut session = 0u32;
    let mut key = [0u16; (CCH_RM_SESSION_KEY as usize) + 1];
    // SAFETY: Standard Win32 Restart Manager session lifecycle with properly sized key buffer.
    let start_rc = unsafe { RmStartSession(&mut session, Some(0), PWSTR(key.as_mut_ptr())) };
    if start_rc != ERROR_SUCCESS {
        return Vec::new();
    }

    let mut result = Vec::new();
    let ptrs: Vec<PCWSTR> = files.iter().map(|f| PCWSTR(f.as_ptr())).collect();
    // SAFETY: `ptrs` remain valid for the duration of `RmRegisterResources`.
    let reg_rc = unsafe { RmRegisterResources(session, Some(&ptrs), None, None) };
    if reg_rc == ERROR_SUCCESS {
        let mut needed = 0u32;
        let mut count = 0u32;
        let mut reason = 0u32;
        // SAFETY: Query required buffer size first.
        let rc = unsafe { RmGetList(session, &mut needed, &mut count, None, &mut reason) };
        if rc == ERROR_MORE_DATA && needed > 0 {
            let cap = (needed as usize).min(64);
            let mut infos = vec![RM_PROCESS_INFO::default(); cap];
            count = cap as u32;
            // SAFETY: `infos` holds `count` properly initialized `RM_PROCESS_INFO` elements.
            let rc2 = unsafe {
                RmGetList(
                    session,
                    &mut needed,
                    &mut count,
                    Some(infos.as_mut_ptr()),
                    &mut reason,
                )
            };
            if rc2 == ERROR_SUCCESS {
                for info in infos.into_iter().take(count as usize) {
                    let app_len = info
                        .strAppName
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(info.strAppName.len());
                    let svc_len = info
                        .strServiceShortName
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(info.strServiceShortName.len());
                    let svc = String::from_utf16_lossy(&info.strServiceShortName[..svc_len])
                        .trim()
                        .to_string();
                    result.push(LockingProcessInfo {
                        pid: info.Process.dwProcessId,
                        app_name: String::from_utf16_lossy(&info.strAppName[..app_len])
                            .trim()
                            .to_string(),
                        service_short_name: (!svc.is_empty()).then_some(svc),
                        restartable: info.bRestartable.as_bool(),
                    });
                }
            }
        }
    }

    // SAFETY: Always close the Restart Manager session handle.
    unsafe {
        let _ = RmEndSession(session);
    }
    result
}

#[cfg(not(windows))]
pub fn find_locking_processes(_target_files: &[PathBuf]) -> Vec<LockingProcessInfo> {
    Vec::new()
}
