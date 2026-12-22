use serde::{Deserialize, Serialize};

/// Typed System Restore Point creation request executed inside `altair-elevator.exe`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorePointRequest {
    pub description: String,
}

/// Outcome of attempting to create a Windows System Restore Point prior to uninstall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorePointOutcome {
    pub created: bool,
    pub skipped_throttled: bool,
    pub disabled_by_os: bool,
    pub sequence_number: Option<i64>,
    pub message: String,
}

/// Sanitizes a System Restore Point description (Windows caps `szDescription` at 255 UTF-16 chars).
pub fn sanitize_restore_point_description(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    let fallback = if cleaned.is_empty() {
        "Altair App Store — Uninstall".to_string()
    } else {
        cleaned
    };
    fallback.chars().take(240).collect()
}

/// Attempts to create a Windows System Restore Point natively via `srclient.dll` (`SRSetRestorePointW`),
/// with zero shell strings. Must be run elevated (typically inside `altair-elevator.exe`).
/// Gracefully handles Windows' 24-hour throttling policy and disabled System Restore.
#[cfg(windows)]
pub fn create_restore_point(request: &RestorePointRequest) -> RestorePointOutcome {
    use windows::Win32::Foundation::{ERROR_SERVICE_DISABLED, FreeLibrary};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::core::{PCSTR, w};

    const BEGIN_SYSTEM_CHANGE: u32 = 100;
    const APPLICATION_UNINSTALL: u32 = 1;
    const MAX_DESC_W: usize = 256;
    const ERROR_SUCCESS: u32 = 0;
    // Returned when System Restore creation is skipped due to frequency throttling.
    const ERROR_ALREADY_EXISTS: u32 = 183;

    #[repr(C, packed(1))]
    struct RestorePointInfoW {
        dw_event_type: u32,
        dw_restore_pt_type: u32,
        ll_sequence_number: i64,
        sz_description: [u16; MAX_DESC_W],
    }

    #[repr(C, packed(1))]
    struct StateMgrStatus {
        n_status: u32,
        ll_sequence_number: i64,
    }

    type SrSetRestorePointWFn =
        unsafe extern "system" fn(*const RestorePointInfoW, *mut StateMgrStatus) -> i32;

    let desc = sanitize_restore_point_description(&request.description);
    let mut desc_buf = [0u16; MAX_DESC_W];
    for (i, unit) in desc.encode_utf16().take(MAX_DESC_W - 1).enumerate() {
        desc_buf[i] = unit;
    }

    let info = RestorePointInfoW {
        dw_event_type: BEGIN_SYSTEM_CHANGE,
        dw_restore_pt_type: APPLICATION_UNINSTALL,
        ll_sequence_number: 0,
        sz_description: desc_buf,
    };
    let mut status = StateMgrStatus {
        n_status: 0,
        ll_sequence_number: 0,
    };

    // SAFETY: Dynamically loads standard Windows system DLL `srclient.dll` and invokes
    // documented `SRSetRestorePointW` ABI struct layout (`#pragma pack(1)`).
    unsafe {
        let Ok(module) = LoadLibraryW(w!("srclient.dll")) else {
            return RestorePointOutcome {
                created: false,
                skipped_throttled: false,
                disabled_by_os: true,
                sequence_number: None,
                message: "System Restore (srclient.dll) is unavailable on this Windows edition."
                    .to_string(),
            };
        };
        let Some(proc_addr) = GetProcAddress(module, PCSTR(c"SRSetRestorePointW".as_ptr().cast()))
        else {
            let _ = FreeLibrary(module);
            return RestorePointOutcome {
                created: false,
                skipped_throttled: false,
                disabled_by_os: true,
                sequence_number: None,
                message: "SRSetRestorePointW entry point was not found.".to_string(),
            };
        };
        let func: SrSetRestorePointWFn = std::mem::transmute(proc_addr);
        let ok = func(&info, &mut status) != 0;
        let _ = FreeLibrary(module);

        let st = status.n_status;
        let seq = status.ll_sequence_number;
        if ok && st == ERROR_SUCCESS {
            RestorePointOutcome {
                created: true,
                skipped_throttled: false,
                disabled_by_os: false,
                sequence_number: Some(seq),
                message: format!("Created Windows System Restore Point #{seq}."),
            }
        } else if st == ERROR_SERVICE_DISABLED.0 || st == 1058 {
            RestorePointOutcome {
                created: false,
                skipped_throttled: false,
                disabled_by_os: true,
                sequence_number: None,
                message: "Windows System Restore is disabled on this system — continuing without a restore point.".to_string(),
            }
        } else if st == ERROR_ALREADY_EXISTS {
            RestorePointOutcome {
                created: false,
                skipped_throttled: true,
                disabled_by_os: false,
                sequence_number: None,
                message: "Skipped restore point due to Windows 24-hour frequency policy."
                    .to_string(),
            }
        } else {
            RestorePointOutcome {
                created: false,
                skipped_throttled: false,
                disabled_by_os: false,
                sequence_number: None,
                message: format!(
                    "Windows System Restore returned status {st} — continuing safely."
                ),
            }
        }
    }
}

#[cfg(not(windows))]
pub fn create_restore_point(request: &RestorePointRequest) -> RestorePointOutcome {
    let desc = sanitize_restore_point_description(&request.description);
    RestorePointOutcome {
        created: false,
        skipped_throttled: false,
        disabled_by_os: true,
        sequence_number: None,
        message: format!("System Restore is Windows-only (skipped: {desc})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_restore_point_description() {
        assert_eq!(
            sanitize_restore_point_description(""),
            "Altair App Store — Uninstall"
        );
        let long = "A".repeat(400);
        assert_eq!(sanitize_restore_point_description(&long).len(), 240);
        assert!(!sanitize_restore_point_description("App\r\nName").contains('\n'));
    }
}
