//! Profile-scoped duplex Windows Named Pipe transport for CLI ↔ GUI RPC (`ControlPipe`).
//!
//! Security properties:
//! - Strictly separated from `UriPipe` (untrusted browser `altair://` activation).
//! - Rejects remote SMB/network clients via `PIPE_REJECT_REMOTE_CLIENTS`.
//! - Applies an explicit current-user-only DACL (`D:(A;;GA;;;<USER_SID>)`).
//! - Bounds both inbound requests (`MAX_IPC_REQUEST_BYTES`) and outbound responses
//!   (`MAX_IPC_RESPONSE_BYTES`).

use altair_core::{IpcCommand, IpcRequest, IpcResponse};
use std::time::Duration;

/// Active profile's duplex `ControlPipe` path (`AltairAppStore_ControlPipe` or `Dev`).
pub const CONTROL_PIPE_NAME: &str = altair_core::control_pipe_name(cfg!(debug_assertions));

/// Errors returned by the CLI-side `ControlPipe` client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcClientError {
    NotRunning,
    Timeout,
    AccessDenied,
    Protocol(String),
    Io(String),
}

impl std::fmt::Display for IpcClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRunning => write!(f, "Altair GUI is not running"),
            Self::Timeout => write!(f, "Timed out waiting for Altair GUI response"),
            Self::AccessDenied => write!(f, "Access denied connecting to Altair GUI ControlPipe"),
            Self::Protocol(msg) => write!(f, "IPC protocol error: {msg}"),
            Self::Io(msg) => write!(f, "IPC I/O error: {msg}"),
        }
    }
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Owned Win32 `SECURITY_ATTRIBUTES` restricting a named pipe strictly to the current user SID.
#[cfg(windows)]
struct CurrentUserSecurityAttributes {
    sd_ptr: windows::Win32::Security::PSECURITY_DESCRIPTOR,
    attrs: windows::Win32::Security::SECURITY_ATTRIBUTES,
}

#[cfg(windows)]
impl CurrentUserSecurityAttributes {
    fn create() -> Option<Self> {
        use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
        use windows::Win32::Security::Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SDDL_REVISION_1,
        };
        use windows::Win32::Security::{
            GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
            TOKEN_USER, TokenUser,
        };
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        use windows::core::{PCWSTR, PWSTR};

        let mut token = HANDLE::default();
        // SAFETY: Querying our own process token with minimal TOKEN_QUERY rights.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
            return None;
        }

        let mut needed: u32 = 0;
        // SAFETY: First call queries required buffer size for TokenUser.
        let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut needed) };
        if needed == 0 {
            unsafe {
                let _ = CloseHandle(token);
            }
            return None;
        }

        let mut buf = vec![0u8; needed as usize];
        // SAFETY: Buffer allocated to exact byte length returned by Win32.
        let info_ok = unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                Some(buf.as_mut_ptr().cast()),
                needed,
                &mut needed,
            )
        }
        .is_ok();
        unsafe {
            let _ = CloseHandle(token);
        }
        if !info_ok {
            return None;
        }

        // SAFETY: Win32 populated `buf` with a valid TOKEN_USER header.
        let token_user = unsafe { &*(buf.as_ptr().cast::<TOKEN_USER>()) };
        let mut sid_str_ptr = PWSTR::null();
        // SAFETY: `token_user.User.Sid` is valid for the lifetime of `buf`.
        if unsafe { ConvertSidToStringSidW(token_user.User.Sid, &mut sid_str_ptr) }.is_err()
            || sid_str_ptr.is_null()
        {
            return None;
        }
        // SAFETY: `sid_str_ptr` is a valid NUL-terminated UTF-16 string allocated by LocalAlloc.
        let sid_string = unsafe { sid_str_ptr.to_string() }.ok();
        // SAFETY: Free Win32-allocated string SID buffer.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(sid_str_ptr.0.cast())));
        }
        let sid = sid_string?;
        // Grant Generic All only to the current user SID (no Everyone/Authenticated Users).
        let sddl = to_wide_null(&format!("D:(A;;GA;;;{sid})"));
        let mut sd = PSECURITY_DESCRIPTOR::default();
        // SAFETY: Valid NUL-terminated SDDL string.
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                SDDL_REVISION_1,
                &mut sd,
                None,
            )
        }
        .is_err()
            || sd.0.is_null()
        {
            return None;
        }

        let attrs = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };
        Some(Self { sd_ptr: sd, attrs })
    }

    fn as_ptr(&self) -> *const windows::Win32::Security::SECURITY_ATTRIBUTES {
        &self.attrs
    }
}

