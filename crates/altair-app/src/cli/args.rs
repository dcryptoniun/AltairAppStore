use super::{canonical_source_slug, is_altair_protocol_uri, parse_cli_source_filter};
use std::path::PathBuf;

/// Subcommands supported by Altair's headless terminal automation interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    LaunchUi,
    Sync {
        manifest_url: Option<String>,
    },
    Check,
    Update {
        package_id: Option<String>,
        all: bool,
    },
    Export {
        format: ExportFormat,
        out_path: Option<PathBuf>,
    },
    Debloat {
        action: DebloatCliAction,
    },
    List {
        updates_only: bool,
        source: Option<String>,
        json: bool,
    },
    Favorites {
        export_path: Option<PathBuf>,
        json: bool,
        force: bool,
    },
    ReleaseCheck {
        source: altair_pm::ExternalReleaseSource,
        target: String,
        asset: Option<String>,
        json: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DebloatCliAction {
    Status {
        json: bool,
    },
    Presets,
    Plan {
        preset_id: Option<String>,
        profile_path: Option<PathBuf>,
        json: bool,
    },
    Apply {
        preset_id: Option<String>,
        profile_path: Option<PathBuf>,
        create_restore_point: bool,
        yes: bool,
    },
    Import {
        path: PathBuf,
        apply: bool,
        yes: bool,
    },
    Undo {
        snapshot_id: Option<String>,
    },
    Export {
        out_path: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Toml,
    WingetJson,
    PowerShell,
}

/// Parses optional headless CLI subcommands (`sync`, `check`, `update`, `export`, `--help`).
/// Returns `None` for standard GUI or `--background-check` / `--open-window` invocations.
pub fn parse_cli_args<I, S>(args: I) -> std::result::Result<Option<CliCommand>, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let raw: Vec<String> = args
        .into_iter()
        .skip(1)
        .map(|s| s.as_ref().to_string())
        .collect();
    let Some(first) = raw.first() else {
        return Ok(None);
    };
    if first.eq_ignore_ascii_case("--open-uri") || is_altair_protocol_uri(first) {
        return Ok(None);
    }
    if first.starts_with("--") && !matches!(first.as_str(), "--help" | "-h") {
        return Ok(None);
    }

    match first.to_ascii_lowercase().as_str() {
        "--help" | "-h" | "help" => Ok(Some(CliCommand::Help)),
        "ui" | "launch" => {
            if raw.len() > 1 {
                return Err(format!("Unexpected argument for `{first}`: {}", raw[1]));
            }
            Ok(Some(CliCommand::LaunchUi))
        }
        "sync" => {
            let mut manifest_url = None;
            let mut idx = 1;
            while idx < raw.len() {
                if raw[idx] == "--url" {
                    let val = raw.get(idx + 1).ok_or("--url requires a URL argument")?;
                    manifest_url = Some(val.clone());
                    idx += 2;
                } else {
                    return Err(format!("Unknown argument for `sync`: {}", raw[idx]));
                }
            }
            Ok(Some(CliCommand::Sync { manifest_url }))
        }
        "check" => {
            if raw.len() > 1 {
                return Err(format!("Unexpected argument for `check`: {}", raw[1]));
            }
            Ok(Some(CliCommand::Check))
        }
        "update" => {
            let mut package_id = None;
            let mut all = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--all" => {
                        all = true;
                        idx += 1;
                    }
                    "--id" => {
                        let val = raw.get(idx + 1).ok_or("--id requires a package ID")?;
                        package_id = Some(val.clone());
                        idx += 2;
                    }
                    other => return Err(format!("Unknown argument for `update`: {other}")),
                }
            }
            if !all && package_id.is_none() {
                all = true;
            }
            Ok(Some(CliCommand::Update { package_id, all }))
        }
        "export" => {
            let mut format = ExportFormat::Toml;
            let mut out_path = None;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--format" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--format requires one of: toml, winget-json, ps1")?;
                        format = match val.to_ascii_lowercase().as_str() {
                            "toml" => ExportFormat::Toml,
                            "winget-json" | "json" => ExportFormat::WingetJson,
                            "ps1" | "powershell" => ExportFormat::PowerShell,
                            _ => return Err(format!("Unsupported export format: {val}")),
                        };
                        idx += 2;
                    }
                    "--out" => {
                        let val = raw.get(idx + 1).ok_or("--out requires a file path")?;
                        out_path = Some(PathBuf::from(val));
                        idx += 2;
                    }
                    other => return Err(format!("Unknown argument for `export`: {other}")),
                }
            }
            Ok(Some(CliCommand::Export { format, out_path }))
        }
        "list" => {
            let mut updates_only = false;
            let mut source = None;
            let mut json = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--updates" => {
                        updates_only = true;
                        idx += 1;
                    }
                    "--source" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--source requires a provider name")?;
                        let canonical = parse_cli_source_filter(val)?;
                        source = Some(canonical_source_slug(canonical).to_string());
                        idx += 2;
                    }
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    other => return Err(format!("Unknown argument for `list`: {other}")),
                }
            }
            Ok(Some(CliCommand::List {
                updates_only,
                source,
                json,
            }))
        }
        "favorites" => {
            let mut export_path = None;
            let mut json = false;
            let mut force = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "list" => idx += 1,
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    "--force" => {
                        force = true;
                        idx += 1;
                    }
                    "--export" | "export" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--export requires a destination .toml file path")?;
                        export_path = Some(PathBuf::from(val));
                        idx += 2;
                    }
                    other => return Err(format!("Unknown argument for `favorites`: {other}")),
                }
            }
            Ok(Some(CliCommand::Favorites {
                export_path,
                json,
                force,
            }))
        }
        "release-check" => {
            let mut source: Option<altair_pm::ExternalReleaseSource> = None;
            let mut target: Option<String> = None;
            let mut asset: Option<String> = None;
            let mut json = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--source" => {
                        let val = raw.get(idx + 1).ok_or("--source requires a source name")?;
                        source = Some(altair_pm::ExternalReleaseSource::parse_cli(val)?);
                        idx += 2;
                    }
                    "--id" | "--target" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--id requires a project, repo, page, or channel target")?;
                        target = Some(val.clone());
                        idx += 2;
                    }
                    "--asset" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--asset requires a substring pattern")?;
                        asset = Some(val.clone());
                        idx += 2;
                    }
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    other => {
                        return Err(format!("Unknown argument for `release-check`: {other}"));
                    }
                }
            }
            let source = source.ok_or_else(|| {
                format!(
                    "`release-check` requires --source ({})",
                    altair_pm::ExternalReleaseSource::accepted_cli_values()
                )
            })?;
            let target = target.unwrap_or_else(|| {
                if source == altair_pm::ExternalReleaseSource::Dolphin {
                    "beta".to_string()
                } else {
                    String::new()
                }
            });
            if target.trim().is_empty() {
                return Err(
                    "`release-check` requires --id (e.g. group/project, codeberg.org/owner/repo, or creator.itch.io/game)"
                        .into(),
                );
            }
            Ok(Some(CliCommand::ReleaseCheck {
                source,
                target,
                asset,
                json,
            }))
        }
        "debloat" => {
            let Some(sub) = raw.get(1) else {
                return Err(
                    "Missing subcommand for `debloat` (expected: status, presets, plan, apply, import, undo, export)"
                        .into(),
                );
            };
            match sub.to_ascii_lowercase().as_str() {
                "status" => {
                    let json = raw.get(2).is_some_and(|a| a == "--json");
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Status { json },
                    }))
                }
                "presets" => Ok(Some(CliCommand::Debloat {
                    action: DebloatCliAction::Presets,
                })),
                "plan" => {
                    let mut preset_id = None;
                    let mut profile_path = None;
                    let mut json = false;
                    let mut idx = 2;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--preset" => {
                                preset_id = Some(
                                    raw.get(idx + 1)
                                        .ok_or("--preset requires a preset ID")?
                                        .clone(),
                                );
                                idx += 2;
                            }
                            "--profile" => {
                                profile_path = Some(PathBuf::from(
                                    raw.get(idx + 1)
                                        .ok_or("--profile requires a .toml file path")?,
                                ));
                                idx += 2;
                            }
                            "--json" => {
                                json = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!(
                                    "Unknown argument for `debloat plan`: {other}"
                                ));
                            }
                        }
                    }
                    if preset_id.is_some() && profile_path.is_some() {
                        return Err("Pass either --preset or --profile, not both.".into());
                    }
                    if preset_id.is_none() && profile_path.is_none() {
                        preset_id = Some("safe-recommended".to_string());
                    }
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Plan {
                            preset_id,
                            profile_path,
                            json,
                        },
                    }))
                }
                "apply" => {
                    let mut preset_id = None;
                    let mut profile_path = None;
                    let mut create_restore_point = true;
                    let mut yes = false;
                    let mut idx = 2;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--preset" => {
                                preset_id = Some(
                                    raw.get(idx + 1)
                                        .ok_or("--preset requires a preset ID")?
                                        .clone(),
                                );
                                idx += 2;
                            }
                            "--profile" => {
                                profile_path = Some(PathBuf::from(
                                    raw.get(idx + 1)
                                        .ok_or("--profile requires a .toml file path")?,
                                ));
                                idx += 2;
                            }
                            "--no-restore-point" => {
                                create_restore_point = false;
                                idx += 1;
                            }
                            "--yes" | "-y" => {
                                yes = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!(
                                    "Unknown argument for `debloat apply`: {other}"
                                ));
                            }
                        }
                    }
                    if preset_id.is_some() && profile_path.is_some() {
                        return Err("Pass either --preset or --profile, not both.".into());
                    }
                    if preset_id.is_none() && profile_path.is_none() {
                        return Err(
                            "`debloat apply` requires --preset <id> or --profile <file.toml>."
                                .into(),
                        );
                    }
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Apply {
                            preset_id,
                            profile_path,
                            create_restore_point,
                            yes,
                        },
                    }))
                }
                "import" => {
                    let path = raw
                        .get(2)
                        .ok_or("`debloat import` requires a profile .toml file path")?;
                    let mut apply = false;
                    let mut yes = false;
                    let mut idx = 3;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--apply" => {
                                apply = true;
                                idx += 1;
                            }
                            "--dry-run" => {
                                apply = false;
                                idx += 1;
                            }
                            "--yes" | "-y" => {
                                yes = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!(
                                    "Unknown argument for `debloat import`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Import {
                            path: PathBuf::from(path),
                            apply,
                            yes,
                        },
                    }))
                }
                "undo" => {
                    let snapshot_id = match raw.get(2).map(String::as_str) {
                        None | Some("--latest") => None,
                        Some(id) => Some(id.to_string()),
                    };
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Undo { snapshot_id },
                    }))
                }
                "export" => {
                    let path = raw
                        .get(2)
                        .ok_or("`debloat export` requires an output .toml path")?;
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Export {
                            out_path: PathBuf::from(path),
                        },
                    }))
                }
                other => Err(format!("Unknown `debloat` subcommand: {other}")),
            }
        }
        _ => Ok(None),
    }
}
