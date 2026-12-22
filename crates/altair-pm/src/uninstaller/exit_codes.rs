use serde::{Deserialize, Serialize};

use crate::uninstaller::fingerprint::UninstallerKind;

/// Semantic outcome classification of an uninstaller process exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExitClassification {
    /// Clean completion — proceed to post-uninstall leftover scan.
    Success,
    /// Succeeded, but Windows requires a reboot to finish removing locked files (`3010`).
    SuccessRebootRequired,
    /// Succeeded and the installer initiated a reboot (`1641`).
    SuccessRebootInitiated,
    /// Product is already absent (`1605`) — verify ARP/folder and optionally scan leftovers.
    AlreadyRemoved,
    /// Another Windows Installer transaction is active (`1618`) — retry with backoff.
    MsiBusyRetry,
    /// Fatal MSI error (`1603`) — inspect MSI log and offer Interactive Fallback.
    FatalMsiError,
    /// Cancelled by the user or UAC declined (`1602`, `1223`, NSIS `1`/`2`, SimpleDelete `1`).
    Cancelled,
    /// Terminated via Ctrl+C, console close, or external kill (`0xC000013A` / `-1073741510`).
    Terminated,
    /// Installer executable, path, or command was not found (`2`, `3`, `9009`).
    MissingBinary,
    /// Access denied or elevation required (`5`, `740`).
    ElevationRequired,
    /// Unrecognized non-zero failure — eligible for Interactive Fallback.
    Failed,
}

impl ExitClassification {
    /// Returns `true` when the uninstall succeeded (including pending reboot).
    pub const fn is_success(self) -> bool {
        matches!(
            self,
            Self::Success | Self::SuccessRebootRequired | Self::SuccessRebootInitiated
        )
    }

    /// Returns `true` when running the post-uninstall leftover scanner makes sense.
    pub const fn should_scan_leftovers(self) -> bool {
        matches!(
            self,
            Self::Success
                | Self::SuccessRebootRequired
                | Self::SuccessRebootInitiated
                | Self::AlreadyRemoved
        )
    }

    /// Returns `true` when a silent retry under UAC elevation is appropriate.
    pub const fn should_escalate_uac(self) -> bool {
        matches!(self, Self::ElevationRequired)
    }

    /// Returns `true` when the failure should be parked for Interactive Fallback.
    pub const fn suggest_interactive_fallback(self) -> bool {
        matches!(self, Self::FatalMsiError | Self::Failed)
    }

    /// Returns `true` when Force Uninstall should be offered to the user.
    pub const fn suggest_force_uninstall(self) -> bool {
        matches!(
            self,
            Self::MissingBinary | Self::Failed | Self::FatalMsiError
        )
    }

    /// Human-readable description suitable for Queue status and logs.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Success => "Succeeded",
            Self::SuccessRebootRequired => "Succeeded (Reboot Required)",
            Self::SuccessRebootInitiated => "Succeeded (Reboot Initiated)",
            Self::AlreadyRemoved => "Already Removed",
            Self::MsiBusyRetry => "Windows Installer Busy (Retry)",
            Self::FatalMsiError => "MSI Fatal Error",
            Self::Cancelled => "Cancelled",
            Self::Terminated => "Terminated",
            Self::MissingBinary => "Uninstaller Not Found",
            Self::ElevationRequired => "Administrator Elevation Required",
            Self::Failed => "Failed",
        }
    }
}

/// Classifies an uninstaller exit code in the context of its detected [`UninstallerKind`],
/// covering Win32, MSI, NSIS (`1`/`2`/`1627`), SimpleDelete (`1`), and `STATUS_CONTROL_C_EXIT`.
pub const fn classify_uninstall_exit_code(kind: UninstallerKind, code: i32) -> ExitClassification {
    if code == 0 {
        return ExitClassification::Success;
    }

    // `0xC000013A` (3221225786 / -1073741510): Ctrl+C or closed console window.
    if code == -1073741510 {
        return ExitClassification::Terminated;
    }

    // Universal reboot / permission / UAC cancel codes.
    match code {
        3010 => return ExitClassification::SuccessRebootRequired,
        1641 => return ExitClassification::SuccessRebootInitiated,
        1223 => return ExitClassification::Cancelled,
        5 | 740 => return ExitClassification::ElevationRequired,
        _ => {}
    }

    // Installer-specific semantics verified against BCUninstaller's `BulkUninstallEntry.cs`.
    match kind {
        UninstallerKind::Nsis => match code {
            // NSIS returns 1 (user abort) or 2 (script abort after cancel).
            1 | 2 => return ExitClassification::Cancelled,
            // Legacy NSIS OK return code.
            1627 => return ExitClassification::Success,
            _ => {}
        },
        UninstallerKind::SimpleDelete => {
            if code == 1 {
                return ExitClassification::Cancelled;
            }
        }
        UninstallerKind::Msiexec => match code {
            1602 => return ExitClassification::Cancelled,
            1603 => return ExitClassification::FatalMsiError,
            1605 => return ExitClassification::AlreadyRemoved,
            1618 => return ExitClassification::MsiBusyRetry,
            _ => {}
        },
        _ => {}
    }

    // Generic Win32 / MSI / shell-not-found exit codes for other uninstallers.
    match code {
        1602 => ExitClassification::Cancelled,
        1603 => ExitClassification::FatalMsiError,
        1605 => ExitClassification::AlreadyRemoved,
        1618 => ExitClassification::MsiBusyRetry,
        2 | 3 | 9009 => ExitClassification::MissingBinary,
        _ => ExitClassification::Failed,
    }
}

/// Returns the backoff delay (in seconds) for retry attempt `attempt` (0-indexed) on `1618`.
pub const fn msi_busy_backoff_secs(attempt: u32) -> Option<u64> {
    match attempt {
        0 => Some(10),
        1 => Some(20),
        2 => Some(30),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_msi_and_win32_codes() {
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Msiexec, 0),
            ExitClassification::Success
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Msiexec, 3010),
            ExitClassification::SuccessRebootRequired
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Msiexec, 1641),
            ExitClassification::SuccessRebootInitiated
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Msiexec, 1605),
            ExitClassification::AlreadyRemoved
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Msiexec, 1618),
            ExitClassification::MsiBusyRetry
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Msiexec, 1603),
            ExitClassification::FatalMsiError
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Msiexec, 1602),
            ExitClassification::Cancelled
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Unknown, 1223),
            ExitClassification::Cancelled
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Unknown, 740),
            ExitClassification::ElevationRequired
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Unknown, 5),
            ExitClassification::ElevationRequired
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Unknown, -1073741510),
            ExitClassification::Terminated
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Unknown, 2),
            ExitClassification::MissingBinary
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Unknown, 9009),
            ExitClassification::MissingBinary
        );
    }

    #[test]
    fn classifies_nsis_and_simple_delete_contextually() {
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Nsis, 1),
            ExitClassification::Cancelled
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Nsis, 2),
            ExitClassification::Cancelled
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::Nsis, 1627),
            ExitClassification::Success
        );
        assert_eq!(
            classify_uninstall_exit_code(UninstallerKind::SimpleDelete, 1),
            ExitClassification::Cancelled
        );
        assert!(ExitClassification::SuccessRebootRequired.should_scan_leftovers());
        assert!(ExitClassification::AlreadyRemoved.should_scan_leftovers());
        assert!(!ExitClassification::Cancelled.should_scan_leftovers());
        assert_eq!(msi_busy_backoff_secs(0), Some(10));
        assert_eq!(msi_busy_backoff_secs(2), Some(30));
        assert_eq!(msi_busy_backoff_secs(3), None);
    }
}
