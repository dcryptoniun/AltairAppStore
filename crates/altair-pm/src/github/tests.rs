use super::portable::uninstall_github_portable_app_in_root;
use super::*;
use altair_core::{InstallScope, PackageSourceKind, TargetArch};

#[test]
fn extracts_checksums_from_release_body_and_winget_show() {
    let digest = "a".repeat(64);
    let body = format!("Checksums:\n`{digest}`  my-app-setup.exe");
    assert_eq!(
        extract_sha256_from_release_body(&body, "my-app-setup.exe").as_deref(),
        Some(digest.as_str())
    );
    let show = format!(
        "Version: 1.2.3\nInstaller Sha256: {}\n",
        digest.to_uppercase()
    );
    assert_eq!(
        parse_winget_installer_sha256(&show).as_deref(),
        Some(digest.as_str())
    );
}

#[test]
fn pick_windows_asset_prefers_x64_installers_and_skips_arm64_and_debug() {
    let asset = |name: &str| GitHubReleaseAsset {
        name: name.to_string(),
        size: 1024,
        browser_download_url: format!("https://github.com/org/app/releases/download/v1/{name}"),
    };
    let release = GitHubReleaseInfo {
        tag_name: "v1.0.0".into(),
        name: None,
        body: None,
        html_url: "https://github.com/org/app/releases/tag/v1.0.0".into(),
        published_at: None,
        prerelease: false,
        draft: false,
        assets: vec![
            asset("app-linux-x64.tar.gz"),
            asset("app-windows-arm64-setup.exe"),
            asset("app-symbols.pdb.zip"),
            asset("app-v1.0.0-source.zip"),
            asset("app-v1.0.0-windows-x64-portable.zip"),
            asset("app-v1.0.0-windows-x64-setup.exe"),
        ],
    };
    assert_eq!(
        pick_windows_asset(&release).map(|a| a.name.as_str()),
        Some("app-v1.0.0-windows-x64-setup.exe")
    );

    let no_win_release = GitHubReleaseInfo {
        assets: vec![asset("app-macos-universal.dmg"), asset("app-arm64.exe")],
        ..release
    };
    assert!(pick_windows_asset(&no_win_release).is_none());
}

#[test]
fn loose_version_comparison_handles_tags_and_dotted_versions() {
    assert!(is_version_newer_loose("1.2.0", "v1.2.1"));
    assert!(is_version_newer_loose("2.4", "2.4.1"));
    assert!(is_version_newer_loose("2026.11.1", "r2026.12.0"));
    assert!(!is_version_newer_loose("1.2.3", "v1.2.3"));
    assert!(!is_version_newer_loose("2.0.0", "v1.9.9"));
}

#[tokio::test]
async fn trusted_release_bytes_rejects_redirect_to_untrusted_host() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await;
            let resp = "HTTP/1.1 302 Found\r\nLocation: https://evil.example.invalid/SHA256SUMS.txt\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = sock.write_all(resp.as_bytes()).await;
        }
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let url = format!("http://127.0.0.1:{}/SHA256SUMS.txt", addr.port());
    assert!(
        fetch_trusted_release_bytes(&client, &url, MAX_CHECKSUM_BYTES)
            .await
            .is_err()
    );
}

#[test]
fn pick_windows_asset_honors_arch_and_prefer_portable_and_source_name() {
    let asset = |name: &str| GitHubReleaseAsset {
        name: name.to_string(),
        size: 1024,
        browser_download_url: format!("https://github.com/org/app/releases/download/v1/{name}"),
    };
    let release = GitHubReleaseInfo {
        tag_name: "v1.2.0".into(),
        name: None,
        body: None,
        html_url: "https://github.com/org/app/releases/tag/v1.2.0".into(),
        published_at: None,
        prerelease: false,
        draft: false,
        assets: vec![
            asset("SourceGit-v1.2.0-win-x64.zip"),
            asset("SourceGit-v1.2.0-win-arm64.zip"),
            asset("SourceGit-v1.2.0-windows-x64-setup.exe"),
            asset("SourceGit-v1.2.0-windows-arm64-setup.exe"),
        ],
    };
    assert_eq!(
        pick_windows_asset_with_options(&release, TargetArch::X64, true).map(|a| a.name.as_str()),
        Some("SourceGit-v1.2.0-win-x64.zip")
    );
    assert_eq!(
        pick_windows_asset_with_options(&release, TargetArch::Arm64, false)
            .map(|a| a.name.as_str()),
        Some("SourceGit-v1.2.0-windows-arm64-setup.exe")
    );
    assert_eq!(
        pick_windows_asset_with_options(&release, TargetArch::Arm64, true).map(|a| a.name.as_str()),
        Some("SourceGit-v1.2.0-win-arm64.zip")
    );
}

