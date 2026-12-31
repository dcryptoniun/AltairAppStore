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

/// Returns the profile-scoped Windows Named Pipe path used for `altair://` single-instance IPC.
pub const fn pending_uri_pipe_name(debug_profile: bool) -> &'static str {
    if debug_profile {
        r"\\.\pipe\AltairAppStoreDev_UriPipe"
    } else {
        r"\\.\pipe\AltairAppStore_UriPipe"
    }
}

pub const PENDING_URI_PIPE_NAME: &str = pending_uri_pipe_name(cfg!(debug_assertions));

/// Maximum accepted `altair://` IPC payload length in bytes.
pub const MAX_PENDING_URI_BYTES: usize = 512;

/// Validates an incoming `altair://` (or `altair-dev://` in debug builds) IPC payload before sending or dispatching.
pub fn validate_pending_uri_payload_for_profile(raw: &str, debug_profile: bool) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_PENDING_URI_BYTES
        || trimmed.contains('\0')
        || trimmed.chars().any(|c| c.is_control())
    {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let expected = if debug_profile {
        "altair-dev://"
    } else {
        "altair://"
    };
    if !lower.starts_with(expected) {
        return None;
    }
    Some(trimmed.to_string())
}

/// Validates an incoming protocol URI IPC payload for the active build profile.
pub fn validate_pending_uri_payload(raw: &str) -> Option<String> {
    validate_pending_uri_payload_for_profile(raw, cfg!(debug_assertions))
}

/// Starts a background Windows Named Pipe listener receiving validated `altair://` URIs
/// from secondary Altair process launches and invoking `on_uri` for each valid message.
#[cfg(windows)]
pub fn start_uri_pipe_server<F>(on_uri: F)
where
    F: Fn(String) + Send + 'static,
{
    use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, GetLastError};
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND, ReadFile,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_MESSAGE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT,
    };
    use windows::core::PCWSTR;

    let pipe_name = to_wide_null(PENDING_URI_PIPE_NAME);
    let _ = std::thread::Builder::new()
        .name("altair-uri-pipe".to_string())
        .spawn(move || {
            let mut first_instance = true;
            loop {
                let open_mode = if first_instance {
                    PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE
                } else {
                    PIPE_ACCESS_INBOUND
                };
                // SAFETY: Valid double-NUL-free wide string pipe name; single inbound local-only message pipe.
                let pipe = unsafe {
                    CreateNamedPipeW(
                        PCWSTR(pipe_name.as_ptr()),
                        open_mode,
                        PIPE_TYPE_MESSAGE
                            | PIPE_READMODE_MESSAGE
                            | PIPE_WAIT
                            | PIPE_REJECT_REMOTE_CLIENTS,
                        1,
                        0,
                        (MAX_PENDING_URI_BYTES as u32) + 64,
                        500,
                        None,
                    )
                };
                if pipe.is_invalid() {
                    // Retry briefly unless another instance already owns the first pipe instance.
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    first_instance = false;
                    continue;
                }
                first_instance = false;

                // SAFETY: `pipe` is a valid named pipe handle owned by this loop iteration.
                let connected = unsafe { ConnectNamedPipe(pipe, None) }.is_ok()
                    || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
                if connected {
                    let mut buf = [0u8; MAX_PENDING_URI_BYTES + 16];
                    let mut bytes_read: u32 = 0;
                    // SAFETY: Bounded stack buffer with valid pipe handle.
                    let read_ok =
                        unsafe { ReadFile(pipe, Some(&mut buf), Some(&mut bytes_read), None) }
                            .is_ok();
                    if read_ok && bytes_read > 0 {
                        let slice = &buf[..(bytes_read as usize).min(buf.len())];
                        if let Ok(text) = std::str::from_utf8(slice)
                            && let Some(valid) = validate_pending_uri_payload(text)
                        {
                            on_uri(valid);
                        }
                    }
                }
                // SAFETY: Always disconnect and close the pipe instance handle cleanly.
                unsafe {
                    let _ = DisconnectNamedPipe(pipe);
                    let _ = CloseHandle(pipe);
                }
            }
        });
}

#[cfg(not(windows))]
pub fn start_uri_pipe_server<F>(_on_uri: F)
where
    F: Fn(String) + Send + 'static,
{
}

