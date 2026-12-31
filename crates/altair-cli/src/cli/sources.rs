use altair_core::{AltairSettings, PackageSourceKind};
use altair_pm::{
    BunProvider, CargoProvider, ChocoProvider, DotNetToolProvider, MsStoreProvider, NpmProvider,
    PackageProvider, PipProvider, PipxProvider, PowerShellGalleryProvider, ScoopProvider,
    UvToolProvider, VcpkgProvider, validate_cargo_crate_id, validate_dotnet_tool_id,
    validate_npm_package_id, validate_package_identifier, validate_psgallery_module_id,
    validate_python_tool_name, validate_scoop_target, validate_vcpkg_port_id,
};

const ACCEPTED_CLI_SOURCES: &str = "winget, msstore (store), scoop, choco (chocolatey), github (gh), npm, pipx, uv (uv-tool), dotnet (dotnet-tool), cargo, psgallery (powershell), bun, pip, vcpkg, unknown (folder, unmanaged)";

pub(super) fn canonical_source_slug(src: PackageSourceKind) -> &'static str {
    match src {
        PackageSourceKind::Winget => "winget",
        PackageSourceKind::MsStore => "msstore",
        PackageSourceKind::Scoop => "scoop",
        PackageSourceKind::Chocolatey => "choco",
        PackageSourceKind::GitHub => "github",
        PackageSourceKind::Npm => "npm",
        PackageSourceKind::Pipx => "pipx",
        PackageSourceKind::UvTool => "uv",
        PackageSourceKind::DotNet => "dotnet",
        PackageSourceKind::Cargo => "cargo",
        PackageSourceKind::PowerShellGallery => "psgallery",
        PackageSourceKind::Bun => "bun",
        PackageSourceKind::Pip => "pip",
        PackageSourceKind::Vcpkg => "vcpkg",
        PackageSourceKind::Unknown => "unknown",
    }
}

pub(super) fn parse_cli_source_filter(raw: &str) -> std::result::Result<PackageSourceKind, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "winget" => Ok(PackageSourceKind::Winget),
        "msstore" | "store" => Ok(PackageSourceKind::MsStore),
        "scoop" => Ok(PackageSourceKind::Scoop),
        "choco" | "chocolatey" => Ok(PackageSourceKind::Chocolatey),
        "github" | "gh" => Ok(PackageSourceKind::GitHub),
        "npm" => Ok(PackageSourceKind::Npm),
        "pipx" => Ok(PackageSourceKind::Pipx),
        "uv" | "uv-tool" => Ok(PackageSourceKind::UvTool),
        "dotnet" | "dotnet-tool" => Ok(PackageSourceKind::DotNet),
        "cargo" => Ok(PackageSourceKind::Cargo),
        "psgallery" | "powershell" => Ok(PackageSourceKind::PowerShellGallery),
        "bun" => Ok(PackageSourceKind::Bun),
        "pip" => Ok(PackageSourceKind::Pip),
        "vcpkg" => Ok(PackageSourceKind::Vcpkg),
        "unknown" | "folder" | "unmanaged" => Ok(PackageSourceKind::Unknown),
        other => Err(format!(
            "Unknown source filter `{other}`. Accepted values: {ACCEPTED_CLI_SOURCES}"
        )),
    }
}

pub(super) fn source_matches_cli_filter(src: PackageSourceKind, filter_slug: &str) -> bool {
    canonical_source_slug(src).eq_ignore_ascii_case(filter_slug)
}

