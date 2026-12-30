use altair_core::{InstallScope, InstalledApp, PackageSourceKind, TargetArch};
use anyhow::Result;
use thiserror::Error;
use tokio::sync::mpsc;

/// Structured error taxonomy across WinGet, Scoop, Chocolatey, GitHub, and CLI boundaries.
#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("{0} is not installed or unavailable on PATH")]
    Unavailable(String),
    #[error("{0}")]
    Unsupported(String),
    #[error("Invalid package identifier: {0}")]
    InvalidInput(String),
    #[error("Package not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Cancelled(String),
    #[error("{summary}")]
    PartialFailure {
        succeeded: usize,
        failed: usize,
        summary: String,
    },
    #[error("{summary}")]
    CommandFailed {
        program: String,
        code: Option<i32>,
        summary: String,
        detail: String,
    },
}

impl ProviderError {
    /// Returns a concise, single-line summary suitable for UI banners, toasts, and CLI stderr.
    pub fn concise_summary(&self) -> &str {
        match self {
            Self::Unavailable(msg)
            | Self::Unsupported(msg)
            | Self::InvalidInput(msg)
            | Self::NotFound(msg)
            | Self::Cancelled(msg) => msg,
            Self::PartialFailure { summary, .. } | Self::CommandFailed { summary, .. } => summary,
        }
    }
}

/// Converts any error into a concise single-line summary for UI banners and toasts
/// (preserving verbose diagnostics in Queue Terminal / Audit Logs).
pub fn concise_error(err: &anyhow::Error) -> String {
    if let Some(pe) = err.downcast_ref::<ProviderError>() {
        return pe.concise_summary().to_string();
    }
    let raw = err.to_string();
    let first_line = raw
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("Operation failed");
    const MAX_LEN: usize = 140;
    if first_line.chars().count() <= MAX_LEN {
        first_line.to_string()
    } else {
        let mut out: String = first_line.chars().take(MAX_LEN - 3).collect();
        out.push_str("...");
        out
    }
}

/// Options controlling how a package is installed.
#[derive(Debug, Clone)]
pub struct InstallRequest {
    pub package_id: String,
    pub source: PackageSourceKind,
    pub scope: InstallScope,
    pub arch: TargetArch,
    pub interactive: bool,
    pub custom_location: Option<String>,
    pub custom_args: Option<String>,
    pub version: Option<String>,
    pub skip_hash_check: bool,
    pub prefer_portable: bool,
}

/// Available update reported by a package manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageUpdateInfo {
    pub package_id: String,
    pub name: String,
    pub current_version: String,
    pub available_version: String,
    pub source: PackageSourceKind,
}

/// Streaming progress and log events emitted during install/upgrade/uninstall.
#[derive(Debug, Clone)]
pub enum ProgressEvent {
    Status(String),
    Progress {
        percent: f32,
        speed_mbps: Option<f32>,
    },
    LogLine(String),
}

impl ProgressEvent {
    /// Emits a `ProgressEvent::Progress` guaranteed to be finite and within `0.0..=100.0`.
    pub fn bounded_progress(percent: f32, speed_mbps: Option<f32>) -> Self {
        let pct = if percent.is_finite() {
            percent.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let speed = speed_mbps.filter(|v| v.is_finite() && *v >= 0.0);
        Self::Progress {
            percent: pct,
            speed_mbps: speed,
        }
    }
}

/// Health status reported for an individual package manager during an inventory/update scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProviderHealthState {
    Ready,
    Disabled,
    Unavailable,
    ScanFailed,
    OfflineSkipped,
    #[default]
    NotScanned,
}

impl ProviderHealthState {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Disabled => "Disabled",
            Self::Unavailable => "Unavailable",
            Self::ScanFailed => "Scan Failed",
            Self::OfflineSkipped => "Offline",
            Self::NotScanned => "Pending",
        }
    }
}