/// Sends a validated `altair://` URI to the running primary instance over the profile-scoped Named Pipe.
#[cfg(windows)]
fn send_uri_over_pipe(uri: &str) -> bool {
    use windows::Win32::Foundation::{ERROR_PIPE_BUSY, GENERIC_WRITE, GetLastError};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_NONE, OPEN_EXISTING, WriteFile,
    };
    use windows::Win32::System::Pipes::WaitNamedPipeW;
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId,
    };
    use windows::core::PCWSTR;

    // Grant foreground activation rights to the primary instance before waking it via pipe.
    let class_w = to_wide_null(TRAY_WINDOW_CLASS_NAME);
    let title_w = to_wide_null(TRAY_WINDOW_TITLE);
    // SAFETY: Valid null-terminated UTF-16 class and title names.
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class_w.as_ptr()), PCWSTR(title_w.as_ptr())) }
        && !hwnd.is_invalid()
    {
        let mut pid: u32 = 0;
        // SAFETY: Valid HWND and mutable PID output.
        unsafe {
            let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 {
                let _ = AllowSetForegroundWindow(pid);
            }
        }
    }

    let pipe_name = to_wide_null(PENDING_URI_PIPE_NAME);
    let payload = uri.as_bytes();
    for _ in 0..10 {
        // SAFETY: Valid null-terminated UTF-16 pipe path; write-only client handle.
        match unsafe {
            CreateFileW(
                PCWSTR(pipe_name.as_ptr()),
                GENERIC_WRITE.0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        } {
            Ok(handle) => {
                let mut written: u32 = 0;
                // SAFETY: Valid write handle and live payload slice.
                let ok = unsafe { WriteFile(handle, Some(payload), Some(&mut written), None) }
                    .is_ok()
                    && (written as usize) == payload.len();
                unsafe {
                    let _ = CloseHandle(handle);
                }
                return ok;
            }
            Err(_) => {
                if unsafe { GetLastError() } == ERROR_PIPE_BUSY {
                    // SAFETY: Wait briefly for the server loop to cycle back to ConnectNamedPipe.
                    let _ = unsafe { WaitNamedPipeW(PCWSTR(pipe_name.as_ptr()), 150) };
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(75));
                }
            }
        }
    }
    false
}

#[cfg(not(windows))]
fn send_uri_over_pipe(_uri: &str) -> bool {
    false
}

/// Signals the already-running Altair GUI instance to restore and open a validated `altair://` URI.
pub fn signal_existing_instance_with_uri(uri: &str) -> bool {
    let Some(valid) = validate_pending_uri_payload(uri) else {
        return signal_existing_instance_with_target(0);
    };
    if send_uri_over_pipe(&valid) {
        return true;
    }
    signal_existing_instance_with_target(0)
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
    use super::{
        MAX_PENDING_URI_BYTES, pending_uri_pipe_name, profile_ipc_names,
        validate_pending_uri_payload_for_profile,
    };

    #[test]
    fn debug_and_release_single_instance_identifiers_are_disjoint() {
        let dbg = profile_ipc_names(true);
        let rel = profile_ipc_names(false);
        assert_ne!(dbg.0, rel.0);
        assert_ne!(dbg.1, rel.1);
        assert_ne!(dbg.2, rel.2);
        assert_ne!(dbg.3, rel.3);
        assert_ne!(pending_uri_pipe_name(true), pending_uri_pipe_name(false));
        assert_ne!(
            pending_uri_pipe_name(true),
            altair_core::control_pipe_name(true)
        );
        assert_ne!(
            pending_uri_pipe_name(false),
            altair_core::control_pipe_name(false)
        );
    }

    #[test]
    fn validates_pending_uri_payload_strictly() {
        assert_eq!(
            validate_pending_uri_payload_for_profile("  altair://settings  ", false).as_deref(),
            Some("altair://settings")
        );
        assert_eq!(
            validate_pending_uri_payload_for_profile("  altair-dev://settings  ", true).as_deref(),
            Some("altair-dev://settings")
        );
        assert!(validate_pending_uri_payload_for_profile("altair-dev://settings", false).is_none());
        assert!(validate_pending_uri_payload_for_profile("altair://settings", true).is_none());
        assert!(validate_pending_uri_payload_for_profile("", false).is_none());
        assert!(validate_pending_uri_payload_for_profile("https://example.com", false).is_none());
        assert!(validate_pending_uri_payload_for_profile("altair://app/foo\0bar", false).is_none());
        assert!(validate_pending_uri_payload_for_profile("altair://app/foo\nbar", false).is_none());
        let too_long = format!("altair://{}", "a".repeat(MAX_PENDING_URI_BYTES));
        assert!(validate_pending_uri_payload_for_profile(&too_long, false).is_none());
    }
}
