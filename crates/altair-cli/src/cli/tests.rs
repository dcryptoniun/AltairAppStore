use super::*;
use std::path::PathBuf;

#[test]
fn parses_cli_subcommands_and_ignores_gui_flags() {
    assert_eq!(parse_cli_args(["altair.exe"]).unwrap(), None);
    assert_eq!(parse_cli_args(["altair.exe", "--minimized"]).unwrap(), None);
    assert_eq!(
        parse_cli_args(["altair.exe", "--open-uri", "altair://updates"]).unwrap(),
        None
    );
    assert_eq!(
        parse_cli_args(["altair.exe", "altair://open"]).unwrap(),
        None
    );
    assert_eq!(
        parse_cli_args(["altair.exe", "--background-check"]).unwrap(),
        None
    );
    assert_eq!(
        parse_cli_args(["altair.exe", "check"]).unwrap(),
        Some(CliCommand::Check {
            source: None,
            json: false
        })
    );
    assert_eq!(
        parse_cli_args(["altair.com", "ui"]).unwrap(),
        Some(CliCommand::LaunchUi)
    );
    assert_eq!(
        parse_cli_args(["altair.com", "launch"]).unwrap(),
        Some(CliCommand::LaunchUi)
    );
    assert_eq!(
        parse_cli_args([
            "altair.exe",
            "export",
            "--format",
            "winget-json",
            "--out",
            "apps.json"
        ])
        .unwrap(),
        Some(CliCommand::Export {
            format: ExportFormat::WingetJson,
            out_path: Some(PathBuf::from("apps.json"))
        })
    );
    assert_eq!(
        parse_cli_args(["altair.exe", "update", "--id", "Git.Git"]).unwrap(),
        Some(CliCommand::Update {
            package_id: Some("Git.Git".into()),
            all: false,
            mode: CliExecMode::Auto,
            focus: false,
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args([
            "altair.exe",
            "list",
            "--updates",
            "--source",
            "winget",
            "--json"
        ])
        .unwrap(),
        Some(CliCommand::List {
            updates_only: true,
            source: Some("winget".into()),
            json: true
        })
    );
    assert_eq!(
        parse_cli_args(["altair.exe", "favorites", "--export", "favs.toml"]).unwrap(),
        Some(CliCommand::Favorites {
            export_path: Some(PathBuf::from("favs.toml")),
            json: false,
            force: false,
        })
    );
    assert_eq!(
        parse_cli_args([
            "altair.exe",
            "favorites",
            "--json",
            "--export",
            "favs.toml",
            "--force"
        ])
        .unwrap(),
        Some(CliCommand::Favorites {
            export_path: Some(PathBuf::from("favs.toml")),
            json: true,
            force: true,
        })
    );
    assert_eq!(
        parse_cli_source_filter("GH").unwrap(),
        PackageSourceKind::GitHub
    );
    assert_eq!(
        parse_cli_source_filter("Chocolatey").unwrap(),
        PackageSourceKind::Chocolatey
    );
    assert!(parse_cli_args(["altair.exe", "list", "--source", "bogus"]).is_err());
    assert!(parse_cli_args(["altair.exe", "list", "--bogus"]).is_err());
    assert!(parse_cli_args(["altair.exe", "favorites", "--export"]).is_err());
    assert!(parse_cli_args(["altair.exe", "update", "--unknown"]).is_err());
    assert!(parse_cli_args(["altair.exe", "export", "--format", "xml"]).is_err());
}

#[test]
fn exit_code_for_error_maps_contract_codes() {
    let invalid: anyhow::Error = ProviderError::InvalidInput("bad id".into()).into();
    assert_eq!(exit_code_for_error(&invalid), 2);

    let unavailable: anyhow::Error = ProviderError::Unavailable("scoop".into()).into();
    assert_eq!(exit_code_for_error(&unavailable), 3);

    let unsupported: anyhow::Error = ProviderError::Unsupported("not supported".into()).into();
    assert_eq!(exit_code_for_error(&unsupported), 3);

    let partial: anyhow::Error = ProviderError::PartialFailure {
        succeeded: 2,
        failed: 1,
        summary: "2 succeeded, 1 failed".into(),
    }
    .into();
    assert_eq!(exit_code_for_error(&partial), 4);

    let cmd_fail: anyhow::Error = ProviderError::CommandFailed {
        program: "winget".into(),
        code: Some(1),
        summary: "failed".into(),
        detail: String::new(),
    }
    .into();
    assert_eq!(exit_code_for_error(&cmd_fail), 1);

    let generic = anyhow::anyhow!("unexpected failure");
    assert_eq!(exit_code_for_error(&generic), 1);
}

#[test]
fn parses_prefixed_and_scoped_cli_targets() {
    assert_eq!(
        parse_cli_target_spec("npm:@typescript/native-preview").unwrap(),
        (
            Some(PackageSourceKind::Npm),
            "@typescript/native-preview".into()
        )
    );
    assert_eq!(
        parse_cli_target_spec("@eslint/js").unwrap(),
        (Some(PackageSourceKind::Npm), "@eslint/js".into())
    );
    assert_eq!(
        parse_cli_target_spec("pipx:black").unwrap(),
        (Some(PackageSourceKind::Pipx), "black".into())
    );
    assert_eq!(
        parse_cli_target_spec("uv:ruff").unwrap(),
        (Some(PackageSourceKind::UvTool), "ruff".into())
    );
    assert_eq!(
        parse_cli_target_spec("dotnet:dotnet-ef").unwrap(),
        (Some(PackageSourceKind::DotNet), "dotnet-ef".into())
    );
    assert_eq!(
        parse_cli_target_spec("extras/lazygit").unwrap(),
        (Some(PackageSourceKind::Scoop), "extras/lazygit".into())
    );
    assert!(parse_cli_target_spec("npm:bad;cmd").is_err());
    assert!(parse_cli_target_spec("unknown:pkg").is_err());
}

#[test]
fn parses_debloat_subcommands() {
    assert_eq!(
        parse_cli_args(["altair", "debloat", "status", "--json"]).unwrap(),
        Some(CliCommand::Debloat {
            action: DebloatCliAction::Status { json: true }
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "debloat", "presets"]).unwrap(),
        Some(CliCommand::Debloat {
            action: DebloatCliAction::Presets
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "debloat", "plan", "--preset", "privacy-no-ai"]).unwrap(),
        Some(CliCommand::Debloat {
            action: DebloatCliAction::Plan {
                preset_id: Some("privacy-no-ai".into()),
                profile_path: None,
                json: false,
            }
        })
    );
    assert_eq!(
        parse_cli_args([
            "altair",
            "debloat",
            "plan",
            "--profile",
            "custom.toml",
            "--json"
        ])
        .unwrap(),
        Some(CliCommand::Debloat {
            action: DebloatCliAction::Plan {
                preset_id: None,
                profile_path: Some(PathBuf::from("custom.toml")),
                json: true,
            }
        })
    );
    assert_eq!(
        parse_cli_args([
            "altair",
            "debloat",
            "apply",
            "--preset",
            "safe-recommended",
            "--no-restore-point",
            "--yes"
        ])
        .unwrap(),
        Some(CliCommand::Debloat {
            action: DebloatCliAction::Apply {
                preset_id: Some("safe-recommended".into()),
                profile_path: None,
                create_restore_point: false,
                yes: true,
            }
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "debloat", "import", "profile.toml"]).unwrap(),
        Some(CliCommand::Debloat {
            action: DebloatCliAction::Import {
                path: PathBuf::from("profile.toml"),
                apply: false,
                yes: false,
            }
        })
    );
    assert_eq!(
        parse_cli_args([
            "altair",
            "debloat",
            "import",
            "profile.toml",
            "--apply",
            "-y"
        ])
        .unwrap(),
        Some(CliCommand::Debloat {
            action: DebloatCliAction::Import {
                path: PathBuf::from("profile.toml"),
                apply: true,
                yes: true,
            }
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "debloat", "undo", "--latest"]).unwrap(),
        Some(CliCommand::Debloat {
            action: DebloatCliAction::Undo { snapshot_id: None }
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "debloat", "export", "profile.toml"]).unwrap(),
        Some(CliCommand::Debloat {
            action: DebloatCliAction::Export {
                out_path: PathBuf::from("profile.toml")
            }
        })
    );
    assert!(
        parse_cli_args([
            "altair",
            "debloat",
            "plan",
            "--preset",
            "safe-recommended",
            "--profile",
            "a.toml"
        ])
        .is_err()
    );
    assert!(parse_cli_args(["altair", "debloat", "apply"]).is_err());
    assert!(parse_cli_args(["altair", "debloat", "import"]).is_err());
    assert!(parse_cli_args(["altair", "debloat"]).is_err());
    assert!(parse_cli_args(["altair", "debloat", "unknown"]).is_err());
}

#[test]
fn parses_release_check_args() {
    assert_eq!(
        parse_cli_args([
            "altair",
            "release-check",
            "--source",
            "gitlab",
            "--id",
            "org/app",
            "--json"
        ])
        .unwrap(),
        Some(CliCommand::ReleaseCheck {
            source: altair_pm::ExternalReleaseSource::GitLab,
            target: "org/app".to_string(),
            asset: None,
            json: true,
        })
    );
    assert_eq!(
        parse_cli_args([
            "altair",
            "release-check",
            "--source",
            "codeberg",
            "--id",
            "o/r"
        ])
        .unwrap(),
        Some(CliCommand::ReleaseCheck {
            source: altair_pm::ExternalReleaseSource::Gitea,
            target: "o/r".to_string(),
            asset: None,
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "release-check", "--source", "dolphin"]).unwrap(),
        Some(CliCommand::ReleaseCheck {
            source: altair_pm::ExternalReleaseSource::Dolphin,
            target: "beta".to_string(),
            asset: None,
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args([
            "altair",
            "release-check",
            "--source",
            "itchio",
            "--id",
            "maker.itch.io/game",
            "--asset",
            "win64"
        ])
        .unwrap(),
        Some(CliCommand::ReleaseCheck {
            source: altair_pm::ExternalReleaseSource::ItchIo,
            target: "maker.itch.io/game".to_string(),
            asset: Some("win64".to_string()),
            json: false,
        })
    );
    assert!(parse_cli_args(["altair", "release-check"]).is_err());
    assert!(parse_cli_args(["altair", "release-check", "--source", "gitlab"]).is_err());
    assert!(
        parse_cli_args([
            "altair",
            "release-check",
            "--source",
            "bogus",
            "--id",
            "a/b"
        ])
        .is_err()
    );
}

#[test]
fn parses_version_check_doctor_search_and_clean_commands() {
    assert_eq!(
        parse_cli_args(["altair", "--version"]).unwrap(),
        Some(CliCommand::Version)
    );
    assert_eq!(
        parse_cli_args(["altair", "-V"]).unwrap(),
        Some(CliCommand::Version)
    );
    assert_eq!(
        parse_cli_args(["altair", "version"]).unwrap(),
        Some(CliCommand::Version)
    );
    assert!(parse_cli_args(["altair", "--version", "extra"]).is_err());

    assert_eq!(
        parse_cli_args(["altair", "check"]).unwrap(),
        Some(CliCommand::Check {
            source: None,
            json: false
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "check", "--source", "winget", "--json"]).unwrap(),
        Some(CliCommand::Check {
            source: Some("winget".into()),
            json: true
        })
    );
    assert!(parse_cli_args(["altair", "check", "--bogus"]).is_err());
    assert!(parse_cli_args(["altair", "update", "--all", "--id", "Git.Git"]).is_err());

    assert_eq!(
        parse_cli_args(["altair", "doctor", "--json"]).unwrap(),
        Some(CliCommand::Doctor { json: true })
    );
    assert!(parse_cli_args(["altair", "doctor", "extra"]).is_err());

    assert_eq!(
        parse_cli_args([
            "altair", "search", "cherry", "studio", "--source", "github", "--limit", "10", "--json"
        ])
        .unwrap(),
        Some(CliCommand::Search {
            query: "cherry studio".into(),
            source: Some(PackageSourceKind::GitHub),
            limit: 10,
            json: true,
        })
    );
    assert!(parse_cli_args(["altair", "search"]).is_err());
    assert!(parse_cli_args(["altair", "search", "vlc", "--limit", "0"]).is_err());
    assert!(parse_cli_args(["altair", "search", "vlc", "--limit", "999"]).is_err());

    assert_eq!(
        parse_cli_args(["altair", "clean", "scan", "--age-hours", "48", "--json"]).unwrap(),
        Some(CliCommand::Clean {
            action: CleanCliAction::Scan {
                age_hours: 48,
                json: true,
            }
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "clean", "receipts", "--limit", "5"]).unwrap(),
        Some(CliCommand::Clean {
            action: CleanCliAction::Receipts {
                limit: 5,
                json: false,
            }
        })
    );
    assert!(parse_cli_args(["altair", "clean"]).is_err());
    assert!(parse_cli_args(["altair", "clean", "delete"]).is_err());
    assert!(parse_cli_args(["altair", "clean", "scan", "--age-hours", "99999"]).is_err());

    assert!(parse_cli_args(["altair", "debloat", "status", "--bogus"]).is_err());
    assert!(parse_cli_args(["altair", "debloat", "presets", "extra"]).is_err());
    assert!(parse_cli_args(["altair", "debloat", "undo", "snap1", "extra"]).is_err());
    assert!(parse_cli_args(["altair", "debloat", "export", "a.toml", "extra"]).is_err());
}

#[test]
fn parses_install_gui_flags() {
    assert_eq!(
        parse_cli_args(["altair", "install", "gui"]).unwrap(),
        Some(CliCommand::InstallGui(
            crate::gui_installer::GuiInstallOptions {
                version: None,
                silent: false,
                yes: false,
                json: false,
            }
        ))
    );
    assert_eq!(
        parse_cli_args([
            "altair",
            "install",
            "gui",
            "--version",
            "v0.7.1",
            "--silent",
            "--json"
        ])
        .unwrap(),
        Some(CliCommand::InstallGui(
            crate::gui_installer::GuiInstallOptions {
                version: Some("0.7.1".into()),
                silent: true,
                yes: false,
                json: true,
            }
        ))
    );
    assert!(parse_cli_args(["altair", "install"]).is_err());
    assert!(parse_cli_args(["altair", "install", "gui", "--version", "bad/ver"]).is_err());
    assert!(parse_cli_args(["altair", "install", "gui", "--bogus"]).is_err());
}

#[test]
fn parses_phase2_ipc_and_dual_mode_commands() {
    assert_eq!(
        parse_cli_args(["altair", "install", "vlc"]).unwrap(),
        Some(CliCommand::Install {
            id: "vlc".into(),
            source: None,
            version: None,
            mode: CliExecMode::Auto,
            focus: false,
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args([
            "altair",
            "install",
            "VideoLAN.VLC",
            "--source",
            "winget",
            "--version",
            "3.0.21",
            "--gui",
            "--focus",
            "--json"
        ])
        .unwrap(),
        Some(CliCommand::Install {
            id: "VideoLAN.VLC".into(),
            source: Some(PackageSourceKind::Winget),
            version: Some("3.0.21".into()),
            mode: CliExecMode::Gui,
            focus: true,
            json: true,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "install", "extras/7zip", "--headless"]).unwrap(),
        Some(CliCommand::Install {
            id: "extras/7zip".into(),
            source: None,
            version: None,
            mode: CliExecMode::Headless,
            focus: false,
            json: false,
        })
    );
    assert!(parse_cli_args(["altair", "install", "vlc", "--gui", "--headless"]).is_err());
    assert!(parse_cli_args(["altair", "install", "vlc", "--version", "-bad"]).is_err());
    assert!(parse_cli_args(["altair", "install", "--unknown"]).is_err());

    assert_eq!(
        parse_cli_args(["altair", "status", "--json"]).unwrap(),
        Some(CliCommand::Status { json: true })
    );
    assert!(parse_cli_args(["altair", "status", "extra"]).is_err());

    assert_eq!(
        parse_cli_args(["altair", "refresh", "--check-updates", "--json"]).unwrap(),
        Some(CliCommand::Refresh {
            check_updates: true,
            json: true,
        })
    );
    assert!(parse_cli_args(["altair", "refresh", "--bogus"]).is_err());

    assert_eq!(
        parse_cli_args(["altair", "queue", "list", "--json"]).unwrap(),
        Some(CliCommand::Queue {
            action: QueueCliAction::List,
            json: true,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "queue", "pause"]).unwrap(),
        Some(CliCommand::Queue {
            action: QueueCliAction::Pause,
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "queue", "resume"]).unwrap(),
        Some(CliCommand::Queue {
            action: QueueCliAction::Resume,
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "queue", "cancel", "12", "--json"]).unwrap(),
        Some(CliCommand::Queue {
            action: QueueCliAction::Cancel { task_id: 12 },
            json: true,
        })
    );
    assert!(parse_cli_args(["altair", "queue"]).is_err());
    assert!(parse_cli_args(["altair", "queue", "cancel"]).is_err());
    assert!(parse_cli_args(["altair", "queue", "cancel", "0"]).is_err());
    assert!(parse_cli_args(["altair", "queue", "cancel", "abc"]).is_err());
    assert!(parse_cli_args(["altair", "queue", "bogus"]).is_err());

    assert_eq!(
        parse_cli_args(["altair", "update", "--all", "--gui", "--focus", "--json"]).unwrap(),
        Some(CliCommand::Update {
            package_id: None,
            all: true,
            mode: CliExecMode::Gui,
            focus: true,
            json: true,
        })
    );
    assert!(parse_cli_args(["altair", "update", "--id", "Git.Git", "--gui"]).is_err());
    assert!(parse_cli_args(["altair", "update", "--all", "--gui", "--headless"]).is_err());
}

#[test]
fn parses_phase3_parity_commands() {
    assert_eq!(
        parse_cli_args([
            "altair",
            "uninstall",
            "VideoLAN.VLC",
            "--source",
            "winget",
            "--yes",
            "--json"
        ])
        .unwrap(),
        Some(CliCommand::Uninstall {
            id: "VideoLAN.VLC".into(),
            source: Some(PackageSourceKind::Winget),
            yes: true,
            json: true,
        })
    );
    assert!(parse_cli_args(["altair", "uninstall"]).is_err());

    assert_eq!(
        parse_cli_args(["altair", "startup", "list", "--json"]).unwrap(),
        Some(CliCommand::Startup {
            action: StartupCliAction::List,
            json: true,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "startup", "disable", "OneDrive"]).unwrap(),
        Some(CliCommand::Startup {
            action: StartupCliAction::Disable {
                id: "OneDrive".into()
            },
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "startup", "remove", "OneDrive", "--yes"]).unwrap(),
        Some(CliCommand::Startup {
            action: StartupCliAction::Remove {
                id: "OneDrive".into(),
                yes: true,
            },
            json: false,
        })
    );
    assert!(parse_cli_args(["altair", "startup", "bogus"]).is_err());

    assert_eq!(
        parse_cli_args([
            "altair",
            "pack",
            "create",
            "Dev",
            "--from-installed",
            "--out",
            "dev.toml"
        ])
        .unwrap(),
        Some(CliCommand::Pack {
            action: PackCliAction::Create {
                name: "Dev".into(),
                from_installed: true,
                out_path: Some(PathBuf::from("dev.toml")),
            },
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "pack", "import", "dev.toml", "--install", "--yes"]).unwrap(),
        Some(CliCommand::Pack {
            action: PackCliAction::Import {
                path: PathBuf::from("dev.toml"),
                install: true,
                yes: true,
            },
            json: false,
        })
    );
    assert!(parse_cli_args(["altair", "pack"]).is_err());

    assert_eq!(
        parse_cli_args([
            "altair",
            "favorites",
            "add",
            "VideoLAN.VLC",
            "--source",
            "winget",
            "--name",
            "VLC"
        ])
        .unwrap(),
        Some(CliCommand::FavoritesAdd {
            id: "VideoLAN.VLC".into(),
            source: Some(PackageSourceKind::Winget),
            name: Some("VLC".into()),
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "favorites", "remove", "VideoLAN.VLC", "--json"]).unwrap(),
        Some(CliCommand::FavoritesRemove {
            id: "VideoLAN.VLC".into(),
            json: true,
        })
    );

    assert_eq!(
        parse_cli_args(["altair", "duplicates", "--json"]).unwrap(),
        Some(CliCommand::Duplicates { json: true })
    );

    assert_eq!(
        parse_cli_args([
            "altair",
            "restore-points",
            "create",
            "--desc",
            "Before clean"
        ])
        .unwrap(),
        Some(CliCommand::RestorePoints {
            action: RestorePointsCliAction::Create {
                description: "Before clean".into()
            },
            json: false,
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "restore-points", "delete", "7", "--yes"]).unwrap(),
        Some(CliCommand::RestorePoints {
            action: RestorePointsCliAction::Delete {
                sequence_number: 7,
                yes: true,
            },
            json: false,
        })
    );
    assert!(parse_cli_args(["altair", "restore-points", "delete", "0"]).is_err());

    assert_eq!(
        parse_cli_args([
            "altair",
            "settings",
            "set",
            "enable_scoop",
            "true",
            "--json"
        ])
        .unwrap(),
        Some(CliCommand::Settings {
            action: SettingsCliAction::Set {
                key: "enable_scoop".into(),
                value: "true".into(),
            },
            json: true,
        })
    );
    assert!(parse_cli_args(["altair", "settings", "set", "only_key"]).is_err());

    assert_eq!(
        parse_cli_args([
            "altair",
            "clean",
            "apply",
            "--age-hours",
            "12",
            "--category",
            "user_temp",
            "--nobin",
            "--yes",
            "--json"
        ])
        .unwrap(),
        Some(CliCommand::Clean {
            action: CleanCliAction::Apply {
                age_hours: 12,
                category: Some("user_temp".into()),
                nobin: true,
                yes: true,
                json: true,
            }
        })
    );
    assert_eq!(
        parse_cli_args(["altair", "clean", "apply", "--yes"]).unwrap(),
        Some(CliCommand::Clean {
            action: CleanCliAction::Apply {
                age_hours: altair_core::DEFAULT_CLEANER_AGE_HOURS,
                category: None,
                nobin: false,
                yes: true,
                json: false,
            }
        })
    );
    assert!(parse_cli_args(["altair", "clean", "apply", "--category", "not_a_cat"]).is_err());
}
