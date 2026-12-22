use crate::uninstaller::fingerprint::UninstallerKind;
use serde::{Deserialize, Serialize};

/// Minimal scheduling metadata for a queued batch uninstall entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchUninstallItem {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub kind: UninstallerKind,
    pub is_silent: bool,
    pub install_location: Option<String>,
    pub registry_key_path: Option<String>,
    pub bundle_provider_key: Option<String>,
}

/// Reason a candidate uninstall item cannot start concurrently with active items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BatchCollisionReason {
    /// Maximum concurrent uninstall limit reached.
    ConcurrencyLimit,
    /// Shared MSI / system installer mutex already held (MSI, InstallShield, SdbInst, Choco, PowerShell, Unknown, etc.).
    SharedSystemMutex,
    /// An external `msiexec` process is already running outside Altair.
    ExternalMsiActive,
    /// BCU's `OneLoudLimit`: at most 1 interactive / non-silent uninstaller at a time.
    OneLoudLimit,
    /// Another active uninstaller shares the same publisher.
    SamePublisher,
    /// Install locations overlap (identical, ancestor, or descendant).
    OverlappingInstallPath,
}

fn normalize_path_cmp(raw: &str) -> String {
    raw.trim()
        .trim_matches('"')
        .trim_end_matches(['\\', '/'])
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn paths_overlap(a: &str, b: &str) -> bool {
    let na = normalize_path_cmp(a);
    let nb = normalize_path_cmp(b);
    if na.is_empty() || nb.is_empty() {
        return false;
    }
    if na == nb {
        return true;
    }
    let a_prefix = format!("{na}\\");
    let b_prefix = format!("{nb}\\");
    nb.starts_with(&a_prefix) || na.starts_with(&b_prefix)
}

/// Evaluates whether `candidate` can run concurrently alongside `running`, matching
/// BCUninstaller's `BulkUninstallTask` collision rules.
pub fn can_run_concurrently(
    candidate: &BatchUninstallItem,
    running: &[&BatchUninstallItem],
    external_msi_active: bool,
    max_concurrent: usize,
) -> Result<(), BatchCollisionReason> {
    let limit = max_concurrent.max(1);
    if running.len() >= limit {
        return Err(BatchCollisionReason::ConcurrencyLimit);
    }

    if candidate.kind == UninstallerKind::Msiexec && external_msi_active {
        return Err(BatchCollisionReason::ExternalMsiActive);
    }

    if candidate.kind.requires_system_mutex()
        && running.iter().any(|r| r.kind.requires_system_mutex())
    {
        return Err(BatchCollisionReason::SharedSystemMutex);
    }

    // OneLoudLimit: never bombard the user with multiple interactive wizard windows at once.
    if !candidate.is_silent && running.iter().any(|r| !r.is_silent) {
        return Err(BatchCollisionReason::OneLoudLimit);
    }

    // Same-publisher serialization prevents shared-vendor updater/installer lock collisions.
    let cand_pub = candidate.publisher.trim();
    if !cand_pub.is_empty()
        && running.iter().any(|r| {
            !r.publisher.trim().is_empty() && r.publisher.trim().eq_ignore_ascii_case(cand_pub)
        })
    {
        return Err(BatchCollisionReason::SamePublisher);
    }

    if let Some(cand_loc) = candidate.install_location.as_deref()
        && running.iter().any(|r| {
            r.install_location
                .as_deref()
                .is_some_and(|rl| paths_overlap(cand_loc, rl))
        })
    {
        return Err(BatchCollisionReason::OverlappingInstallPath);
    }

    Ok(())
}

/// Picks the index of the first waiting item in `waiting` allowed to start given `running`.
pub fn pick_next_schedulable_index(
    waiting: &[BatchUninstallItem],
    running: &[&BatchUninstallItem],
    external_msi_active: bool,
    max_concurrent: usize,
) -> Option<usize> {
    waiting.iter().position(|item| {
        can_run_concurrently(item, running, external_msi_active, max_concurrent).is_ok()
    })
}

/// BCU safeguard: never allow a non-terminating skip of an active `msiexec` uninstall,
/// because leaving `msiexec` running blocks every subsequent MSI operation in the batch.
pub const fn can_skip_active_item(kind: UninstallerKind, terminate: bool) -> bool {
    !(matches!(kind, UninstallerKind::Msiexec) && !terminate)
}

/// RAII guard preventing Windows sleep / shutdown during long batch uninstall sessions
/// (`SetThreadExecutionState` + optional `ShutdownBlockReasonCreate`), mirroring BCU's `SleepControls.cs`.
#[cfg(windows)]
pub struct SleepShutdownGuard {
    hwnd: Option<isize>,
}

#[cfg(not(windows))]
pub struct SleepShutdownGuard;

#[cfg(windows)]
impl SleepShutdownGuard {
    pub fn acquire(hwnd: Option<isize>, reason: &str) -> Self {
        use windows::Win32::System::Power::{
            ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
        };
        // SAFETY: Thread-safe power API call.
        unsafe {
            let _ = SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
        }
        if let Some(raw) = hwnd {
            use windows::Win32::Foundation::HWND;
            use windows::Win32::System::Shutdown::ShutdownBlockReasonCreate;
            use windows::core::PCWSTR;
            let wide: Vec<u16> = reason.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: Valid null-terminated UTF-16 string and caller-provided HWND.
            unsafe {
                let _ = ShutdownBlockReasonCreate(HWND(raw as *mut _), PCWSTR(wide.as_ptr()));
            }
        }
        Self { hwnd }
    }
}

#[cfg(not(windows))]
impl SleepShutdownGuard {
    pub fn acquire(_hwnd: Option<isize>, _reason: &str) -> Self {
        Self
    }
}

#[cfg(windows)]
impl Drop for SleepShutdownGuard {
    fn drop(&mut self) {
        use windows::Win32::System::Power::{ES_CONTINUOUS, SetThreadExecutionState};
        // SAFETY: Restores default thread execution state.
        unsafe {
            let _ = SetThreadExecutionState(ES_CONTINUOUS);
        }
        if let Some(raw) = self.hwnd {
            use windows::Win32::Foundation::HWND;
            use windows::Win32::System::Shutdown::ShutdownBlockReasonDestroy;
            // SAFETY: Clears shutdown block reason previously created on this HWND.
            unsafe {
                let _ = ShutdownBlockReasonDestroy(HWND(raw as *mut _));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(
        id: &str,
        publisher: &str,
        kind: UninstallerKind,
        is_silent: bool,
        loc: Option<&str>,
    ) -> BatchUninstallItem {
        BatchUninstallItem {
            id: id.into(),
            name: id.into(),
            publisher: publisher.into(),
            kind,
            is_silent,
            install_location: loc.map(str::to_string),
            registry_key_path: None,
            bundle_provider_key: None,
        }
    }

    #[test]
    fn serializes_system_mutex_types_and_allows_safe_parallel_apps() {
        let msi = item(
            "a",
            "VendorA",
            UninstallerKind::Msiexec,
            true,
            Some(r"C:\Apps\A"),
        );
        let choco = item(
            "b",
            "VendorB",
            UninstallerKind::Chocolatey,
            true,
            Some(r"C:\Apps\B"),
        );
        let inno = item(
            "c",
            "VendorC",
            UninstallerKind::InnoSetup,
            true,
            Some(r"C:\Apps\C"),
        );

        assert_eq!(
            can_run_concurrently(&choco, &[&msi], false, 3),
            Err(BatchCollisionReason::SharedSystemMutex)
        );
        assert_eq!(can_run_concurrently(&inno, &[&msi], false, 3), Ok(()));
        assert_eq!(
            can_run_concurrently(&msi, &[], true, 3),
            Err(BatchCollisionReason::ExternalMsiActive)
        );
    }

    #[test]
    fn enforces_one_loud_limit_same_publisher_and_path_overlap() {
        let loud1 = item(
            "a",
            "VendorA",
            UninstallerKind::Nsis,
            false,
            Some(r"C:\Apps\A"),
        );
        let loud2 = item(
            "b",
            "VendorB",
            UninstallerKind::InnoSetup,
            false,
            Some(r"C:\Apps\B"),
        );
        assert_eq!(
            can_run_concurrently(&loud2, &[&loud1], false, 3),
            Err(BatchCollisionReason::OneLoudLimit)
        );

        let same_pub = item(
            "c",
            "vendora",
            UninstallerKind::InnoSetup,
            true,
            Some(r"C:\Apps\C"),
        );
        assert_eq!(
            can_run_concurrently(&same_pub, &[&loud1], false, 3),
            Err(BatchCollisionReason::SamePublisher)
        );

        let nested_dir = item(
            "d",
            "Other",
            UninstallerKind::InnoSetup,
            true,
            Some(r"C:\Apps\A\Sub"),
        );
        assert_eq!(
            can_run_concurrently(&nested_dir, &[&loud1], false, 3),
            Err(BatchCollisionReason::OverlappingInstallPath)
        );

        assert!(!can_skip_active_item(UninstallerKind::Msiexec, false));
        assert!(can_skip_active_item(UninstallerKind::Msiexec, true));
        assert!(can_skip_active_item(UninstallerKind::InnoSetup, false));
    }
}
