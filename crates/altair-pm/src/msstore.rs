use crate::process::validate_package_identifier;
use crate::provider::{
    InstallRequest, PackageProvider, PackageUpdateInfo, ProgressEvent, ProviderError,
};
use crate::winget::{
    WingetProvider, WingetSearchHit, parse_winget_search_table, try_parse_winget_list_table,
    try_parse_winget_upgrade_table,
};
use altair_core::{InstalledApp, PackageSourceKind};
use anyhow::{Context, Result, anyhow};
use std::process::Stdio;
use tokio::process::Command;
use tokio::sync::mpsc;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Returns `true` when `raw_id` identifies an installed MSIX package (`MSIX\...`).
pub fn is_msix_package_id(raw_id: &str) -> bool {
    let trimmed = raw_id.trim();
    trimmed.len() > 5 && trimmed[..5].eq_ignore_ascii_case("msix\\")
}

/// Returns `true` for Microsoft Store / Windows MSIX system framework and inbox OS
/// packages that must never be surfaced as removable apps or uninstalled by end users.
pub fn is_msstore_framework_id(raw_id: &str) -> bool {
    let low = raw_id.trim().to_ascii_lowercase();
    let clean = low.strip_prefix("msix\\").unwrap_or(&low);
    clean.starts_with("windows.")
        || clean.starts_with("microsoftwindows.")
        || clean.contains("microsoft.windowsappruntime")
        || clean.contains("microsoft.ui.xaml")
        || clean.contains("microsoft.vclibs")
        || clean.contains("microsoft.net.native")
        || clean.contains("microsoft.winjs")
        || clean.contains("microsoft.win32webviewhost")
        || clean.contains("microsoft.directx")
        || clean.contains("microsoft.advertising")
        || clean.contains("microsoft.services.store")
        || clean.starts_with("microsoft.desktopappinstaller")
        || clean.starts_with("microsoft.storepurchaseapp")
        || clean.starts_with("microsoft.windowsstore")
        || clean.starts_with("microsoft.languageexperiencepack")
        || clean.starts_with("microsoft.applicationcompatibilityenhancements")
        || clean.starts_with("microsoft.xboxspeechtotextoverlay")
        || clean.starts_with("microsoft.winget.")
}

/// Parses `winget list --source msstore` table output, excluding OS/MSIX frameworks.
pub fn parse_msstore_list_table(raw: &str) -> Result<Vec<InstalledApp>> {
    let parsed = try_parse_winget_list_table(raw)?;
    Ok(parsed
        .into_iter()
        .filter(|a| !is_msstore_framework_id(&a.id) && !is_msstore_framework_id(&a.name))
        .map(|mut app| {
            app.source = PackageSourceKind::MsStore;
            app.winget_id = Some(app.id.clone());
            app
        })
        .collect())
}

/// Parses `winget upgrade --source msstore` table output, excluding OS/MSIX frameworks.
pub fn parse_msstore_upgrade_table(raw: &str) -> Result<Vec<PackageUpdateInfo>> {
    let parsed = try_parse_winget_upgrade_table(raw)?;
    Ok(parsed
        .into_iter()
        .filter(|u| !is_msstore_framework_id(&u.package_id) && !is_msstore_framework_id(&u.name))
        .map(|mut u| {
            u.source = PackageSourceKind::MsStore;
            u
        })
        .collect())
}

/// Microsoft Store provider backed natively by `winget --source msstore` + Store MSIX filtering.
#[derive(Debug, Default, Clone)]
pub struct MsStoreProvider;

impl MsStoreProvider {
    pub fn new() -> Self {
        Self
    }

    pub(crate) fn build_upgrade_args(id: &str) -> Vec<String> {
        let mut args = vec![
            "upgrade".to_string(),
            "--id".to_string(),
            id.to_string(),
            "--exact".to_string(),
        ];
        if !is_msix_package_id(id) {
            args.push("--source".to_string());
            args.push("msstore".to_string());
        }
        args.extend([
            "--silent".to_string(),
            "--accept-package-agreements".to_string(),
            "--accept-source-agreements".to_string(),
            "--disable-interactivity".to_string(),
        ]);
        args
    }

    pub(crate) fn build_uninstall_args(id: &str) -> Vec<String> {
        let mut args = vec![
            "uninstall".to_string(),
            "--id".to_string(),
            id.to_string(),
            "--exact".to_string(),
        ];
        if !is_msix_package_id(id) {
            args.push("--source".to_string());
            args.push("msstore".to_string());
        }
        args.extend([
            "--silent".to_string(),
            "--accept-source-agreements".to_string(),
            "--disable-interactivity".to_string(),
        ]);
        args
    }

