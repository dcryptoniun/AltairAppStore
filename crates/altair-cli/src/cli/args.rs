use super::{canonical_source_slug, is_altair_protocol_uri, parse_cli_source_filter};
use altair_core::{DEFAULT_CLEANER_AGE_HOURS, PackageSourceKind};
use std::path::PathBuf;

/// Subcommands supported by Altair's headless terminal automation interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    Version,
    LaunchUi,
    Sync {
        manifest_url: Option<String>,
    },
    Check {
        source: Option<String>,
        json: bool,
    },
    Update {
        package_id: Option<String>,
        all: bool,
        mode: CliExecMode,
        focus: bool,
        json: bool,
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
    Search {
        query: String,
        source: Option<PackageSourceKind>,
        limit: usize,
        json: bool,
    },
    Doctor {
        json: bool,
    },
    Clean {
        action: CleanCliAction,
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
    InstallGui(crate::gui_installer::GuiInstallOptions),
    Install {
        id: String,
        source: Option<PackageSourceKind>,
        version: Option<String>,
        mode: CliExecMode,
        focus: bool,
        json: bool,
    },
    Status {
        json: bool,
    },
    Refresh {
        check_updates: bool,
        json: bool,
    },
    Queue {
        action: QueueCliAction,
        json: bool,
    },
    Uninstall {
        id: String,
        source: Option<PackageSourceKind>,
        yes: bool,
        json: bool,
    },
    Startup {
        action: StartupCliAction,
        json: bool,
    },
    Pack {
        action: PackCliAction,
        json: bool,
    },
    FavoritesAdd {
        id: String,
        source: Option<PackageSourceKind>,
        name: Option<String>,
        json: bool,
    },
    FavoritesRemove {
        id: String,
        json: bool,
    },
    Duplicates {
        json: bool,
    },
    RestorePoints {
        action: RestorePointsCliAction,
        json: bool,
    },
    Settings {
        action: SettingsCliAction,
        json: bool,
    },
}

/// Execution mode for dual-mode CLI commands (`install`, `update`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CliExecMode {
    /// Default (Option A): queue via running GUI ControlPipe if reachable, else execute headlessly.
    #[default]
    Auto,
    /// Require a running GUI instance over ControlPipe (exit 3 if not running).
    Gui,
    /// Force direct headless execution via `altair-pm` even if GUI is running.
    Headless,
}

/// Queue control subcommands forwarded to the running GUI over `ControlPipe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueCliAction {
    List,
    Pause,
    Resume,
    Cancel { task_id: u64 },
}

/// Windows Startup manager CLI subcommands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupCliAction {
    List,
    Enable { id: String },
    Disable { id: String },
    Remove { id: String, yes: bool },
}

/// Custom Starter Pack / bundle CLI subcommands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackCliAction {
    List,
    Create {
        name: String,
        from_installed: bool,
        out_path: Option<PathBuf>,
    },
    Import {
        path: PathBuf,
        install: bool,
        yes: bool,
    },
    Install {
        name: String,
        yes: bool,
    },
    Delete {
        name: String,
        yes: bool,
    },
}

/// Windows System Restore Point CLI subcommands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestorePointsCliAction {
    List,
    Create { description: String },
    Delete { sequence_number: u32, yes: bool },
}

/// Settings inspection and typed update CLI subcommands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsCliAction {
    List,
    Get { key: String },
    Set { key: String, value: String },
}

