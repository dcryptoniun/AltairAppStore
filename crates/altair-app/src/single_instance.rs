#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};

/// Returns `(mutex_name, tray_class_name, tray_window_title, show_window_msg_name)` scoped per build profile.
pub const fn profile_ipc_names(
    debug_profile: bool,
) -> (&'static str, &'static str, &'static str, &'static str) {
    if debug_profile {
        (
            "Local\\AltairAppStoreDev_SingleInstance",
            "AltairDevTrayWindowClass",
            "Altair Dev Tray",
            "AltairAppStoreDev_ShowWindow",
        )
    } else {
        (
            "Local\\AltairAppStore_SingleInstance",
            "AltairTrayWindowClass",
            "Altair Tray",
            "AltairAppStore_ShowWindow",
        )
    }
}

pub const SINGLE_INSTANCE_MUTEX_NAME: &str = profile_ipc_names(cfg!(debug_assertions)).0;
pub const TRAY_WINDOW_CLASS_NAME: &str = profile_ipc_names(cfg!(debug_assertions)).1;
pub const TRAY_WINDOW_TITLE: &str = profile_ipc_names(cfg!(debug_assertions)).2;
pub const SHOW_WINDOW_MSG_NAME: &str = profile_ipc_names(cfg!(debug_assertions)).3;

/// Kernel-backed single-instance mutex guard kept alive for the lifetime of the GUI process.
#[cfg(windows)]
pub struct SingleInstanceGuard {
    handle: HANDLE,
}

#[cfg(not(windows))]
pub struct SingleInstanceGuard;

#[cfg(windows)]
// SAFETY: Win32 mutex handles are kernel objects safe to close on the owning `main` stack teardown.
unsafe impl Send for SingleInstanceGuard {}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            // SAFETY: Valid Win32 handle owned exclusively by this guard.
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

/// Outcome of probing Altair's per-profile single-instance mutex.
pub enum AcquireOutcome {
    Primary(SingleInstanceGuard),
    DuplicateRunning,
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Attempts to acquire the profile-scoped GUI single-instance mutex.
///
/// When `wait_for_relaunch` is true (elevated/self-update handoff), waits briefly for the
/// previous instance to exit and release the mutex before deciding it is still active.
#[cfg(windows)]
pub fn acquire_single_instance(wait_for_relaunch: bool) -> AcquireOutcome {
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::PCWSTR;

    let wide = to_wide_null(SINGLE_INSTANCE_MUTEX_NAME);
    let max_attempts = if wait_for_relaunch { 60 } else { 1 };

    for attempt in 0..max_attempts {
        // SAFETY: Valid null-terminated UTF-16 mutex name.
        let res = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) };
        let err = unsafe { GetLastError() };
        match res {
            Ok(handle) => {
                if err == ERROR_ALREADY_EXISTS {
                    // SAFETY: Close duplicate handle reference immediately without owning lock.
                    unsafe {
                        let _ = CloseHandle(handle);
                    }
                    if attempt + 1 < max_attempts {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        continue;
                    }
                    return AcquireOutcome::DuplicateRunning;
                }
                return AcquireOutcome::Primary(SingleInstanceGuard { handle });
            }
            Err(_) => {
                // Fail-open if mutex creation is denied so Altair remains launchable.
                return AcquireOutcome::Primary(SingleInstanceGuard {
                    handle: HANDLE::default(),
                });
            }
        }
    }

    AcquireOutcome::DuplicateRunning
}

#[cfg(not(windows))]
pub fn acquire_single_instance(_wait_for_relaunch: bool) -> AcquireOutcome {
    AcquireOutcome::Primary(SingleInstanceGuard)
}

/// Non-intrusive check used by headless `--background-check` passes to skip duplicate work
/// if a GUI instance of the same build profile is already running.
#[cfg(windows)]
pub fn is_gui_instance_running() -> bool {
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_ACCESS_RIGHTS};
    use windows::core::PCWSTR;

    let wide = to_wide_null(SINGLE_INSTANCE_MUTEX_NAME);
    // `SYNCHRONIZE` right (`0x0010_0000`) queries existence without taking ownership.
    // SAFETY: Valid null-terminated UTF-16 mutex name.
    if let Ok(handle) = unsafe {
        OpenMutexW(
            SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000),
            false,
            PCWSTR(wide.as_ptr()),
        )
    } {
        // SAFETY: Close probe handle immediately.
        unsafe {
            let _ = CloseHandle(handle);
        }
        return true;
    }
    false
}

