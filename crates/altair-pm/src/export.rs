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

fn sanitize_ps_comment(raw: &str) -> String {
    raw.chars()
        .map(|c| match c {
            '\r' | '\n' | '\t' => ' ',
            c if c.is_control() => ' ',
            other => other,
        })
        .collect::<String>()
        .trim()
        .to_string()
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

/// Generates a standalone PowerShell provisioning script (`.ps1`) covering WinGet, Scoop, and Chocolatey apps,
/// tracking failures accurately via `$LASTEXITCODE` and returning non-zero when any install fails.
pub fn export_powershell_bootstrap(title: &str, apps: &[InstalledApp]) -> String {
    let safe_title = {
        let s = sanitize_ps_comment(title);
        if s.is_empty() {
            "Provisioning Export".to_string()
        } else {
            s
        }
    };

    let mut winget_ids: Vec<&str> = Vec::new();
    let mut scoop_ids: Vec<&str> = Vec::new();
    let mut choco_ids: Vec<&str> = Vec::new();
    let mut npm_ids: Vec<&str> = Vec::new();
    let mut pipx_ids: Vec<&str> = Vec::new();
    let mut uv_ids: Vec<&str> = Vec::new();
    let mut dotnet_ids: Vec<&str> = Vec::new();

    for app in apps {
        match app.source {
            PackageSourceKind::Winget => {
                let id = app.winget_id.as_deref().unwrap_or(&app.id).trim();
                if crate::validate_package_identifier(id, "WinGet package ID").is_ok() {
                    winget_ids.push(id);
                }
            }
            PackageSourceKind::Scoop => {
                let id = app.id.trim();
                if crate::validate_scoop_target(id).is_ok() {
                    scoop_ids.push(id);
                }
            }
            PackageSourceKind::Chocolatey => {
                let id = app.id.trim();
                if crate::validate_package_identifier(id, "Chocolatey package ID").is_ok() {
                    choco_ids.push(id);
                }
            }
            PackageSourceKind::Npm => {
                let id = app.id.trim();
                if crate::validate_npm_package_id(id).is_ok() {
                    npm_ids.push(id);
                }
            }
            PackageSourceKind::Pipx => {
                let id = app.id.trim();
                if crate::validate_python_tool_name(id).is_ok() {
                    pipx_ids.push(id);
                }
            }
            PackageSourceKind::UvTool => {
                let id = app.id.trim();
                if crate::validate_python_tool_name(id).is_ok() {
                    uv_ids.push(id);
                }
            }
            PackageSourceKind::DotNet => {
                let id = app.id.trim();
                if crate::validate_dotnet_tool_id(id).is_ok() {
                    dotnet_ids.push(id);
                }
            }
            _ => {
                if let Some(wg) = &app.winget_id {
                    let id = wg.trim();
                    if crate::validate_package_identifier(id, "WinGet package ID").is_ok() {
                        winget_ids.push(id);
                    }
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
    npm_ids.sort_unstable();
    npm_ids.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    pipx_ids.sort_unstable();
    pipx_ids.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    uv_ids.sort_unstable();
    uv_ids.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    dotnet_ids.sort_unstable();
    dotnet_ids.dedup_by(|a, b| a.eq_ignore_ascii_case(b));

    let mut out = String::new();
    out.push_str("#requires -Version 5.1\n");
    out.push_str(&format!(
        "# Altair App Store Provisioning Script — {safe_title}\n"
    ));
    out.push_str(&format!("# Generated: {}\n\n", Utc::now().to_rfc3339()));
    out.push_str("$ErrorActionPreference = 'Continue'\n");
    out.push_str("$__failed = [System.Collections.Generic.List[string]]::new()\n\n");

    if !winget_ids.is_empty() {
        out.push_str("Write-Host 'Installing WinGet packages...' -ForegroundColor Cyan\n");
        out.push_str("$wingetIds = @(\n");
        for id in winget_ids {
            out.push_str(&format!("    '{}'\n", ps_single_quote(id)));
        }
        out.push_str(")\n");
        out.push_str("foreach ($id in $wingetIds) {\n");
        out.push_str("    $global:LASTEXITCODE = 0\n");
        out.push_str(
            "    winget install --id $id --exact --silent --accept-package-agreements --accept-source-agreements\n",
        );
        out.push_str(
            "    if ($LASTEXITCODE -ne 0) { $__failed.Add(\"winget:$id (exit $LASTEXITCODE)\") }\n",
        );
        out.push_str("}\n\n");
    }

    if !scoop_ids.is_empty() {
        out.push_str("if (Get-Command scoop -ErrorAction SilentlyContinue) {\n");
        out.push_str("    Write-Host 'Installing Scoop packages...' -ForegroundColor Cyan\n");
        let joined = scoop_ids
            .iter()
            .map(|id| format!("'{}'", ps_single_quote(id)))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("    foreach ($pkg in @({joined})) {{\n"));
        out.push_str("        $global:LASTEXITCODE = 0\n");
        out.push_str("        scoop install $pkg\n");
        out.push_str("        if ($LASTEXITCODE -ne 0) { $__failed.Add(\"scoop:$pkg (exit $LASTEXITCODE)\") }\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }

    if !choco_ids.is_empty() {
        out.push_str("if (Get-Command choco -ErrorAction SilentlyContinue) {\n");
        out.push_str("    Write-Host 'Installing Chocolatey packages...' -ForegroundColor Cyan\n");
        let joined = choco_ids
            .iter()
            .map(|id| format!("'{}'", ps_single_quote(id)))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("    foreach ($pkg in @({joined})) {{\n"));
        out.push_str("        $global:LASTEXITCODE = 0\n");
        out.push_str("        choco install $pkg -y\n");
        out.push_str("        if ($LASTEXITCODE -ne 0) { $__failed.Add(\"choco:$pkg (exit $LASTEXITCODE)\") }\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }

    for (cmd_name, label, prefix, ids, install_stmt) in [
        (
            "npm",
            "global npm tools",
            "npm",
            &npm_ids,
            "npm install -g $pkg",
        ),
        (
            "pipx",
            "global pipx tools",
            "pipx",
            &pipx_ids,
            "pipx install $pkg",
        ),
        (
            "uv",
            "global uv tools",
            "uv",
            &uv_ids,
            "uv tool install $pkg",
        ),
        (
            "dotnet",
            "global .NET tools",
            "dotnet",
            &dotnet_ids,
            "dotnet tool install --global $pkg",
        ),
    ] {
        if !ids.is_empty() {
            out.push_str(&format!(
                "if (Get-Command {cmd_name} -ErrorAction SilentlyContinue) {{\n"
            ));
            out.push_str(&format!(
                "    Write-Host 'Installing {label}...' -ForegroundColor Cyan\n"
            ));
            let joined = ids
                .iter()
                .map(|id| format!("'{}'", ps_single_quote(id)))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!("    foreach ($pkg in @({joined})) {{\n"));
            out.push_str("        $global:LASTEXITCODE = 0\n");
            out.push_str(&format!("        {install_stmt}\n"));
            out.push_str(&format!("        if ($LASTEXITCODE -ne 0) {{ $__failed.Add(\"{prefix}:$pkg (exit $LASTEXITCODE)\") }}\n"));
            out.push_str("    }\n");
            out.push_str("}\n\n");
        }
    }

    out.push_str("if ($__failed.Count -gt 0) {\n");
    out.push_str(
        "    Write-Error \"One or more package installations failed: $($__failed -join '; ')\"\n",
    );
    out.push_str("    exit 1\n");
    out.push_str("}\n");
    out.push_str(
        "Write-Host 'All provisioning packages completed cleanly.' -ForegroundColor Green\n",
    );

    out
}

fn ps_single_quote(raw: &str) -> String {
    raw.replace('\'', "''")
        .replace('\u{2018}', "\u{2018}\u{2018}")
        .replace('\u{2019}', "\u{2019}\u{2019}")
        .replace('\u{201A}', "\u{201A}\u{201A}")
        .replace('\u{201B}', "\u{201B}\u{201B}")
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
            update_source: None,
            winget_id: (src == PackageSourceKind::Winget).then(|| id.into()),
            catalog_slug: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            registry_key_path: None,
            bundle_provider_key: None,
            windows_installer: false,
            no_remove: false,
            is_update: false,
            is_64bit: None,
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
        assert!(json.contains("Mozilla.Firefox"));
        assert!(!json.contains("ripgrep"));

        let ps1 = export_powershell_bootstrap("Workstation", &apps);
        assert!(ps1.contains("Mozilla.Firefox"));
        assert!(ps1.contains("scoop install $pkg"));
        assert!(ps1.contains("choco install $pkg -y"));
        assert!(ps1.contains("$LASTEXITCODE -ne 0"));
        assert!(ps1.contains("exit 1"));
    }

    #[test]
    fn sanitizes_comment_title_and_escapes_single_quotes() {
        let apps = vec![
            sample_app("Foo'Bar", PackageSourceKind::Winget),
            sample_app("Mozilla.Firefox", PackageSourceKind::Winget),
        ];
        let ps1 = export_powershell_bootstrap("Evil\nWrite-Host 'pwn'\r\n", &apps);
        let first_comment = ps1.lines().nth(1).unwrap();
        assert!(!first_comment.contains('\r'));
        assert!(first_comment.starts_with("# Altair App Store Provisioning Script"));
        assert!(!ps1.contains("Foo'Bar"));
        assert!(!ps1.contains("Foo''Bar"));
        assert!(ps1.contains("'Mozilla.Firefox'"));
        assert_eq!(ps_single_quote("Foo'Bar"), "Foo''Bar");
        assert_eq!(ps_single_quote("a\u{2019}b"), "a\u{2019}\u{2019}b");
    }
}
