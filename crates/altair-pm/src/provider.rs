use altair_core::{InstallScope, InstalledApp, PackageSourceKind, TargetArch};
use anyhow::Result;
use tokio::sync::mpsc;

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

/// Unified interface implemented by WinGet, Scoop, Chocolatey, and GitHub Releases backends.
pub trait PackageProvider: Send + Sync {
    fn kind(&self) -> PackageSourceKind;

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