#[cfg(not(windows))]
pub fn is_gui_instance_running() -> bool {
    false
}

/// Returns the profile-scoped handoff file used to pass validated `altair://` URIs
/// from a second process invocation into the already-running GUI instance.
pub fn pending_uri_file_path() -> std::path::PathBuf {
    let filename = if cfg!(debug_assertions) {
        "altair-dev-pending-uri.txt"
    } else {
        "altair-pending-uri.txt"
    };
    std::env::temp_dir().join(filename)
}

/// Persists a validated `altair://` URI atomically for single-use pickup by the running instance.
pub fn write_pending_uri_file(uri: &str) -> bool {
    use std::io::Write as _;
    let trimmed = uri.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return false;
    }
    let path = pending_uri_file_path();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = path.with_extension(format!("tmp.{}.{nonce}", std::process::id()));
    let ok = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| {
            f.write_all(trimmed.as_bytes())?;
            f.sync_all()
        })
        .is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    if altair_core::atomic_replace_file(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

/// Reads and immediately removes any pending `altair://` handoff URI (bounded, symlink-safe).
pub fn take_pending_uri_file() -> Option<String> {
    use std::io::Read as _;
    let path = pending_uri_file_path();
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return None;
    }
    let mut file = std::fs::File::open(&path).ok()?;
    let mut buf = Vec::with_capacity(513);
    file.take(1024).read_to_end(&mut buf).ok()?;
    drop(file);
    let _ = std::fs::remove_file(&path);
    let content = String::from_utf8(buf).ok()?;
    let trimmed = content.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Signals the already-running Altair GUI instance to restore and open a validated `altair://` URI.
pub fn signal_existing_instance_with_uri(uri: &str) -> bool {
    if !write_pending_uri_file(uri) {
        return signal_existing_instance_with_target(0);
    }
    let ok = signal_existing_instance_with_target(crate::notifications::PENDING_URI_WPARAM);
    if !ok {
        let _ = std::fs::remove_file(pending_uri_file_path());
    }
    ok
}

/// Signals the already-running Altair GUI instance to restore and optionally navigate to a screen target (`0=current`, `1=Updates`, `2=Queue`, `3=pending URI`).
#[cfg(windows)]
pub fn signal_existing_instance_with_target(target_code: usize) -> bool {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW,
        RegisterWindowMessageW,
    };
    use windows::core::PCWSTR;

    let class_w = to_wide_null(TRAY_WINDOW_CLASS_NAME);
    let title_w = to_wide_null(TRAY_WINDOW_TITLE);
    let msg_w = to_wide_null(SHOW_WINDOW_MSG_NAME);

    // SAFETY: Null-terminated UTF-16 message name.
    let show_msg = unsafe { RegisterWindowMessageW(PCWSTR(msg_w.as_ptr())) };
    if show_msg == 0 {
        return false;
    }

    // Retry briefly in case Instance #1 was launched milliseconds earlier and is still spawning its tray HWND.
    for _ in 0..12 {
        // SAFETY: Valid null-terminated UTF-16 class & window names.
        if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class_w.as_ptr()), PCWSTR(title_w.as_ptr())) }
            && !hwnd.is_invalid()
        {
            let mut pid: u32 = 0;
            // SAFETY: Valid HWND and valid mutable PID destination.
            unsafe {
                let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid != 0 {
                    let _ = AllowSetForegroundWindow(pid);
                }
                if PostMessageW(Some(hwnd), show_msg, WPARAM(target_code), LPARAM(0)).is_ok() {
                    return true;
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

#[cfg(not(windows))]
pub fn signal_existing_instance_with_target(_target_code: usize) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::profile_ipc_names;

    #[test]
    fn debug_and_release_single_instance_identifiers_are_disjoint() {
        let dbg = profile_ipc_names(true);
        let rel = profile_ipc_names(false);
        assert_ne!(dbg.0, rel.0);
        assert_ne!(dbg.1, rel.1);
        assert_ne!(dbg.2, rel.2);
        assert_ne!(dbg.3, rel.3);
    }
}
