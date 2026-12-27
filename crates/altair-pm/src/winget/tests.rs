use super::parser::read_cr_or_lf_chunk;
use super::*;

#[tokio::test]
async fn winget_install_and_upgrade_reject_flag_injection() {
    let (tx, _rx) = mpsc::channel(4);
    let req = InstallRequest {
        package_id: "--force".into(),
        source: PackageSourceKind::Winget,
        scope: InstallScope::User,
        arch: TargetArch::Auto,
        interactive: false,
        custom_location: None,
        custom_args: None,
        version: None,
        skip_hash_check: false,
        prefer_portable: false,
    };
    let err = WingetProvider::new()
        .install(&req, tx.clone())
        .await
        .unwrap_err();
    assert!(matches!(
        err.downcast_ref::<ProviderError>(),
        Some(ProviderError::InvalidInput(_))
    ));

    let err2 = WingetProvider::new()
        .upgrade("/silent", tx)
        .await
        .unwrap_err();
    assert!(matches!(
        err2.downcast_ref::<ProviderError>(),
        Some(ProviderError::InvalidInput(_))
    ));
}

#[test]
fn parses_winget_installer_url_and_host() {
    let sample = "Found PowerShell [Microsoft.PowerShell]\nVersion: 7.7.1.0\nInstaller:\n  Installer Type: msi\n  Installer Url: https://download.microsoft.com/download/pwsh-7.7.1.msi\n";
    let url = parse_winget_installer_url(sample).unwrap();
    assert_eq!(
        url,
        "https://download.microsoft.com/download/pwsh-7.7.1.msi"
    );
    assert_eq!(
        extract_url_host(&url).as_deref(),
        Some("download.microsoft.com")
    );
    assert_eq!(
        extract_url_host(
            "https://github.com/PowerShell/PowerShell/releases/download/v7.7.0/pwsh.msi"
        )
        .as_deref(),
        Some("github.com")
    );
}

#[test]
fn parses_winget_show_metadata_description_and_github_repo() {
    let sample = concat!(
        "Found PowerToys [Microsoft.PowerToys]\n",
        "Publisher: Microsoft Corporation\n",
        "Description:\n",
        "  Microsoft PowerToys is a set of utilities for power users to tune and\n",
        "  streamline their Windows experience for greater productivity.\n",
        "Homepage: https://github.com/microsoft/PowerToys\n",
        "Installer SHA256: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n",
    );
    let meta = parse_winget_show_metadata(sample);
    assert!(
        meta.description
            .as_deref()
            .unwrap()
            .contains("Microsoft PowerToys is a set of utilities")
    );
    assert_eq!(meta.publisher.as_deref(), Some("Microsoft Corporation"));
    assert_eq!(meta.github_repo.as_deref(), Some("microsoft/PowerToys"));
    assert!(meta.sha256.is_some());
}

#[test]
fn maps_common_winget_hresult_codes_and_parses_pins() {
    let msg = format_winget_error_message(-1978335215, None, None); // 0x8A150011
    assert!(msg.to_ascii_lowercase().contains("hash mismatch"));
    let net = format_winget_error_message(1, Some("Installer failed: 0x80072EE7"), None);
    assert!(net.to_ascii_lowercase().contains("dns failure"));
    let src_missing = format_winget_error_message(-1978335217, None, None); // 0x8A15000F
    assert!(
        src_missing
            .to_ascii_lowercase()
            .contains("source data is missing")
    );
    assert!(src_missing.contains("0x8A15000F"));

    let pin_table = "\
Name           Id                 Version Pin type Source
---------------------------------------------------------
Mozilla Firefox Mozilla.Firefox   130.*   Pinning  winget
";
    let pins = parse_winget_pin_table(pin_table);
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].id, "Mozilla.Firefox");

    let denied = format_winget_error_message(-1978334956, None, None); // 0x8A150114
    assert!(denied.contains("0x8A150114"));
    assert!(denied.to_ascii_lowercase().contains("in-place upgrades"));
    assert!(is_clean_upgrade_error(Some(&denied), "Vendor.SomeApp"));
    assert!(!is_clean_upgrade_error(
        Some(&denied),
        "Chocolatey.Chocolatey"
    ));
    assert!(is_chocolatey_winget_conflict(
        Some(&denied),
        "Chocolatey.Chocolatey"
    ));
    assert!(!is_chocolatey_winget_conflict(
        Some(&denied),
        "Vendor.SomeApp"
    ));
}