    async fn run_capture(args: &[&str]) -> Result<String> {
        let wg_exe = crate::tool_paths::resolve_winget_program();
        let mut cmd = Command::new(&wg_exe);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = match cmd.output().await {
            Ok(out) => out,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(ProviderError::Unavailable("Microsoft Store (WinGet)".into()).into());
            }
            Err(err) => return Err(err).context("Failed to execute winget --source msstore"),
        };
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() && stdout.trim().is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ProviderError::CommandFailed {
                program: "winget".into(),
                code: output.status.code(),
                summary: format!(
                    "Microsoft Store query failed{}",
                    output
                        .status
                        .code()
                        .map(|c| format!(" (exit {c})"))
                        .unwrap_or_default()
                ),
                detail: stderr.into_owned(),
            }
            .into());
        }
        Ok(stdout)
    }

    /// Queries the live Microsoft Store catalog via `winget search --source msstore`.
    pub async fn search_packages(&self, query: &str, limit: usize) -> Result<Vec<WingetSearchHit>> {
        let trimmed = query.trim();
        if trimmed.len() < 2 {
            return Ok(Vec::new());
        }
        let wg_exe = crate::tool_paths::resolve_winget_program();
        let mut cmd = Command::new(&wg_exe);
        cmd.args([
            "search",
            "--query",
            trimmed,
            "--source",
            "msstore",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd
            .output()
            .await
            .context("Failed to search Microsoft Store via WinGet")?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() {
            if stdout.contains("No package found") {
                return Ok(Vec::new());
            }
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stdout.trim().is_empty() {
                return Err(anyhow!(
                    "winget search --source msstore exited with {}: {}",
                    output.status,
                    stderr
                ));
            }
        }
        let mut hits: Vec<WingetSearchHit> = parse_winget_search_table(&stdout)
            .into_iter()
            .filter(|h| !is_msstore_framework_id(&h.id))
            .collect();
        hits.truncate(limit);
        Ok(hits)
    }
}

impl PackageProvider for MsStoreProvider {
    fn kind(&self) -> PackageSourceKind {
        PackageSourceKind::MsStore
    }

    fn requires_elevation(
        &self,
        _package_id: &str,
        _scope: Option<altair_core::InstallScope>,
    ) -> bool {
        false
    }

    async fn is_available(&self) -> bool {
        WingetProvider::new().is_available().await
    }

    async fn list_installed(&self) -> Result<Vec<InstalledApp>> {
        let output = Self::run_capture(&[
            "list",
            "--source",
            "msstore",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .await?;
        parse_msstore_list_table(&output)
    }

    async fn list_updates(&self) -> Result<Vec<PackageUpdateInfo>> {
        let output = Self::run_capture(&[
            "upgrade",
            "--source",
            "msstore",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .await?;
        parse_msstore_upgrade_table(&output)
    }

    async fn install(&self, req: &InstallRequest, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let id = validate_package_identifier(&req.package_id, "Store product ID")?;
        let mut args = vec![
            "install".to_string(),
            "--id".to_string(),
            id,
            "--exact".to_string(),
            "--source".to_string(),
            "msstore".to_string(),
            "--accept-package-agreements".to_string(),
            "--accept-source-agreements".to_string(),
            "--disable-interactivity".to_string(),
        ];
        args.push(if req.interactive {
            "--interactive".to_string()
        } else {
            "--silent".to_string()
        });
        WingetProvider::run_streaming_args(args, tx).await
    }

    async fn upgrade(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let id = validate_package_identifier(package_id, "Store product ID")?;
        WingetProvider::run_streaming_args(Self::build_upgrade_args(&id), tx).await
    }

    async fn uninstall(&self, package_id: &str, tx: mpsc::Sender<ProgressEvent>) -> Result<()> {
        let id = validate_package_identifier(package_id, "Store product ID")?;
        WingetProvider::run_streaming_args(Self::build_uninstall_args(&id), tx).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msstore_parser_retags_source_and_filters_system_frameworks() {
        let sample = "\r\nName                           Id                                Version   Available Source\r\n-----------------------------------------------------------------------------------------------\r\nPowerToys (Preview)            XP89DCGQ3K6VLD                    0.86.0    0.87.1    msstore\r\nWindowsAppRuntime.1.8          Microsoft.WindowsAppRuntime.1.8   1.8.10    1.8.12    msstore\r\n";
        let apps = parse_msstore_list_table(sample).unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].id, "XP89DCGQ3K6VLD");
        assert_eq!(apps[0].source, PackageSourceKind::MsStore);

        let upds = parse_msstore_upgrade_table(sample).unwrap();
        assert_eq!(upds.len(), 1);
        assert_eq!(upds[0].source, PackageSourceKind::MsStore);
        assert_eq!(upds[0].available_version, "0.87.1");
    }

    #[test]
    fn msstore_command_builders_omit_source_flag_for_local_msix_ids() {
        let store_uninst = MsStoreProvider::build_uninstall_args("9NCBCSZSJRSB");
        assert!(
            store_uninst
                .windows(2)
                .any(|w| w == ["--source", "msstore"])
        );

        let msix_id = "MSIX\\Microsoft.AV1VideoExtension_2.0.35.0_x64__8wekyb3d8bbwe";
        let msix_uninst = MsStoreProvider::build_uninstall_args(msix_id);
        assert!(!msix_uninst.iter().any(|a| a == "--source"));
        assert!(msix_uninst.contains(&msix_id.to_string()));

        let msix_upg = MsStoreProvider::build_upgrade_args(msix_id);
        assert!(!msix_upg.iter().any(|a| a == "--source"));
    }

    #[test]
    fn msstore_framework_filter_blocks_os_packs_but_keeps_store_extensions() {
        assert!(is_msstore_framework_id(
            "MSIX\\Microsoft.LanguageExperiencePacken-GB_26100.137.259.0_neutral__8wekyb3d8bbwe"
        ));
        assert!(is_msstore_framework_id(
            "MSIX\\MicrosoftWindows.CrossDevice_1.26102.73.0_x64__cw5n1h2txyewy"
        ));
        assert!(!is_msstore_framework_id(
            "MSIX\\Microsoft.AV1VideoExtension_2.0.35.0_x64__8wekyb3d8bbwe"
        ));
        assert!(!is_msstore_framework_id(
            "MSIX\\Microsoft.AVCEncoderVideoExtension_1.1.47.0_x64__8wekyb3d8bbwe"
        ));
    }
}