/// Per-provider diagnostic record emitted during `refresh_installed_inventory`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderDiagnosticEntry {
    pub source: PackageSourceKind,
    pub label: String,
    pub inventory_state: ProviderHealthState,
    pub update_state: ProviderHealthState,
    pub inventory_count: usize,
    pub update_count: usize,
    pub error_summary: Option<String>,
    pub last_checked_hms: Option<String>,
    pub last_successful_scan_at: Option<String>,
}

impl ProviderDiagnosticEntry {
    /// Returns a concise human-readable freshness label distinguishing live, cached, and disabled states.
    pub fn freshness_label(&self) -> String {
        if self.inventory_state == ProviderHealthState::Disabled {
            return "Disabled".to_string();
        }
        let ok = self.inventory_state == ProviderHealthState::Ready
            && self.update_state == ProviderHealthState::Ready;
        if ok {
            if let Some(ts) = self
                .last_successful_scan_at
                .as_deref()
                .or(self.last_checked_hms.as_deref())
            {
                format!("Last ok {ts}")
            } else {
                "Updated just now".to_string()
            }
        } else if let Some(prev_ok) = self.last_successful_scan_at.as_deref() {
            format!("Unavailable (cached {prev_ok})")
        } else if let Some(ts) = self.last_checked_hms.as_deref() {
            format!("Checked {ts}")
        } else {
            self.update_state.badge_label().to_string()
        }
    }
}

/// Aggregated status report across WinGet, Scoop, Chocolatey, and Windows Registry ARP scans.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryScanReport {
    pub providers: Vec<ProviderDiagnosticEntry>,
}

impl InventoryScanReport {
    pub fn has_failures(&self) -> bool {
        self.providers.iter().any(|p| {
            p.inventory_state == ProviderHealthState::ScanFailed
                || p.update_state == ProviderHealthState::ScanFailed
        })
    }

    pub fn failed_summary(&self) -> Option<String> {
        let msgs: Vec<String> = self
            .providers
            .iter()
            .filter(|p| {
                p.inventory_state == ProviderHealthState::ScanFailed
                    || p.update_state == ProviderHealthState::ScanFailed
            })
            .map(|p| match &p.error_summary {
                Some(err) => format!("{}: {err}", p.label),
                None => format!("{} scan failed", p.label),
            })
            .collect();
        if msgs.is_empty() {
            None
        } else {
            Some(msgs.join(" • "))
        }
    }

    pub fn entry_for(&self, source: PackageSourceKind) -> Option<&ProviderDiagnosticEntry> {
        self.providers.iter().find(|p| p.source == source)
    }
}

/// Unified interface implemented by WinGet, Scoop, Chocolatey, and GitHub Releases backends.
pub trait PackageProvider: Send + Sync {
    fn kind(&self) -> PackageSourceKind;

    /// Returns `true` when operating on `package_id` with `scope` is expected to require UAC elevation.
    fn requires_elevation(
        &self,
        _package_id: &str,
        scope: Option<altair_core::InstallScope>,
    ) -> bool {
        matches!(scope, Some(altair_core::InstallScope::Machine))
    }

    fn is_available(&self) -> impl std::future::Future<Output = bool> + Send;

    fn list_installed(&self)
    -> impl std::future::Future<Output = Result<Vec<InstalledApp>>> + Send;

    fn list_updates(
        &self,
    ) -> impl std::future::Future<Output = Result<Vec<PackageUpdateInfo>>> + Send;

    fn install(
        &self,
        req: &InstallRequest,
        tx: mpsc::Sender<ProgressEvent>,
    ) -> impl std::future::Future<Output = Result<()>> + Send;

    fn upgrade(
        &self,
        package_id: &str,
        tx: mpsc::Sender<ProgressEvent>,
    ) -> impl std::future::Future<Output = Result<()>> + Send;

    fn uninstall(
        &self,
        package_id: &str,
        tx: mpsc::Sender<ProgressEvent>,
    ) -> impl std::future::Future<Output = Result<()>> + Send;
}