#[test]
fn parses_localized_and_multi_section_winget_tables() {
    // Spanish Windows `winget list` + multi-section `winget upgrade`
    let spanish_list = "\u{feff}\
Nombre                              Id                           Versión        Disponible     Origen
----------------------------------------------------------------------------------------------------------
VLC media player                    VideoLAN.VLC                 3.0.20         3.0.21         winget
Git                                 Git.Git                      2.47.0                        winget
";
    let apps = parse_winget_list_table(spanish_list);
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].id, "VideoLAN.VLC");
    assert_eq!(apps[0].installed_version, "3.0.20");
    assert_eq!(apps[0].available_version.as_deref(), Some("3.0.21"));
    assert_eq!(apps[1].id, "Git.Git");
    assert_eq!(apps[1].available_version, None);

    // French uppercase ID + German umlauts + multi-section explicit upgrade table + prose footer
    let french_and_explicit = "\
Nom                                 ID                           Version        Disponible     Source
----------------------------------------------------------------------------------------------------------
7-Zip                               7zip.7zip                    24.08          24.09          winget
1 mise à niveau disponible.

Los siguientes paquetes tienen una actualización disponible, pero requieren especificar explícitamente la actualización:
Name                                Id                           Version        Available      Source
----------------------------------------------------------------------------------------------------------
Chocolatey (Install Only)           Chocolatey.Chocolatey        2.4.0          2.8.0.0        winget
";
    let upds = parse_winget_upgrade_table(french_and_explicit);
    assert_eq!(upds.len(), 2);
    assert_eq!(upds[0].package_id, "7zip.7zip");
    assert_eq!(upds[0].available_version, "24.09");
    assert_eq!(upds[1].package_id, "Chocolatey.Chocolatey");
    assert_eq!(upds[1].available_version, "2.8.0.0");

    // German headers + Unicode app names before Id + 3-column list without Available/Source
    let german_and_unicode = "\
Name                                Id                           Version        Verfügbar      Quelle
----------------------------------------------------------------------------------------------------------
µTorrent Web                        BitTorrent.uTorrent          1.2.3          1.2.4          winget
";
    let de_upds = try_parse_winget_upgrade_table(german_and_unicode).unwrap();
    assert_eq!(de_upds.len(), 1);
    assert_eq!(de_upds[0].name, "µTorrent Web");
    assert_eq!(de_upds[0].package_id, "BitTorrent.uTorrent");
    assert_eq!(de_upds[0].available_version, "1.2.4");

    let minimal_three_col = "\
Name                                Id                           Version
---------------------------------------------------------------------------
Łukasiewicz Tool                    Org.Lukasiewicz              2.0.0
";
    let min_apps = try_parse_winget_list_table(minimal_three_col).unwrap();
    assert_eq!(min_apps.len(), 1);
    assert_eq!(min_apps[0].id, "Org.Lukasiewicz");
    assert_eq!(min_apps[0].installed_version, "2.0.0");
    assert_eq!(min_apps[0].available_version, None);

    // No-updates prose returns empty Ok without error
    let no_updates = "No installed package found matching input criteria.\r\n";
    assert!(
        try_parse_winget_upgrade_table(no_updates)
            .unwrap()
            .is_empty()
    );

    // Divider with unparseable single-column/malformed header produces explicit Err diagnostic
    let malformed = "\
UnparseableHeaderWithoutColumns
---------------------------------------------
JustSomeBrokenLine
";
    assert!(try_parse_winget_list_table(malformed).is_err());

    // Multi-byte UTF-8 headers (Russian) + unlisted header words structural fallback
    let cyrillic_unknown = "\
Имя                                 КолонкаId                    Выпуск         Новое          Где
----------------------------------------------------------------------------------------------------------
Obsidian                            Obsidian.Obsidian            1.6.7          1.7.4          winget
";
    let c_upds = parse_winget_upgrade_table(cyrillic_unknown);
    assert_eq!(c_upds.len(), 1);
    assert_eq!(c_upds[0].package_id, "Obsidian.Obsidian");
    assert_eq!(c_upds[0].available_version, "1.7.4");
}