#[cfg(windows)]
impl Drop for CurrentUserSecurityAttributes {
    fn drop(&mut self) {
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        if !self.sd_ptr.0.is_null() {
            // SAFETY: Allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW.
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.sd_ptr.0)));
            }
        }
    }
}

/// Starts the background duplex `ControlPipe` listener on the primary GUI instance.
///
/// Each request is parsed & validated via `altair_core::parse_and_validate_ipc_request`,
/// handed to `handler`, and replied to over the same pipe instance.
#[cfg(windows)]
pub fn start_control_pipe_server<F>(handler: F)
where
    F: Fn(IpcCommand) -> IpcResponse + Send + 'static,
{
    use altair_core::{
        IpcErrorCode, MAX_IPC_REQUEST_BYTES, MAX_IPC_RESPONSE_BYTES, encode_ipc_response,
        parse_and_validate_ipc_request,
    };
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_MORE_DATA, ERROR_PIPE_CONNECTED, GetLastError,
    };
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_MESSAGE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT,
    };
    use windows::core::PCWSTR;

    let pipe_name = to_wide_null(CONTROL_PIPE_NAME);
    let _ = std::thread::Builder::new()
        .name("altair-control-pipe".to_string())
        .spawn(move || {
            let sec_attrs = CurrentUserSecurityAttributes::create();
            if sec_attrs.is_none() {
                // Fail closed: do not expose an unprotected ControlPipe without a user SID DACL.
                eprintln!(
                    "[altair error] Failed to construct current-user DACL for ControlPipe; server disabled."
                );
                return;
            }
            let sa_ptr = sec_attrs.as_ref().map(CurrentUserSecurityAttributes::as_ptr);

            let mut first_instance = true;
            loop {
                let open_mode = if first_instance {
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE
                } else {
                    PIPE_ACCESS_DUPLEX
                };
                // SAFETY: Valid NUL-terminated UTF-16 pipe path, duplex message mode, local-only, user DACL.
                let pipe = unsafe {
                    CreateNamedPipeW(
                        PCWSTR(pipe_name.as_ptr()),
                        open_mode,
                        PIPE_TYPE_MESSAGE
                            | PIPE_READMODE_MESSAGE
                            | PIPE_WAIT
                            | PIPE_REJECT_REMOTE_CLIENTS,
                        1,
                        MAX_IPC_RESPONSE_BYTES as u32,
                        (MAX_IPC_REQUEST_BYTES as u32) + 64,
                        500,
                        sa_ptr,
                    )
                };
                if pipe.is_invalid() {
                    std::thread::sleep(Duration::from_millis(250));
                    first_instance = false;
                    continue;
                }
                first_instance = false;

                // SAFETY: `pipe` is a valid named pipe handle owned by this loop iteration.
                let connected = unsafe { ConnectNamedPipe(pipe, None) }.is_ok()
                    || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
                if connected {
                    let mut buf = vec![0u8; MAX_IPC_REQUEST_BYTES + 1];
                    let mut bytes_read: u32 = 0;
                    // SAFETY: Bounded buffer with valid connected pipe handle.
                    let read_res =
                        unsafe { ReadFile(pipe, Some(&mut buf), Some(&mut bytes_read), None) };
                    let response = match read_res {
                        Ok(()) => {
                            let slice = &buf[..(bytes_read as usize).min(buf.len())];
                            match parse_and_validate_ipc_request(slice) {
                                Ok(req) => handler(req.command),
                                Err((code, msg)) => IpcResponse::error(code, msg),
                            }
                        }
                        Err(_) if unsafe { GetLastError() } == ERROR_MORE_DATA => {
                            IpcResponse::error(
                                IpcErrorCode::InvalidRequest,
                                format!("IPC request exceeds {MAX_IPC_REQUEST_BYTES} bytes"),
                            )
                        }
                        Err(_) => IpcResponse::error(
                            IpcErrorCode::Internal,
                            "Failed to read IPC request from ControlPipe",
                        ),
                    };

                    let out = encode_ipc_response(&response);
                    let mut written: u32 = 0;
                    // SAFETY: Valid connected duplex handle and bounded encoded JSON response.
                    unsafe {
                        let _ = WriteFile(pipe, Some(&out), Some(&mut written), None);
                        let _ = FlushFileBuffers(pipe);
                    }
                }
                // SAFETY: Always disconnect and close the pipe handle cleanly.
                unsafe {
                    let _ = DisconnectNamedPipe(pipe);
                    let _ = CloseHandle(pipe);
                }
            }
        });
}