/// Collects the unified local installed-app inventory matching the GUI Library pipeline:
/// Registry ARP + GitHub portable receipts across all enabled drives/roots + Scoop local installs
/// + multi-drive/custom scan folders & pinned single-app folders.
pub(super) async fn collect_unified_local_inventory(
    settings: &AltairSettings,
) -> anyhow::Result<altair_pm::DriveScanResult> {
    let settings_bg = settings.clone();
    let scoop_res = if settings.enable_scoop {
        let scoop = altair_pm::ScoopProvider::new();
        if scoop.is_available().await {
            match scoop.list_installed().await {
                Ok(list) => list,
                Err(err) => {
                    eprintln!(
                        "[altair warn] Scoop local inventory scan failed: {}",
                        altair_pm::concise_error(&err)
                    );
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    tokio::task::spawn_blocking(move || {
        let drives = altair_pm::list_available_drives();
        let portable_roots = altair_pm::resolve_portable_roots(&settings_bg, &drives);
        let reg = altair_pm::scan_registry_installed_apps();
        let portable_gh = altair_pm::scan_portable_github_apps_in_roots(&portable_roots);

        let checked_hms = chrono::Local::now().format("%H:%M:%S").to_string();
        let mut partitions = vec![altair_pm::ProviderScanPartition {
            source: PackageSourceKind::GitHub,
            diagnostic: altair_pm::ProviderDiagnosticEntry {
                source: PackageSourceKind::GitHub,
                label: "GitHub Portable".to_string(),
                inventory_state: altair_pm::ProviderHealthState::Ready,
                update_state: altair_pm::ProviderHealthState::Ready,
                inventory_count: portable_gh.len(),
                update_count: 0,
                error_summary: None,
                last_checked_hms: Some(checked_hms.clone()),
                last_successful_scan_at: None,
            },
            installed: portable_gh,
            updates: Vec::new(),
        }];
        if !scoop_res.is_empty() {
            partitions.push(altair_pm::ProviderScanPartition {
                source: PackageSourceKind::Scoop,
                diagnostic: altair_pm::ProviderDiagnosticEntry {
                    source: PackageSourceKind::Scoop,
                    label: "Scoop".to_string(),
                    inventory_state: altair_pm::ProviderHealthState::Ready,
                    update_state: altair_pm::ProviderHealthState::Ready,
                    inventory_count: scoop_res.len(),
                    update_count: 0,
                    error_summary: None,
                    last_checked_hms: Some(checked_hms),
                    last_successful_scan_at: None,
                },
                installed: scoop_res,
                updates: Vec::new(),
            });
        }

        let mut merged = altair_pm::merge_provider_partitions(&partitions, reg, &[], &[], &[]);
        let mut fs_res = altair_pm::scan_custom_and_drive_apps_with_report(
            &settings_bg,
            &drives,
            &merged.installed,
        );
        merged.installed.extend(fs_res.apps);
        merged
            .installed
            .sort_by_key(|a| a.name.to_ascii_lowercase());
        fs_res.apps = merged.installed;
        fs_res
    })
    .await
    .map_err(|join_err| anyhow::anyhow!("Local inventory scan task failed: {join_err}"))
}

pub(super) fn parse_cli_target_spec(
    raw: &str,
) -> std::result::Result<(Option<PackageSourceKind>, String), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Package ID cannot be empty".into());
    }
    if let Some((prefix, rest)) = trimmed.split_once(':') {
        let source = match prefix.to_ascii_lowercase().as_str() {
            "msstore" | "store" => PackageSourceKind::MsStore,
            "npm" => PackageSourceKind::Npm,
            "pipx" => PackageSourceKind::Pipx,
            "uv" | "uv-tool" => PackageSourceKind::UvTool,
            "dotnet" | "dotnet-tool" => PackageSourceKind::DotNet,
            "cargo" => PackageSourceKind::Cargo,
            "psgallery" | "powershell" => PackageSourceKind::PowerShellGallery,
            "bun" => PackageSourceKind::Bun,
            "pip" => PackageSourceKind::Pip,
            "vcpkg" => PackageSourceKind::Vcpkg,
            "scoop" => PackageSourceKind::Scoop,
            "choco" | "chocolatey" => PackageSourceKind::Chocolatey,
            "winget" => PackageSourceKind::Winget,
            _ => {
                return Err(format!("Unknown source prefix `{prefix}:` in `{trimmed}`"));
            }
        };
        let clean = match source {
            PackageSourceKind::Npm | PackageSourceKind::Bun => {
                validate_npm_package_id(rest).map_err(|e| e.to_string())?
            }
            PackageSourceKind::Pipx | PackageSourceKind::UvTool | PackageSourceKind::Pip => {
                validate_python_tool_name(rest).map_err(|e| e.to_string())?
            }
            PackageSourceKind::DotNet => {
                validate_dotnet_tool_id(rest).map_err(|e| e.to_string())?
            }
            PackageSourceKind::Cargo => validate_cargo_crate_id(rest).map_err(|e| e.to_string())?,
            PackageSourceKind::PowerShellGallery => {
                validate_psgallery_module_id(rest).map_err(|e| e.to_string())?
            }
            PackageSourceKind::Vcpkg => validate_vcpkg_port_id(rest).map_err(|e| e.to_string())?,
            PackageSourceKind::Scoop => {
                match validate_scoop_target(rest).map_err(|e| e.to_string())? {
                    (Some(b), p) => format!("{b}/{p}"),
                    (None, p) => p.to_string(),
                }
            }
            _ => validate_package_identifier(rest, "package ID").map_err(|e| e.to_string())?,
        };
        return Ok((Some(source), clean));
    }

    if trimmed.starts_with('@') {
        let clean = validate_npm_package_id(trimmed).map_err(|e| e.to_string())?;
        return Ok((Some(PackageSourceKind::Npm), clean));
    }
    if trimmed.contains('/') {
        let clean = match validate_scoop_target(trimmed).map_err(|e| e.to_string())? {
            (Some(b), p) => format!("{b}/{p}"),
            (None, p) => p.to_string(),
        };
        return Ok((Some(PackageSourceKind::Scoop), clean));
    }
    let clean = validate_package_identifier(trimmed, "package ID").map_err(|e| e.to_string())?;
    Ok((None, clean))
}

pub(super) async fn detect_cli_target_source(
    settings: &AltairSettings,
    id: &str,
) -> PackageSourceKind {
    if id.starts_with('@') {
        return PackageSourceKind::Npm;
    }
    if id.contains('/') {
        return PackageSourceKind::Scoop;
    }
    if settings.enable_scoop {
        let scoop = ScoopProvider::new();
        if scoop.is_available().await
            && let Ok(installed) = scoop.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Scoop;
        }
    }
    if settings.enable_chocolatey && !id.contains('.') {
        let choco = ChocoProvider::new();
        if choco.is_available().await
            && let Ok(installed) = choco.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Chocolatey;
        }
    }
    if settings.enable_npm {
        let npm = NpmProvider::new();
        if npm.is_available().await
            && let Ok(installed) = npm.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Npm;
        }
    }
    if settings.enable_pipx {
        let pipx = PipxProvider::new();
        if pipx.is_available().await
            && let Ok(installed) = pipx.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Pipx;
        }
    }
    if settings.enable_uv_tool {
        let uv = UvToolProvider::new();
        if uv.is_available().await
            && let Ok(installed) = uv.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::UvTool;
        }
    }
    if settings.enable_dotnet_tools {
        let dotnet = DotNetToolProvider::new();
        if dotnet.is_available().await
            && let Ok(installed) = dotnet.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::DotNet;
        }
    }
    if settings.enable_cargo {
        let cargo = CargoProvider::new();
        if cargo.is_available().await
            && let Ok(installed) = cargo.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Cargo;
        }
    }
    if settings.enable_bun {
        let bun = BunProvider::new();
        if bun.is_available().await
            && let Ok(installed) = bun.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Bun;
        }
    }
    if settings.enable_psgallery {
        let psg = PowerShellGalleryProvider::new();
        if psg.is_available().await
            && let Ok(installed) = psg.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::PowerShellGallery;
        }
    }
    if settings.enable_pip {
        let pip = PipProvider::new();
        if pip.is_available().await
            && let Ok(installed) = pip.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Pip;
        }
    }
    if settings.enable_vcpkg {
        let vcpkg = VcpkgProvider::new();
        if vcpkg.is_available().await
            && let Ok(installed) = vcpkg.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::Vcpkg;
        }
    }
    if settings.enable_msstore {
        let store = MsStoreProvider::new();
        if store.is_available().await
            && let Ok(installed) = store.list_installed().await
            && installed.iter().any(|a| a.id.eq_ignore_ascii_case(id))
        {
            return PackageSourceKind::MsStore;
        }
    }
    PackageSourceKind::Winget
}
