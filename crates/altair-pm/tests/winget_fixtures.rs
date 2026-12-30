use altair_pm::{try_parse_winget_list_table, try_parse_winget_upgrade_table};

#[test]
fn parses_german_winget_upgrade_fixture() {
    let raw = include_str!("fixtures/winget_de_DE.txt");
    let updates = try_parse_winget_upgrade_table(raw).expect("de-DE table should parse");
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].package_id, "Microsoft.VisualStudioCode");
    assert_eq!(updates[0].available_version, "1.97.0");
    assert_eq!(updates[1].package_id, "7zip.7zip");
    assert_eq!(updates[1].current_version, "24.09");
    assert_eq!(updates[1].available_version, "24.10");
}

#[test]
fn parses_japanese_winget_upgrade_fixture() {
    let raw = include_str!("fixtures/winget_ja_JP.txt");
    let updates = try_parse_winget_upgrade_table(raw).expect("ja-JP table should parse");
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].package_id, "Microsoft.VSCode");
    assert_eq!(updates[1].package_id, "Microsoft.PowerToys");
}

#[test]
fn parses_chinese_winget_upgrade_fixture() {
    let raw = include_str!("fixtures/winget_zh_CN.txt");
    let updates = try_parse_winget_upgrade_table(raw).expect("zh-CN table should parse");
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].package_id, "Git.Git");
    assert_eq!(updates[1].package_id, "VideoLAN.VLC");
}

#[test]
fn parses_edge_case_winget_list_fixture_with_cr_unicode_and_missing_cols() {
    let raw = include_str!("fixtures/winget_edge_cases.txt");
    let apps = try_parse_winget_list_table(raw).expect("edge-case table should parse");
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].id, "Org.VersionApp");
    assert_eq!(apps[0].installed_version, "1.2.3");
    assert_eq!(apps[1].id, "Org.UnicodeTool");
    assert_eq!(apps[1].installed_version, "2.0.0");
}

#[test]
fn rejects_malformed_winget_table_header_instead_of_returning_empty() {
    let raw = include_str!("fixtures/winget_malformed.txt");
    assert!(try_parse_winget_list_table(raw).is_err());
    assert!(try_parse_winget_upgrade_table(raw).is_err());
}

#[test]
fn empty_output_without_divider_returns_empty_ok() {
    let raw = "No installed package found matching input criteria.\r\n";
    let apps = try_parse_winget_list_table(raw).expect("no-match notice is valid empty");
    assert!(apps.is_empty());
}