#[cfg(not(windows))]
pub fn start_control_pipe_server<F>(_handler: F)
where
    F: Fn(IpcCommand) -> IpcResponse + Send + 'static,
{
}

/// Sends a single versioned [`IpcRequest`] to the running GUI over `ControlPipe` and reads its reply.
#[cfg(windows)]
pub fn send_control_request(
    req: &IpcRequest,
    timeout: Duration,
) -> Result<IpcResponse, IpcClientError> {
    use altair_core::MAX_IPC_RESPONSE_BYTES;
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY, GENERIC_READ,
        GENERIC_WRITE, GetLastError,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_NONE, OPEN_EXISTING, ReadFile, WriteFile,
    };
    use windows::Win32::System::Pipes::{
        PIPE_READMODE_MESSAGE, SetNamedPipeHandleState, WaitNamedPipeW,
    };
    use windows::core::PCWSTR;

    let payload = serde_json::to_vec(req)
        .map_err(|err| IpcClientError::Protocol(format!("Failed to serialize request: {err}")))?;
    let pipe_name = to_wide_null(CONTROL_PIPE_NAME);
    let deadline = std::time::Instant::now() + timeout;

    let handle = loop {
        // SAFETY: Valid NUL-terminated UTF-16 pipe path; read/write client handle.
        match unsafe {
            CreateFileW(
                PCWSTR(pipe_name.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        } {
            Ok(h) => break h,
            Err(_) => {
                let err = unsafe { GetLastError() };
                if err == ERROR_ACCESS_DENIED {
                    return Err(IpcClientError::AccessDenied);
                }
                if err == ERROR_FILE_NOT_FOUND {
                    return Err(IpcClientError::NotRunning);
                }
                if std::time::Instant::now() >= deadline {
                    return Err(if err == ERROR_PIPE_BUSY {
                        IpcClientError::Timeout
                    } else {
                        IpcClientError::NotRunning
                    });
                }
                if err == ERROR_PIPE_BUSY {
                    let wait_ms = deadline
                        .saturating_duration_since(std::time::Instant::now())
                        .as_millis()
                        .clamp(1, 200) as u32;
                    // SAFETY: Bounded wait for pipe server to cycle back to ConnectNamedPipe.
                    let _ = unsafe { WaitNamedPipeW(PCWSTR(pipe_name.as_ptr()), wait_ms) };
                } else {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
    };

    struct HandleGuard(windows::Win32::Foundation::HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
    let _guard = HandleGuard(handle);

    let mode = PIPE_READMODE_MESSAGE;
    // SAFETY: Valid client pipe handle; switches to message-read mode matching the server.
    let _ = unsafe { SetNamedPipeHandleState(handle, Some(&mode), None, None) };

    let mut written: u32 = 0;
    // SAFETY: Valid write handle and live payload slice.
    unsafe { WriteFile(handle, Some(&payload), Some(&mut written), None) }
        .map_err(|err| IpcClientError::Io(format!("WriteFile failed: {err}")))?;
    if (written as usize) != payload.len() {
        return Err(IpcClientError::Io(
            "Incomplete write to ControlPipe".to_string(),
        ));
    }

    let mut buf = vec![0u8; MAX_IPC_RESPONSE_BYTES];
    let mut bytes_read: u32 = 0;
    // SAFETY: Valid read handle and bounded response buffer.
    unsafe { ReadFile(handle, Some(&mut buf), Some(&mut bytes_read), None) }
        .map_err(|err| IpcClientError::Io(format!("ReadFile failed: {err}")))?;
    let slice = &buf[..(bytes_read as usize).min(buf.len())];
    serde_json::from_slice::<IpcResponse>(slice)
        .map_err(|err| IpcClientError::Protocol(format!("Malformed IPC response JSON: {err}")))
}

#[cfg(not(windows))]
pub fn send_control_request(
    _req: &IpcRequest,
    _timeout: Duration,
) -> Result<IpcResponse, IpcClientError> {
    Err(IpcClientError::NotRunning)
}

/// Probes whether the primary GUI `ControlPipe` is alive and responds to `Ping`.
pub fn is_control_pipe_available() -> bool {
    matches!(
        send_control_request(
            &IpcRequest::new(IpcCommand::Ping),
            Duration::from_millis(300)
        ),
        Ok(IpcResponse::Ok { .. })
    )
}
