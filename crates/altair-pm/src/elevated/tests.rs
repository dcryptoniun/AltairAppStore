use super::*;

#[test]
fn marker_parser_and_script_escaping_handle_quotes() {
    assert_eq!(
        parse_elevated_marker("@@ALTAIR_START:2"),
        Some(ElevatedMarker::Start(2))
    );
    assert_eq!(
        parse_elevated_marker("@@ALTAIR_DONE:1:1603"),
        Some(ElevatedMarker::Done(1, 1603))
    );
    assert_eq!(parse_elevated_marker("Starting package install..."), None);

    let script = build_elevated_script(
        &[ElevatedCommandSpec {
            display_cmd: "winget upgrade --id Foo'Bar".to_string(),
            program: "winget".to_string(),
            args: vec![
                "upgrade".to_string(),
                "--id".to_string(),
                "Foo'Bar".to_string(),
            ],
            machine_fallback_args: None,
            follow_up_args: Some(vec!["install".to_string(), "Foo'Bar".to_string()]),
            note: Some("[admin] Preserving user settings".to_string()),
            skip_desktop_shortcut: false,
            skip_start_menu_shortcuts: false,
        }],
        Path::new(r"C:\Temp\it's\out.log"),
    );
    assert!(script.contains("'C:\\Temp\\it''s\\out.log'"));
    assert!(script.contains("'Foo''Bar'"));
    assert!(script.contains("$__followArgs = @('install', 'Foo''Bar')"));
}

#[test]
fn validates_elevated_program_allowlist_and_manifest_roundtrip() {
    assert!(validate_elevated_program(r"C:\ProgramData\chocolatey\bin\choco.exe").is_ok());
    assert!(validate_elevated_program(
            r"C:\Program Files\WindowsApps\Microsoft.DesktopAppInstaller_1.24.0_x64__8wekyb3d8bbwe\winget.exe"
        )
        .is_ok());
    assert!(
        validate_elevated_program(r"C:\Users\Alice\AppData\Local\Microsoft\WindowsApps\winget.exe")
            .is_ok()
    );
    assert!(
            validate_elevated_program(
                r"C:\Users\Alice\AppData\Local\Microsoft\WindowsApps\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\winget.exe"
            )
            .is_ok()
        );
    // Reject bare unqualified names, scoop, PowerShell hosts, scripts, and arbitrary paths.
    assert!(validate_elevated_program("winget").is_err());
    assert!(validate_elevated_program("choco.exe").is_err());
    assert!(validate_elevated_program(r"C:\Users\Alice\scoop\shims\scoop.exe").is_err());
    assert!(validate_elevated_program("pwsh.exe").is_err());
    assert!(validate_elevated_program("powershell.exe").is_err());
    assert!(validate_elevated_program(r"C:\ProgramData\chocolatey\bin\choco.bat").is_err());
    assert!(validate_elevated_program(r"C:\Temp\winget.exe").is_err());
    assert!(validate_elevated_program("cmd.exe").is_err());
    assert!(validate_elevated_program("winget & calc.exe").is_err());
    assert!(
            validate_elevated_program(
                r"C:\Users\Alice\AppData\Local\Microsoft\WindowsApps\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\sub\winget.exe"
            )
            .is_err()
        );
    assert!(
        validate_elevated_program(
            r"C:\Program Files\WindowsApps\Microsoft.DesktopAppInstaller_1.0\..\Evil\winget.exe"
        )
        .is_err()
    );
    assert!(
            validate_elevated_program(
                r"C:\Users\Alice\AppData\Local\Microsoft\WindowsApps\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\winget.exe"
            )
            .is_ok()
        );
    assert!(validate_elevated_program(r"C:\ProgramData\chocolatey\bin\evil.exe").is_err());
    assert!(validate_elevated_program("").is_err());
    assert_eq!(escape_ps_single("a\u{2019}b"), "a\u{2019}\u{2019}b");
    assert!(
        validate_elevated_args(
            r"C:\ProgramData\chocolatey\bin\choco.exe",
            &["upgrade".into(), "git".into()]
        )
        .is_ok()
    );
    assert!(
        validate_elevated_args(
            r"C:\ProgramData\chocolatey\bin\choco.exe",
            &["source".into(), "add".into()]
        )
        .is_err()
    );

    let manifest = ElevatedJobManifest {
        version: 1,
        log_path: PathBuf::from(r"C:\Temp\out.log"),
        specs: vec![ElevatedCommandSpec {
            display_cmd: "winget upgrade --id Git.Git".into(),
            program: "winget".into(),
            args: vec!["upgrade".into(), "--id".into(), "Git.Git".into()],
            machine_fallback_args: None,
            follow_up_args: None,
            note: None,
            skip_desktop_shortcut: true,
            skip_start_menu_shortcuts: false,
        }],
        startup_ops: Vec::new(),
        restore_point: None,
        restore_point_ops: Vec::new(),
        cleanup_ops: Vec::new(),
        debloat_ops: Vec::new(),
        cleaner_ops: vec![ElevatedCleanerOp::RemovePath {
            category_id: "system_temp".into(),
            path: PathBuf::from(r"C:\Windows\Temp\old.tmp"),
        }],
        cleaner_age_filter_hours: 24,
        cleaner_use_recycle_bin: true,
    };
    let json = serde_json::to_string(&manifest).unwrap();
    let decoded: ElevatedJobManifest = serde_json::from_str(&json).unwrap();
    assert_eq!(manifest, decoded);
}

#[test]
fn shell_execute_error_and_missing_elevator_messages_are_actionable() {
    let cancelled = format_shell_execute_error(
        "The operation was canceled by the user.",
        Some(0x8007_04C7u32 as i32),
    );
    assert!(cancelled.to_ascii_lowercase().contains("cancelled"));

    let blocked = format_shell_execute_error("Application Control blocked", Some(4551));
    assert!(blocked.contains("Unblock"));

    let denied = format_shell_execute_error("Access is denied.", Some(0x8007_0005u32 as i32));
    assert!(denied.contains("SmartScreen") || denied.contains("antivirus"));

    let missing = format_shell_execute_error("File not found", Some(2));
    assert!(missing.contains("altair-elevator.exe"));
    assert!(missing.contains("portable ZIP"));
}

#[test]
fn detects_winget_source_data_missing_without_recursing() {
    let winget = r"C:\Users\Alice\AppData\Local\Microsoft\WindowsApps\winget.exe";
    let choco = r"C:\ProgramData\chocolatey\bin\choco.exe";
    let upgrade_args = vec![
        "upgrade".to_string(),
        "--id".to_string(),
        "Git.Git".to_string(),
    ];
    let source_args = vec!["source".to_string(), "update".to_string()];

    // Matches exact HRESULT exit code (0x8A15000F / -1978335217)
    assert!(is_winget_source_data_missing(
        winget,
        &upgrade_args,
        0x8A15_000Fu32 as i32,
        false
    ));
    // Matches output marker even if exit code was wrapped as 1 (localized WinGet output)
    assert!(is_winget_source_data_missing(
        winget,
        &upgrade_args,
        1,
        true
    ));
    // Never triggers on other exit codes, non-winget tools, or recursive `winget source` calls
    assert!(!is_winget_source_data_missing(
        winget,
        &upgrade_args,
        0x8A15_0010u32 as i32,
        false
    ));
    assert!(!is_winget_source_data_missing(
        choco,
        &upgrade_args,
        1,
        true
    ));
    assert!(!is_winget_source_data_missing(
        winget,
        &source_args,
        0x8A15_000Fu32 as i32,
        true
    ));
}