/// Storage Cleaner CLI subcommands (`scan`/`receipts` are read-only; `apply` requires `--yes` and defaults to Recycle Bin unless `--nobin` is passed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanCliAction {
    Scan {
        age_hours: u64,
        json: bool,
    },
    Receipts {
        limit: usize,
        json: bool,
    },
    Apply {
        age_hours: u64,
        category: Option<String>,
        nobin: bool,
        yes: bool,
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

/// Parses optional headless CLI subcommands (`sync`, `check`, `update`, `export`, `search`,
/// `doctor`, `clean`, `favorites`, `release-check`, `debloat`, `--version`, `--help`).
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
    if first.starts_with("--") && !matches!(first.as_str(), "--help" | "-h" | "--version") {
        return Ok(None);
    }

    match first.to_ascii_lowercase().as_str() {
        "--help" | "-h" | "help" => Ok(Some(CliCommand::Help)),
        "--version" | "-v" | "version" => {
            if raw.len() > 1 {
                return Err(format!("Unexpected argument for `{first}`: {}", raw[1]));
            }
            Ok(Some(CliCommand::Version))
        }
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
            let mut source = None;
            let mut json = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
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
                    other => return Err(format!("Unknown argument for `check`: {other}")),
                }
            }
            Ok(Some(CliCommand::Check { source, json }))
        }
        "doctor" => {
            let mut json = false;
            for arg in raw.iter().skip(1) {
                match arg.as_str() {
                    "--json" => json = true,
                    other => return Err(format!("Unknown argument for `doctor`: {other}")),
                }
            }
            Ok(Some(CliCommand::Doctor { json }))
        }
        "search" => {
            let mut query_parts = Vec::new();
            let mut source = None;
            let mut limit = 25usize;
            let mut json = false;
            let mut idx = 1;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--source" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--source requires a provider name")?;
                        source = Some(parse_cli_source_filter(val)?);
                        idx += 2;
                    }
                    "--limit" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--limit requires a number between 1 and 500")?;
                        let parsed = val
                            .parse::<usize>()
                            .map_err(|_| format!("Invalid --limit value: {val}"))?;
                        if parsed == 0 || parsed > 500 {
                            return Err("--limit must be between 1 and 500".into());
                        }
                        limit = parsed;
                        idx += 2;
                    }
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    other if other.starts_with('-') => {
                        return Err(format!("Unknown argument for `search`: {other}"));
                    }
                    word => {
                        query_parts.push(word.to_string());
                        idx += 1;
                    }
                }
            }
            let query = query_parts.join(" ").trim().to_string();
            if query.is_empty() {
                return Err("`search` requires a search query (e.g. `altair search 7zip`)".into());
            }
            Ok(Some(CliCommand::Search {
                query,
                source,
                limit,
                json,
            }))
        }
        "clean" => {
            let Some(sub) = raw.get(1) else {
                return Err(
                    "Missing subcommand for `clean` (expected: scan, receipts, apply)".into(),
                );
            };
            match sub.to_ascii_lowercase().as_str() {
                "scan" | "preview" => {
                    let mut age_hours = DEFAULT_CLEANER_AGE_HOURS;
                    let mut json = false;
                    let mut idx = 2;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--age-hours" => {
                                let val = raw
                                    .get(idx + 1)
                                    .ok_or("--age-hours requires a number (0-8760)")?;
                                let parsed = val
                                    .parse::<u64>()
                                    .map_err(|_| format!("Invalid --age-hours value: {val}"))?;
                                if parsed > 8760 {
                                    return Err("--age-hours must be between 0 and 8760".into());
                                }
                                age_hours = parsed;
                                idx += 2;
                            }
                            "--json" => {
                                json = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!("Unknown argument for `clean scan`: {other}"));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Clean {
                        action: CleanCliAction::Scan { age_hours, json },
                    }))
                }
                "apply" => {
                    let mut age_hours = DEFAULT_CLEANER_AGE_HOURS;
                    let mut category = None;
                    let mut nobin = false;
                    let mut yes = false;
                    let mut json = false;
                    let mut idx = 2;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--age-hours" => {
                                let val = raw
                                    .get(idx + 1)
                                    .ok_or("--age-hours requires a number (0-8760)")?;
                                let parsed = val
                                    .parse::<u64>()
                                    .map_err(|_| format!("Invalid --age-hours value: {val}"))?;
                                if parsed > 8760 {
                                    return Err("--age-hours must be between 0 and 8760".into());
                                }
                                age_hours = parsed;
                                idx += 2;
                            }
                            "--category" => {
                                let val = raw
                                    .get(idx + 1)
                                    .ok_or("--category requires a cleaner category ID")?;
                                if altair_core::CleanerCategoryId::parse(val).is_none() {
                                    return Err(format!("Unknown cleaner category: {val}"));
                                }
                                category = Some(val.trim().to_ascii_lowercase());
                                idx += 2;
                            }
                            "--nobin" => {
                                nobin = true;
                                idx += 1;
                            }
                            "--yes" | "-y" => {
                                yes = true;
                                idx += 1;
                            }
                            "--json" => {
                                json = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!("Unknown argument for `clean apply`: {other}"));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Clean {
                        action: CleanCliAction::Apply {
                            age_hours,
                            category,
                            nobin,
                            yes,
                            json,
                        },
                    }))
                }
                "receipts" | "history" => {
                    let mut limit = 20usize;
                    let mut json = false;
                    let mut idx = 2;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--limit" => {
                                let val = raw
                                    .get(idx + 1)
                                    .ok_or("--limit requires a number between 1 and 200")?;
                                let parsed = val
                                    .parse::<usize>()
                                    .map_err(|_| format!("Invalid --limit value: {val}"))?;
                                if parsed == 0 || parsed > 200 {
                                    return Err("--limit must be between 1 and 200".into());
                                }
                                limit = parsed;
                                idx += 2;
                            }
                            "--json" => {
                                json = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!(
                                    "Unknown argument for `clean receipts`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Clean {
                        action: CleanCliAction::Receipts { limit, json },
                    }))
                }
                other => Err(format!(
                    "Unknown `clean` subcommand: {other} (expected: scan, receipts, apply)"
                )),
            }
        }
        "update" => {
            let mut package_id = None;
            let mut all = false;
            let mut mode = CliExecMode::Auto;
            let mut focus = false;
            let mut json = false;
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
                    "--gui" => {
                        if mode == CliExecMode::Headless {
                            return Err("Pass either --gui or --headless, not both.".into());
                        }
                        mode = CliExecMode::Gui;
                        idx += 1;
                    }
                    "--headless" => {
                        if mode == CliExecMode::Gui {
                            return Err("Pass either --gui or --headless, not both.".into());
                        }
                        mode = CliExecMode::Headless;
                        idx += 1;
                    }
                    "--focus" => {
                        focus = true;
                        idx += 1;
                    }
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    other => return Err(format!("Unknown argument for `update`: {other}")),
                }
            }
            if all && package_id.is_some() {
                return Err("Pass either --all or --id <package_id>, not both.".into());
            }
            if mode == CliExecMode::Gui && package_id.is_some() {
                return Err(
                    "`update --gui` currently supports --all only (use `altair install <id> --gui` for single packages)."
                        .into(),
                );
            }
            if !all && package_id.is_none() {
                all = true;
            }
            Ok(Some(CliCommand::Update {
                package_id,
                all,
                mode,
                focus,
                json,
            }))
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
            if let Some(sub) = raw.get(1).map(|s| s.to_ascii_lowercase()) {
                if sub == "add" {
                    let id = raw
                        .get(2)
                        .ok_or("`favorites add` requires a package ID or slug")?
                        .trim()
                        .to_string();
                    if id.is_empty() || id.starts_with('-') {
                        return Err(format!("Invalid package ID for `favorites add`: {id}"));
                    }
                    let mut source = None;
                    let mut name = None;
                    let mut json = false;
                    let mut idx = 3;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--source" => {
                                let val = raw
                                    .get(idx + 1)
                                    .ok_or("--source requires a provider name")?;
                                source = Some(parse_cli_source_filter(val)?);
                                idx += 2;
                            }
                            "--name" => {
                                let val =
                                    raw.get(idx + 1).ok_or("--name requires a display name")?;
                                name = Some(val.trim().to_string());
                                idx += 2;
                            }
                            "--json" => {
                                json = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!(
                                    "Unknown argument for `favorites add`: {other}"
                                ));
                            }
                        }
                    }
                    return Ok(Some(CliCommand::FavoritesAdd {
                        id,
                        source,
                        name,
                        json,
                    }));
                }
                if sub == "remove" || sub == "rm" {
                    let id = raw
                        .get(2)
                        .ok_or("`favorites remove` requires a package ID or key")?
                        .trim()
                        .to_string();
                    if id.is_empty() || id.starts_with('-') {
                        return Err(format!("Invalid target for `favorites remove`: {id}"));
                    }
                    let mut json = false;
                    for arg in raw.iter().skip(3) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `favorites remove`: {other}"
                                ));
                            }
                        }
                    }
                    return Ok(Some(CliCommand::FavoritesRemove { id, json }));
                }
            }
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
                    let mut json = false;
                    for arg in raw.iter().skip(2) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `debloat status`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Status { json },
                    }))
                }
                "presets" => {
                    if let Some(extra) = raw.get(2) {
                        return Err(format!(
                            "Unexpected argument for `debloat presets`: {extra}"
                        ));
                    }
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Presets,
                    }))
                }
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
                    if let Some(extra) = raw.get(3) {
                        return Err(format!("Unexpected argument for `debloat undo`: {extra}"));
                    }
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
                    if let Some(extra) = raw.get(3) {
                        return Err(format!("Unexpected argument for `debloat export`: {extra}"));
                    }
                    Ok(Some(CliCommand::Debloat {
                        action: DebloatCliAction::Export {
                            out_path: PathBuf::from(path),
                        },
                    }))
                }
                other => Err(format!("Unknown `debloat` subcommand: {other}")),
            }
        }
        "uninstall" => {
            let Some(target) = raw.get(1) else {
                return Err("Missing target for `uninstall` (usage: `altair uninstall <id> [--source <p>] [--yes]`)".into());
            };
            if target.starts_with('-') {
                return Err(format!("Invalid `uninstall` target `{target}`"));
            }
            let id = target.trim().to_string();
            if id.is_empty() || id.chars().any(|c| c == '\0' || c.is_control()) {
                return Err("Package ID cannot be empty or contain control characters".into());
            }
            let mut source = None;
            let mut yes = false;
            let mut json = false;
            let mut idx = 2;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--source" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--source requires a provider name")?;
                        source = Some(parse_cli_source_filter(val)?);
                        idx += 2;
                    }
                    "--yes" | "-y" => {
                        yes = true;
                        idx += 1;
                    }
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    other => return Err(format!("Unknown argument for `uninstall`: {other}")),
                }
            }
            Ok(Some(CliCommand::Uninstall {
                id,
                source,
                yes,
                json,
            }))
        }
        "startup" => {
            let Some(sub) = raw.get(1) else {
                return Err(
                    "Missing subcommand for `startup` (expected: list, enable, disable, remove)"
                        .into(),
                );
            };
            match sub.to_ascii_lowercase().as_str() {
                "list" => {
                    let mut json = false;
                    for arg in raw.iter().skip(2) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `startup list`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Startup {
                        action: StartupCliAction::List,
                        json,
                    }))
                }
                "enable" | "disable" => {
                    let is_enable = sub.eq_ignore_ascii_case("enable");
                    let id = raw
                        .get(2)
                        .ok_or_else(|| format!("`startup {sub}` requires an entry ID or name"))?
                        .trim()
                        .to_string();
                    let mut json = false;
                    for arg in raw.iter().skip(3) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `startup {sub}`: {other}"
                                ));
                            }
                        }
                    }
                    let action = if is_enable {
                        StartupCliAction::Enable { id }
                    } else {
                        StartupCliAction::Disable { id }
                    };
                    Ok(Some(CliCommand::Startup { action, json }))
                }
                "remove" | "rm" | "delete" => {
                    let id = raw
                        .get(2)
                        .ok_or("`startup remove` requires an entry ID or name")?
                        .trim()
                        .to_string();
                    let mut yes = false;
                    let mut json = false;
                    for arg in raw.iter().skip(3) {
                        match arg.as_str() {
                            "--yes" | "-y" => yes = true,
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `startup remove`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Startup {
                        action: StartupCliAction::Remove { id, yes },
                        json,
                    }))
                }
                other => Err(format!(
                    "Unknown `startup` subcommand: {other} (expected: list, enable, disable, remove)"
                )),
            }
        }
        "pack" | "packs" => {
            let Some(sub) = raw.get(1) else {
                return Err(
                    "Missing subcommand for `pack` (expected: list, create, import, install, delete)"
                        .into(),
                );
            };
            match sub.to_ascii_lowercase().as_str() {
                "list" => {
                    let mut json = false;
                    for arg in raw.iter().skip(2) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!("Unknown argument for `pack list`: {other}"));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Pack {
                        action: PackCliAction::List,
                        json,
                    }))
                }
                "create" => {
                    let name = raw
                        .get(2)
                        .ok_or("`pack create` requires a pack name")?
                        .trim()
                        .to_string();
                    if name.is_empty() || name.starts_with('-') {
                        return Err(format!("Invalid pack name: {name}"));
                    }
                    let mut from_installed = false;
                    let mut out_path = None;
                    let mut json = false;
                    let mut idx = 3;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--from-installed" => {
                                from_installed = true;
                                idx += 1;
                            }
                            "--out" => {
                                let val = raw
                                    .get(idx + 1)
                                    .ok_or("--out requires a destination .toml file path")?;
                                out_path = Some(PathBuf::from(val));
                                idx += 2;
                            }
                            "--json" => {
                                json = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!("Unknown argument for `pack create`: {other}"));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Pack {
                        action: PackCliAction::Create {
                            name,
                            from_installed,
                            out_path,
                        },
                        json,
                    }))
                }
                "import" => {
                    let path = raw
                        .get(2)
                        .ok_or("`pack import` requires a .toml/.ubundle/.json file path")?;
                    let mut install = false;
                    let mut yes = false;
                    let mut json = false;
                    for arg in raw.iter().skip(3) {
                        match arg.as_str() {
                            "--install" => install = true,
                            "--yes" | "-y" => yes = true,
                            "--json" => json = true,
                            other => {
                                return Err(format!("Unknown argument for `pack import`: {other}"));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Pack {
                        action: PackCliAction::Import {
                            path: PathBuf::from(path),
                            install,
                            yes,
                        },
                        json,
                    }))
                }
                "install" => {
                    let name = raw
                        .get(2)
                        .ok_or("`pack install` requires a saved pack name or slug")?
                        .trim()
                        .to_string();
                    let mut yes = false;
                    let mut json = false;
                    for arg in raw.iter().skip(3) {
                        match arg.as_str() {
                            "--yes" | "-y" => yes = true,
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `pack install`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Pack {
                        action: PackCliAction::Install { name, yes },
                        json,
                    }))
                }
                "delete" | "rm" => {
                    let name = raw
                        .get(2)
                        .ok_or("`pack delete` requires a saved pack name or slug")?
                        .trim()
                        .to_string();
                    let mut yes = false;
                    let mut json = false;
                    for arg in raw.iter().skip(3) {
                        match arg.as_str() {
                            "--yes" | "-y" => yes = true,
                            "--json" => json = true,
                            other => {
                                return Err(format!("Unknown argument for `pack delete`: {other}"));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Pack {
                        action: PackCliAction::Delete { name, yes },
                        json,
                    }))
                }
                other => Err(format!(
                    "Unknown `pack` subcommand: {other} (expected: list, create, import, install, delete)"
                )),
            }
        }
        "duplicates" => {
            let mut json = false;
            for arg in raw.iter().skip(1) {
                match arg.as_str() {
                    "--json" => json = true,
                    other => return Err(format!("Unknown argument for `duplicates`: {other}")),
                }
            }
            Ok(Some(CliCommand::Duplicates { json }))
        }
        "restore-points" | "restore-point" => {
            let Some(sub) = raw.get(1) else {
                return Err(
                    "Missing subcommand for `restore-points` (expected: list, create, delete)"
                        .into(),
                );
            };
            match sub.to_ascii_lowercase().as_str() {
                "list" => {
                    let mut json = false;
                    for arg in raw.iter().skip(2) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `restore-points list`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::RestorePoints {
                        action: RestorePointsCliAction::List,
                        json,
                    }))
                }
                "create" => {
                    let mut description = "Altair CLI Restore Point".to_string();
                    let mut json = false;
                    let mut idx = 2;
                    while idx < raw.len() {
                        match raw[idx].as_str() {
                            "--desc" | "--description" => {
                                let val = raw
                                    .get(idx + 1)
                                    .ok_or("--desc requires a description string")?;
                                description = val.trim().to_string();
                                idx += 2;
                            }
                            "--json" => {
                                json = true;
                                idx += 1;
                            }
                            other => {
                                return Err(format!(
                                    "Unknown argument for `restore-points create`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::RestorePoints {
                        action: RestorePointsCliAction::Create { description },
                        json,
                    }))
                }
                "delete" | "rm" => {
                    let seq_raw = raw
                        .get(2)
                        .ok_or("`restore-points delete` requires a numeric sequence number")?;
                    let sequence_number = seq_raw
                        .parse::<u32>()
                        .map_err(|_| format!("Invalid sequence number: {seq_raw}"))?;
                    if sequence_number == 0 {
                        return Err("Restore point sequence number must be greater than 0".into());
                    }
                    let mut yes = false;
                    let mut json = false;
                    for arg in raw.iter().skip(3) {
                        match arg.as_str() {
                            "--yes" | "-y" => yes = true,
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `restore-points delete`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::RestorePoints {
                        action: RestorePointsCliAction::Delete {
                            sequence_number,
                            yes,
                        },
                        json,
                    }))
                }
                other => Err(format!(
                    "Unknown `restore-points` subcommand: {other} (expected: list, create, delete)"
                )),
            }
        }
        "settings" => {
            let Some(sub) = raw.get(1) else {
                return Err(
                    "Missing subcommand for `settings` (expected: list, get <key>, set <key> <value>)"
                        .into(),
                );
            };
            match sub.to_ascii_lowercase().as_str() {
                "list" => {
                    let mut json = false;
                    for arg in raw.iter().skip(2) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `settings list`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Settings {
                        action: SettingsCliAction::List,
                        json,
                    }))
                }
                "get" => {
                    let key = raw
                        .get(2)
                        .ok_or("`settings get` requires a setting key")?
                        .trim()
                        .to_string();
                    let mut json = false;
                    for arg in raw.iter().skip(3) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `settings get`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Settings {
                        action: SettingsCliAction::Get { key },
                        json,
                    }))
                }
                "set" => {
                    let key = raw
                        .get(2)
                        .ok_or("`settings set` requires <key> <value>")?
                        .trim()
                        .to_string();
                    let value = raw
                        .get(3)
                        .ok_or("`settings set` requires <key> <value>")?
                        .to_string();
                    let mut json = false;
                    for arg in raw.iter().skip(4) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `settings set`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Settings {
                        action: SettingsCliAction::Set { key, value },
                        json,
                    }))
                }
                other => Err(format!(
                    "Unknown `settings` subcommand: {other} (expected: list, get, set)"
                )),
            }
        }
        "status" => {
            let mut json = false;
            for arg in raw.iter().skip(1) {
                match arg.as_str() {
                    "--json" => json = true,
                    other => return Err(format!("Unknown argument for `status`: {other}")),
                }
            }
            Ok(Some(CliCommand::Status { json }))
        }
        "refresh" => {
            let mut check_updates = false;
            let mut json = false;
            for arg in raw.iter().skip(1) {
                match arg.as_str() {
                    "--check-updates" => check_updates = true,
                    "--json" => json = true,
                    other => return Err(format!("Unknown argument for `refresh`: {other}")),
                }
            }
            Ok(Some(CliCommand::Refresh {
                check_updates,
                json,
            }))
        }
        "queue" => {
            let Some(sub) = raw.get(1) else {
                return Err(
                    "Missing subcommand for `queue` (expected: list, pause, resume, cancel <task_id>)"
                        .into(),
                );
            };
            match sub.to_ascii_lowercase().as_str() {
                "list" => {
                    let mut json = false;
                    for arg in raw.iter().skip(2) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!("Unknown argument for `queue list`: {other}"));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Queue {
                        action: QueueCliAction::List,
                        json,
                    }))
                }
                "pause" => {
                    let mut json = false;
                    for arg in raw.iter().skip(2) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!("Unknown argument for `queue pause`: {other}"));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Queue {
                        action: QueueCliAction::Pause,
                        json,
                    }))
                }
                "resume" => {
                    let mut json = false;
                    for arg in raw.iter().skip(2) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `queue resume`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Queue {
                        action: QueueCliAction::Resume,
                        json,
                    }))
                }
                "cancel" => {
                    let id_raw = raw
                        .get(2)
                        .ok_or("`queue cancel` requires a numeric <task_id>")?;
                    let task_id = id_raw
                        .parse::<u64>()
                        .map_err(|_| format!("Invalid task ID for `queue cancel`: {id_raw}"))?;
                    if task_id == 0 {
                        return Err("Task ID must be greater than 0".into());
                    }
                    let mut json = false;
                    for arg in raw.iter().skip(3) {
                        match arg.as_str() {
                            "--json" => json = true,
                            other => {
                                return Err(format!(
                                    "Unknown argument for `queue cancel`: {other}"
                                ));
                            }
                        }
                    }
                    Ok(Some(CliCommand::Queue {
                        action: QueueCliAction::Cancel { task_id },
                        json,
                    }))
                }
                other => Err(format!(
                    "Unknown `queue` subcommand: {other} (expected: list, pause, resume, cancel)"
                )),
            }
        }
        "install" => {
            let Some(target) = raw.get(1) else {
                return Err(
                    "Missing target for `install` (usage: `altair install <id-or-slug>` or `altair install gui`)"
                        .into(),
                );
            };
            if target.eq_ignore_ascii_case("gui") || target.eq_ignore_ascii_case("app") {
                let mut version = None;
                let mut silent = false;
                let mut yes = false;
                let mut json = false;
                let mut idx = 2;
                while idx < raw.len() {
                    match raw[idx].as_str() {
                        "--silent" => {
                            silent = true;
                            idx += 1;
                        }
                        "--yes" | "-y" => {
                            yes = true;
                            idx += 1;
                        }
                        "--json" => {
                            json = true;
                            idx += 1;
                        }
                        "--version" => {
                            let val = raw
                                .get(idx + 1)
                                .ok_or("--version requires a release version (e.g. 0.7.1)")?;
                            version = Some(crate::gui_installer::validate_release_version(val)?);
                            idx += 2;
                        }
                        other => {
                            return Err(format!("Unknown argument for `install gui`: {other}"));
                        }
                    }
                }
                return Ok(Some(CliCommand::InstallGui(
                    crate::gui_installer::GuiInstallOptions {
                        version,
                        silent,
                        yes,
                        json,
                    },
                )));
            }
            if target.starts_with('-') {
                return Err(format!("Invalid `install` target `{target}`"));
            }
            let id = target.trim().to_string();
            if id.is_empty() || id.chars().any(|c| c == '\0' || c.is_control()) {
                return Err("Package ID/slug cannot be empty or contain control characters".into());
            }
            let mut source = None;
            let mut version = None;
            let mut mode = CliExecMode::Auto;
            let mut focus = false;
            let mut json = false;
            let mut idx = 2;
            while idx < raw.len() {
                match raw[idx].as_str() {
                    "--source" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--source requires a provider name")?;
                        source = Some(parse_cli_source_filter(val)?);
                        idx += 2;
                    }
                    "--version" => {
                        let val = raw
                            .get(idx + 1)
                            .ok_or("--version requires a version string")?;
                        let trimmed = val.trim();
                        if trimmed.is_empty()
                            || trimmed.starts_with('-')
                            || trimmed.starts_with('/')
                            || trimmed
                                .chars()
                                .any(|c| c == '\0' || c.is_control() || c.is_whitespace())
                        {
                            return Err(format!("Invalid --version value: {val}"));
                        }
                        version = Some(trimmed.to_string());
                        idx += 2;
                    }
                    "--gui" => {
                        if mode == CliExecMode::Headless {
                            return Err("Pass either --gui or --headless, not both.".into());
                        }
                        mode = CliExecMode::Gui;
                        idx += 1;
                    }
                    "--headless" => {
                        if mode == CliExecMode::Gui {
                            return Err("Pass either --gui or --headless, not both.".into());
                        }
                        mode = CliExecMode::Headless;
                        idx += 1;
                    }
                    "--focus" => {
                        focus = true;
                        idx += 1;
                    }
                    "--json" => {
                        json = true;
                        idx += 1;
                    }
                    other => return Err(format!("Unknown argument for `install`: {other}")),
                }
            }
            Ok(Some(CliCommand::Install {
                id,
                source,
                version,
                mode,
                focus,
                json,
            }))
        }
        _ => Ok(None),
    }
}