#[tokio::test]
async fn streams_carriage_return_progress_lines_immediately() {
    let stream = b"10%\r20%\r30%\r  12,4 MB / 24,8 MB\r\n50%\r\nPartialEOF".to_vec();
    let mut reader = tokio::io::BufReader::new(stream.as_slice());
    let mut buf = Vec::new();
    let mut chunks = Vec::new();
    while let Ok(Some(c)) = read_cr_or_lf_chunk(&mut reader, &mut buf).await {
        let clean = String::from_utf8_lossy(c).trim().to_string();
        if !clean.is_empty() {
            chunks.push(clean);
        }
    }
    assert_eq!(
        chunks,
        vec![
            "10%",
            "20%",
            "30%",
            "12,4 MB / 24,8 MB",
            "50%",
            "PartialEOF"
        ]
    );
    assert_eq!(extract_mb_ratio("12,4 MB / 24,8 MB"), Some(37.5));
}

#[tokio::test]
async fn cancellation_terminates_child_process_cleanly() {
    let mut cmd = tokio::process::Command::new(if cfg!(windows) { "cmd" } else { "sh" });
    if cfg!(windows) {
        cmd.args(["/C", "ping -n 10 127.0.0.1 >nul"]);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
    } else {
        cmd.args(["-c", "sleep 10"]);
    }
    cmd.kill_on_drop(true);
    let child = cmd.spawn().expect("spawn child");
    let _guard = ChildJobGuard::attach(&child);
    drop(child);
    drop(_guard);
}

#[test]
fn unscoped_install_args_and_scope_mismatch_detection_work() {
    let req = InstallRequest {
        package_id: "Ray-lea.Argus".into(),
        source: PackageSourceKind::Winget,
        scope: InstallScope::User,
        arch: TargetArch::Auto,
        interactive: false,
        custom_location: None,
        custom_args: None,
        version: None,
        skip_hash_check: false,
        prefer_portable: false,
    };
    let scoped = WingetProvider::build_install_args(&req);
    assert!(scoped.windows(2).any(|w| w == ["--scope", "user"]));
    let unscoped = WingetProvider::build_install_args_unscoped(&req);
    assert!(!unscoped.iter().any(|a| a == "--scope"));
    assert!(unscoped.windows(2).any(|w| w == ["--id", "Ray-lea.Argus"]));

    assert!(is_winget_scope_mismatch_error(
        "No applicable installer found; see logs for more details."
    ));
    assert!(is_winget_scope_mismatch_error(
        "winget exited with code 0x8A150010"
    ));
    assert!(!is_winget_scope_mismatch_error("Cancelled by user"));
    assert!(is_winget_package_missing_error(
        "No package found matching input criteria."
    ));
}

#[test]
fn os_managed_edge_updates_and_clean_upgrade_are_skipped_by_default() {
    use altair_core::{InstalledApp, PackageSourceKind};

    assert!(!is_clean_upgrade_error(
        Some(
            "A newer version was found, but the install technology is different from the current version installed."
        ),
        "Microsoft.Edge"
    ));
    assert!(is_clean_upgrade_error(
        Some(
            "A newer version was found, but the install technology is different from the current version installed."
        ),
        "Some.OtherApp"
    ));

    let mut installed = vec![InstalledApp {
        id: "Microsoft.Edge".into(),
        name: "Microsoft Edge".into(),
        publisher: "Microsoft".into(),
        installed_version: "156.0.4314.58".into(),
        available_version: Some("159.0.4402.70".into()),
        source: PackageSourceKind::Winget,
        update_source: Some(PackageSourceKind::Winget),
        winget_id: Some("Microsoft.Edge".into()),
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
        is_self_updating: true,
        estimated_size_kb: None,
        install_date: None,
    }];
    let mut updates = vec![crate::PackageUpdateInfo {
        package_id: "Microsoft.Edge".into(),
        name: "Microsoft Edge".into(),
        current_version: "156.0.4314.58".into(),
        available_version: "159.0.4402.70".into(),
        source: PackageSourceKind::Winget,
    }];
    crate::strip_edge_updates(&mut installed, &mut updates, false);
    assert!(updates.is_empty());
    assert_eq!(installed[0].available_version, None);
    assert_eq!(installed[0].update_source, None);
}