#[test]
fn exe_installer_flavor_and_arg_builders_handle_all_frameworks() {
    let dir = std::env::temp_dir().join(format!("altair-flavor-test-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);

    let inno = dir.join("MyApp-Setup.exe");
    fs::write(&inno, b"MZ....Inno Setup Setup Data (6.3.0)").unwrap();
    assert_eq!(
        detect_exe_installer_flavor(&inno),
        ExeInstallerFlavor::InnoSetup
    );
    let inno_args = build_exe_installer_arg_candidates(
        ExeInstallerFlavor::InnoSetup,
        false,
        InstallScope::Machine,
        Some(r"D:\Apps\MyApp"),
        None,
    );
    assert_eq!(
        inno_args[0],
        vec![
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/SP-",
            "/ALLUSERS",
            r"/DIR=D:\Apps\MyApp",
        ]
    );

    let nsis = dir.join("Other-Installer.exe");
    fs::write(&nsis, b"MZ....NullsoftInst").unwrap();
    assert_eq!(detect_exe_installer_flavor(&nsis), ExeInstallerFlavor::Nsis);
    let nsis_args = build_exe_installer_arg_candidates(
        ExeInstallerFlavor::Nsis,
        false,
        InstallScope::User,
        Some(r"D:\Apps\Other"),
        Some("--extra"),
    );
    assert_eq!(nsis_args[0], vec!["/S", "--extra", r"/D=D:\Apps\Other"]);

    let portable = dir.join("iconger.exe");
    fs::write(&portable, b"MZ....pure-portable-binary").unwrap();
    assert_eq!(
        detect_exe_installer_flavor(&portable),
        ExeInstallerFlavor::PortableStandalone
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn portable_receipt_scan_and_exe_discovery_work() {
    let root = std::env::temp_dir().join(format!("altair-port-scan-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let app_dir = root.join("iconger");
    fs::create_dir_all(&app_dir).unwrap();
    let exe = app_dir.join("iconger.exe");
    fs::write(&exe, b"MZ").unwrap();
    fs::write(app_dir.join("unins000.exe"), b"MZ").unwrap();

    let found = find_primary_portable_exe(&app_dir, "iconger").unwrap();
    assert_eq!(
        found.file_name().and_then(|n| n.to_str()),
        Some("iconger.exe")
    );

    write_portable_receipt(&PortableAppReceipt {
        slug: "iconger".into(),
        name: "Iconger".into(),
        publisher: "rs4t".into(),
        version: "0.14.2".into(),
        github_repo: "rs4t/iconger".into(),
        exe_path: exe.to_string_lossy().into_owned(),
        shortcut_path: None,
        install_dir: app_dir.to_string_lossy().into_owned(),
        installed_at: "2026-12-15".into(),
    })
    .unwrap();

    let scanned = scan_portable_github_apps_in_root(&root);
    assert_eq!(scanned.len(), 1);
    assert_eq!(scanned[0].source, PackageSourceKind::GitHub);
    assert_eq!(scanned[0].id, "rs4t/iconger");
    assert_eq!(scanned[0].installed_version, "0.14.2");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn github_asset_hints_pin_exact_templated_and_glob_matches() {
    let release = GitHubReleaseInfo {
        tag_name: "v1.2.3".into(),
        name: Some("v1.2.3".into()),
        body: Some(String::new()),
        html_url: String::new(),
        published_at: None,
        prerelease: false,
        draft: false,
        assets: vec![
            GitHubReleaseAsset {
                name: "DemoTool-Generic.exe".into(),
                size: 10,
                browser_download_url: "https://example.com/generic.exe".into(),
            },
            GitHubReleaseAsset {
                name: "DemoTool-1.2.3-Setup.exe".into(),
                size: 10,
                browser_download_url: "https://example.com/setup.exe".into(),
            },
            GitHubReleaseAsset {
                name: "DemoTool-1.2.3-win64-portable.zip".into(),
                size: 10,
                browser_download_url: "https://example.com/portable.zip".into(),
            },
            GitHubReleaseAsset {
                name: "DemoTool-1.2.3-arm64.msi".into(),
                size: 10,
                browser_download_url: "https://example.com/arm64.msi".into(),
            },
        ],
    };
    let hints = altair_core::GitHubAssetHints {
        setup_asset: Some("DemoTool-{version}-Setup.exe".into()),
        portable_asset: Some("DemoTool-*-win64-portable.zip".into()),
        arm64_asset: Some("DemoTool-{version}-arm64.msi".into()),
    };

    assert_eq!(
        pick_windows_asset_with_hints(&release, TargetArch::X64, false, Some(&hints))
            .map(|a| a.name.as_str()),
        Some("DemoTool-1.2.3-Setup.exe")
    );
    assert_eq!(
        pick_windows_asset_with_hints(&release, TargetArch::X64, true, Some(&hints))
            .map(|a| a.name.as_str()),
        Some("DemoTool-1.2.3-win64-portable.zip")
    );
    assert_eq!(
        pick_windows_asset_with_hints(&release, TargetArch::Arm64, false, Some(&hints))
            .map(|a| a.name.as_str()),
        Some("DemoTool-1.2.3-arm64.msi")
    );
}

#[test]
fn portable_receipt_rejects_missing_exe_and_out_of_root_escapes() {
    let base = std::env::temp_dir().join(format!("altair-port-sec-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let root = base.join("AltairPortable");
    let outside = base.join("OutsideApp");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&outside).unwrap();

    let outside_exe = outside.join("victim.exe");
    fs::write(&outside_exe, b"MZ").unwrap();
    let outside_doc = outside.join("important.txt");
    fs::write(&outside_doc, b"keep").unwrap();

    // 1. Receipt with missing executable must not scan as installed.
    let missing_dir = root.join("missing-exe");
    fs::create_dir_all(&missing_dir).unwrap();
    write_portable_receipt(&PortableAppReceipt {
        slug: "missing-exe".into(),
        name: "Missing".into(),
        publisher: "Dev".into(),
        version: "1.0.0".into(),
        github_repo: "dev/missing".into(),
        exe_path: missing_dir.join("gone.exe").to_string_lossy().into_owned(),
        shortcut_path: None,
        install_dir: missing_dir.to_string_lossy().into_owned(),
        installed_at: "2026-12-15".into(),
    })
    .unwrap();

    // 2. Receipt pointing exe_path outside app directory must be rejected.
    let escaped_dir = root.join("escaped");
    fs::create_dir_all(&escaped_dir).unwrap();
    write_portable_receipt(&PortableAppReceipt {
        slug: "escaped".into(),
        name: "Escaped".into(),
        publisher: "Dev".into(),
        version: "1.0.0".into(),
        github_repo: "dev/escaped".into(),
        exe_path: outside_exe.to_string_lossy().into_owned(),
        shortcut_path: Some(outside_doc.to_string_lossy().into_owned()),
        install_dir: escaped_dir.to_string_lossy().into_owned(),
        installed_at: "2026-12-15".into(),
    })
    .unwrap();

    // 3. Crafted receipt in outside directory must not be deleted even if install_location passed.
    write_portable_receipt(&PortableAppReceipt {
        slug: "outside".into(),
        name: "Outside".into(),
        publisher: "Dev".into(),
        version: "1.0.0".into(),
        github_repo: "dev/outside".into(),
        exe_path: outside_exe.to_string_lossy().into_owned(),
        shortcut_path: Some(outside_doc.to_string_lossy().into_owned()),
        install_dir: outside.to_string_lossy().into_owned(),
        installed_at: "2026-12-15".into(),
    })
    .unwrap();

    assert!(scan_portable_github_apps_in_root(&root).is_empty());

    let deleted_outside = uninstall_github_portable_app_in_root(
        &root,
        "dev/outside",
        Some(&outside.to_string_lossy()),
    )
    .unwrap();
    assert!(!deleted_outside);
    assert!(outside.is_dir());
    assert!(outside_doc.is_file());

    let _ = uninstall_github_portable_app_in_root(&root, "dev/escaped", None).unwrap();
    assert!(
        outside_doc.is_file(),
        "non-StartMenu file must never be deleted"
    );

    let _ = fs::remove_dir_all(&base);
}

#[tokio::test]
async fn mocked_github_api_checks_outcomes_etag_and_auth_header() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    clear_github_release_cache();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}", addr.port());
    let hit_count = Arc::new(AtomicUsize::new(0));
    let saw_auth = Arc::new(AtomicUsize::new(0));
    let saw_if_none_match = Arc::new(AtomicUsize::new(0));

    let hit_srv = hit_count.clone();
    let auth_srv = saw_auth.clone();
    let inm_srv = saw_if_none_match.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let hit_c = hit_srv.clone();
            let auth_c = auth_srv.clone();
            let inm_c = inm_srv.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let first_line = req.lines().next().unwrap_or("");
                let path = first_line.split_whitespace().nth(1).unwrap_or("/");
                if req
                    .to_ascii_lowercase()
                    .contains("authorization: bearer test-pat-123")
                {
                    auth_c.fetch_add(1, Ordering::SeqCst);
                }
                if req
                    .to_ascii_lowercase()
                    .contains("if-none-match: \"etag-v2\"")
                {
                    inm_c.fetch_add(1, Ordering::SeqCst);
                }
                hit_c.fetch_add(1, Ordering::SeqCst);

                let (status, extra_headers, body) = match path {
                    "/repos/ok/app/releases/latest" => {
                        if req.to_ascii_lowercase().contains("if-none-match: \"etag-v2\"") {
                            ("304 Not Modified", "ETag: \"etag-v2\"\r\nX-RateLimit-Remaining: 4999\r\n", "".to_string())
                        } else {
                            (
                                "200 OK",
                                "ETag: \"etag-v2\"\r\nX-RateLimit-Limit: 5000\r\nX-RateLimit-Remaining: 4999\r\n",
                                r#"{"tag_name":"v2.0.0","html_url":"https://github.com/ok/app/releases/tag/v2.0.0","prerelease":false,"draft":false,"assets":[{"name":"app-windows-x64-setup.exe","size":2048,"browser_download_url":"https://github.com/ok/app/releases/download/v2.0.0/app-windows-x64-setup.exe"}]}"#.to_string(),
                            )
                        }
                    }
                    "/repos/noasset/app/releases/latest" => (
                        "200 OK",
                        "",
                        r#"{"tag_name":"v2.0.0","html_url":"https://github.com/noasset/app/releases/tag/v2.0.0","prerelease":false,"draft":false,"assets":[{"name":"app-linux.tar.gz","size":512,"browser_download_url":"https://github.com/noasset/app/releases/download/v2.0.0/app-linux.tar.gz"}]}"#.to_string(),
                    ),
                    "/repos/preonly/app/releases/latest" | "/repos/norel/app/releases/latest" | "/repos/missing/app/releases/latest" => (
                        "404 Not Found",
                        "",
                        r#"{"message":"Not Found"}"#.to_string(),
                    ),
                    "/repos/missing/app" => ("404 Not Found", "", r#"{"message":"Not Found"}"#.to_string()),
                    "/repos/preonly/app" | "/repos/norel/app" => ("200 OK", "", r#"{"full_name":"x"}"#.to_string()),
                    "/repos/preonly/app/releases?per_page=3" => (
                        "200 OK",
                        "",
                        r#"[{"tag_name":"v2.1.0-beta.1","html_url":"https://github.com/preonly/app/releases/tag/v2.1.0-beta.1","prerelease":true,"draft":false,"assets":[]}]"#.to_string(),
                    ),
                    "/repos/norel/app/releases?per_page=3" => ("200 OK", "", "[]".to_string()),
                    "/repos/limited/app/releases/latest" => (
                        "429 Too Many Requests",
                        "Retry-After: 42\r\nX-RateLimit-Remaining: 0\r\n",
                        r#"{"message":"rate limit exceeded"}"#.to_string(),
                    ),
                    "/repos/badjson/app/releases/latest" => ("200 OK", "", "{broken".to_string()),
                    _ => ("404 Not Found", "", "{}".to_string()),
                };

                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let cfg = GitHubClientConfig {
        api_base_url: base_url.clone(),
        token: Some("test-pat-123".into()),
        bypass_cache: false,
    };

    // 1. UpdateAvailable + Bearer header + ETag caching
    let res = check_github_repo_update_with_config(&client, "ok/app", "1.0.0", &cfg)
        .await
        .unwrap();
    assert!(matches!(
        res,
        GitHubCheckOutcome::UpdateAvailable {
            latest_version,
            ..
        } if latest_version == "2.0.0"
    ));
    assert_eq!(saw_auth.load(Ordering::SeqCst), 1);

    // 2. Second check within TTL hits in-memory cache without sending HTTP request
    let hits_before_ttl = hit_count.load(Ordering::SeqCst);
    let res_cached = check_github_repo_update_with_config(&client, "ok/app", "2.0.0", &cfg)
        .await
        .unwrap();
    assert!(matches!(res_cached, GitHubCheckOutcome::UpToDate { .. }));
    assert_eq!(hit_count.load(Ordering::SeqCst), hits_before_ttl);

    // 3. No compatible Windows asset
    let no_asset = check_github_repo_update_with_config(&client, "noasset/app", "1.0.0", &cfg)
        .await
        .unwrap();
    assert!(matches!(
        no_asset,
        GitHubCheckOutcome::NoCompatibleWindowsAsset { .. }
    ));

    // 4. Prerelease-only repo
    let pre = check_github_repo_update_with_config(&client, "preonly/app", "1.0.0", &cfg)
        .await
        .unwrap();
    assert!(matches!(pre, GitHubCheckOutcome::PrereleaseOnly { .. }));

    // 5. No published releases
    let norel = check_github_repo_update_with_config(&client, "norel/app", "1.0.0", &cfg)
        .await
        .unwrap();
    assert!(matches!(norel, GitHubCheckOutcome::NoReleasesPublished));

    // 6. 404 repo not found
    let missing = check_github_repo_update_with_config(&client, "missing/app", "1.0.0", &cfg)
        .await
        .unwrap();
    assert!(matches!(missing, GitHubCheckOutcome::RepoNotFound));

    // 7. 429 rate limited
    let limited = check_github_repo_update_with_config(&client, "limited/app", "1.0.0", &cfg)
        .await
        .unwrap();
    assert!(matches!(
        limited,
        GitHubCheckOutcome::RateLimited {
            reset_hint: Some(h)
        } if h.contains("42s")
    ));

    // 8. Malformed JSON returns Err
    assert!(
        check_github_repo_update_with_config(&client, "badjson/app", "1.0.0", &cfg)
            .await
            .is_err()
    );

    // 9. Probe /rate_limit handles both unauthenticated, authenticated, and rejected 401 tokens
    let rl_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let rl_addr = rl_listener.local_addr().unwrap();
    let rl_base = format!("http://{rl_addr}");
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        while let Ok((mut sock, _)) = rl_listener.accept().await {
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                let resp = if req.contains("authorization: bearer good-pat") {
                    let body = r#"{"resources":{"core":{"limit":5000,"remaining":4998,"reset":4102444800}}}"#;
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                } else if req.contains("authorization: bearer bad-pat") {
                    let body = r#"{"message":"Bad credentials"}"#;
                    format!(
                        "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                } else {
                    let body =
                        r#"{"resources":{"core":{"limit":60,"remaining":57,"reset":4102444800}}}"#;
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                };
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });

    reset_github_rate_limit_status();
    let unauth_st = probe_github_rate_limit_with_config(
        &client,
        &GitHubClientConfig {
            api_base_url: rl_base.clone(),
            token: None,
            bypass_cache: true,
        },
    )
    .await
    .unwrap();
    assert!(!unauth_st.authenticated);
    assert_eq!(unauth_st.limit, Some(60));
    assert_eq!(unauth_st.remaining, Some(57));

    let auth_st = probe_github_rate_limit_with_config(
        &client,
        &GitHubClientConfig {
            api_base_url: rl_base.clone(),
            token: Some("good-pat".into()),
            bypass_cache: true,
        },
    )
    .await
    .unwrap();
    assert!(auth_st.authenticated);
    assert_eq!(auth_st.limit, Some(5000));
    assert_eq!(auth_st.remaining, Some(4998));

    let bad_res = probe_github_rate_limit_with_config(
        &client,
        &GitHubClientConfig {
            api_base_url: rl_base,
            token: Some("bad-pat".into()),
            bypass_cache: true,
        },
    )
    .await;
    assert!(bad_res.is_err());
    let after_bad = last_github_rate_limit_status();
    assert!(!after_bad.authenticated);
    assert!(after_bad.last_auth_error.is_some());
}
