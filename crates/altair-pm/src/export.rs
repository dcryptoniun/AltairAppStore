use altair_core::{InstalledApp, PackageSourceKind};
use chrono::Utc;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct WingetImportRoot<'a> {
    #[serde(rename = "$schema")]
    schema: &'a str,
    creation_date: String,
    sources: Vec<WingetImportSourceBlock<'a>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct WingetImportSourceBlock<'a> {
    packages: Vec<WingetImportPkg<'a>>,
    source_details: WingetImportSourceDetails<'a>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct WingetImportPkg<'a> {
    package_identifier: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct WingetImportSourceDetails<'a> {
    argument: &'a str,
    identifier: &'a str,
    name: &'a str,
    #[serde(rename = "Type")]
    source_type: &'a str,
}

/// Generates a native `winget import` JSON manifest (`schema 2.0`) from installed packages.
pub fn export_winget_import_json(apps: &[InstalledApp]) -> anyhow::Result<String> {
    let mut ids: Vec<&str> = apps
        .iter()
        .filter(|a| a.source == PackageSourceKind::Winget || a.winget_id.is_some())
        .map(|a| a.winget_id.as_deref().unwrap_or(&a.id))
        .filter(|id| !id.trim().is_empty())
        .collect();
    ids.sort_unstable();
    ids.dedup_by(|a, b| a.eq_ignore_ascii_case(b));

    let root = WingetImportRoot {
        schema: "https://aka.ms/winget-packages.schema.2.0.json",
        creation_date: Utc::now().to_rfc3339(),
        sources: vec![WingetImportSourceBlock {
            packages: ids
                .into_iter()
                .map(|id| WingetImportPkg {
                    package_identifier: id,
                })
                .collect(),
            source_details: WingetImportSourceDetails {
                argument: "https://cdn.winget.microsoft.com/cache",
                identifier: "Microsoft.Winget.Source_8wekyb3d8bbwe",
                name: "winget",
                source_type: "Microsoft.PreIndexed.Package",
            },
        }],
    };
    Ok(serde_json::to_string_pretty(&root)?)
}

/// Generates a standalone PowerShell provisioning script (`.ps1`) covering WinGet, Scoop, and Chocolatey apps.
pub fn export_powershell_bootstrap(title: &str, apps: &[InstalledApp]) -> String {
    let mut winget_ids: Vec<&str> = Vec::new();
    let mut scoop_ids: Vec<&str> = Vec::new();
    let mut choco_ids: Vec<&str> = Vec::new();

    for app in apps {
        match app.source {
            PackageSourceKind::Winget => {
                winget_ids.push(app.winget_id.as_deref().unwrap_or(&app.id));
            }
            PackageSourceKind::Scoop => scoop_ids.push(&app.id),
            PackageSourceKind::Chocolatey => choco_ids.push(&app.id),
            _ => {
                if let Some(wg) = &app.winget_id {
                    winget_ids.push(wg);
                }
            }
        }
    }

    winget_ids.sort_unstable();
    winget_ids.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    scoop_ids.sort_unstable();
    scoop_ids.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    choco_ids.sort_unstable();
    choco_ids.dedup_by(|a, b| a.eq_ignore_ascii_case(b));

    let mut out = String::new();
    out.push_str("#requires -Version 5.1\n");
    out.push_str(&format!(
        "# Altair App Store Provisioning Script — {title}\n"
    ));
    out.push_str(&format!("# Generated: {}\n\n", Utc::now().to_rfc3339()));
    out.push_str("$ErrorActionPreference = 'Continue'\n\n");

    if !winget_ids.is_empty() {
        out.push_str("Write-Host 'Installing WinGet packages...' -ForegroundColor Cyan\n");
        out.push_str("$wingetIds = @(\n");
        for id in winget_ids {
            out.push_str(&format!("    '{}'\n", id.replace('\'', "''")));
        }
        out.push_str(")\n");
        out.push_str("foreach ($id in $wingetIds) {\n");
        out.push_str(
            "    winget install --id $id --exact --silent --accept-package-agreements --accept-source-agreements\n",
        );
        out.push_str("}\n\n");
    }

    if !scoop_ids.is_empty() {
        out.push_str("if (Get-Command scoop -ErrorAction SilentlyContinue) {\n");
        out.push_str("    Write-Host 'Installing Scoop packages...' -ForegroundColor Cyan\n");
        let joined = scoop_ids
            .iter()
            .map(|id| format!("'{}'", id.replace('\'', "''")))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "    foreach ($pkg in @({joined})) {{ scoop install $pkg }}\n"
        ));
        out.push_str("}\n\n");
    }

    if !choco_ids.is_empty() {
        out.push_str("if (Get-Command choco -ErrorAction SilentlyContinue) {\n");
        out.push_str("    Write-Host 'Installing Chocolatey packages...' -ForegroundColor Cyan\n");
        let joined = choco_ids
            .iter()
            .map(|id| format!("'{}'", id.replace('\'', "''")))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "    foreach ($pkg in @({joined})) {{ choco install $pkg -y }}\n"
        ));
        out.push_str("}\n");
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app(id: &str, src: PackageSourceKind) -> InstalledApp {
        InstalledApp {
            id: id.into(),
            name: id.into(),
            publisher: "Pub".into(),
            installed_version: "1.0".into(),
            available_version: None,
            source: src,
            winget_id: (src == PackageSourceKind::Winget).then(|| id.into()),
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            install_scope: None,
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        }
    }

    #[test]
    fn generates_winget_import_json_and_ps1_script() {
        let apps = vec![
            sample_app("Mozilla.Firefox", PackageSourceKind::Winget),
            sample_app("ripgrep", PackageSourceKind::Scoop),
            sample_app("sysinternals", PackageSourceKind::Chocolatey),
        ];

        let json = export_winget_import_json(&apps).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        let pkgs = parsed["Sources"][0]["Packages"].as_array().unwrap();
        assert_eq!(pkgs.len(), 1);
        assert_eq!(pkgs[0]["PackageIdentifier"], "Mozilla.Firefox");

        let ps1 = export_powershell_bootstrap("Workstation", &apps);
        assert!(ps1.contains("Mozilla.Firefox"));
        assert!(ps1.contains("scoop install $pkg"));
        assert!(ps1.contains("choco install $pkg -y"));
    }
}
