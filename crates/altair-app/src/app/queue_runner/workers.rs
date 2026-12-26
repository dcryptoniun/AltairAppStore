use super::super::*;

pub(super) struct GitHubOpContext<'a> {
    pub(super) kind: QueueTaskKind,
    pub(super) package_id: &'a str,
    pub(super) github_repo: &'a str,
    pub(super) app_slug: Option<&'a str>,
    pub(super) app_name: &'a str,
    pub(super) publisher: &'a str,
    pub(super) req: &'a InstallRequest,
    pub(super) github_asset_hints: Option<&'a altair_core::GitHubAssetHints>,
    pub(super) github_enabled: bool,
    pub(super) http: &'a reqwest::Client,
    pub(super) stage_dir: &'a std::path::Path,
    pub(super) portable_roots: &'a [std::path::PathBuf],
    pub(super) portable_root_override: Option<&'a std::path::Path>,
    pub(super) preserve_custom_location_on_update: bool,
    pub(super) prevent_duplicate_install_on_update: bool,
    pub(super) location_is_explicit: bool,
    pub(super) preserve_patterns: &'a [String],
    pub(super) portable_backup_mode: altair_core::PortableUpdateBackupMode,
    pub(super) backup_root_dir: &'a std::path::Path,
    pub(super) backup_retention_count: usize,
    pub(super) skip_desktop_shortcut: bool,
    pub(super) skip_start_menu_shortcuts: bool,
    pub(super) elevate: bool,
    pub(super) auto_elevate: bool,
    pub(super) prefer_pwsh7: bool,
    pub(super) inst_uninstall_cmd: Option<&'a str>,
    pub(super) inst_install_loc: Option<&'a str>,
    pub(super) inst_winget_id: Option<&'a str>,
    pub(super) fallback_source: Option<&'a (PackageSourceKind, String)>,
    pub(super) clean_upgrade: bool,
    pub(super) effective_scope_override: Option<altair_core::InstallScope>,
    pub(super) force_allusers: bool,
    pub(super) prog_tx: &'a mpsc::Sender<ProgressEvent>,
}

pub(super) struct StandardOpContext<'a> {
    pub(super) source: PackageSourceKind,
    pub(super) kind: QueueTaskKind,
    pub(super) package_id: &'a str,
    pub(super) app_slug: Option<&'a str>,
    pub(super) app_name: &'a str,
    pub(super) publisher: &'a str,
    pub(super) req: &'a InstallRequest,
    pub(super) github_enabled: bool,
    pub(super) http: &'a reqwest::Client,
    pub(super) stage_dir: &'a std::path::Path,
    pub(super) portable_roots: &'a [std::path::PathBuf],
    pub(super) portable_root_override: Option<&'a std::path::Path>,
    pub(super) preserve_custom_location_on_update: bool,
    pub(super) prevent_duplicate_install_on_update: bool,
    pub(super) location_is_explicit: bool,
    pub(super) preserve_patterns: &'a [String],
    pub(super) portable_backup_mode: altair_core::PortableUpdateBackupMode,
    pub(super) backup_root_dir: &'a std::path::Path,
    pub(super) backup_retention_count: usize,
    pub(super) skip_desktop_shortcut: bool,
    pub(super) skip_start_menu_shortcuts: bool,
    pub(super) clean_upgrade: bool,
    pub(super) effective_scope_override: Option<altair_core::InstallScope>,
    pub(super) force_allusers: bool,
    pub(super) elevate: bool,
    pub(super) auto_elevate: bool,
    pub(super) prefer_pwsh7: bool,
    pub(super) inst_uninstall_cmd: Option<&'a str>,
    pub(super) inst_install_loc: Option<&'a str>,
    pub(super) inst_winget_id: Option<&'a str>,
    pub(super) fallback_source: Option<&'a (PackageSourceKind, String)>,
    pub(super) prog_tx: &'a mpsc::Sender<ProgressEvent>,
}

async fn run_winget_elevated_install(
    package_id: &str,
    req: &InstallRequest,
    prefer_pwsh7: bool,
    skip_desktop_shortcut: bool,
    skip_start_menu_shortcuts: bool,
    prog_tx: &mpsc::Sender<ProgressEvent>,
) -> anyhow::Result<()> {
    let mut machine_req = req.clone();
    machine_req.scope = altair_core::InstallScope::Machine;
    let args = WingetProvider::build_install_args(&machine_req);
    let unscoped_args = WingetProvider::build_install_args_unscoped(req);
    let program = altair_pm::resolve_elevated_winget_program()
        .map(|p| p.to_string_lossy().into_owned())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Could not locate a trusted WindowsApps winget.exe for elevated install of {package_id}."
            )
        })?;
    let spec = ElevatedCommandSpec {
        display_cmd: format!("winget {}", args.join(" ")),
        program,
        args,
        machine_fallback_args: Some(unscoped_args),
        follow_up_args: None,
        note: Some(format!(
            "[winget] Installing {package_id} with Machine / default scope..."
        )),
        skip_desktop_shortcut,
        skip_start_menu_shortcuts,
    };
    let (tx, mut rx) = mpsc::unbounded_channel::<ElevatedBatchEvent>();
    let runner = tokio::spawn(altair_pm::run_elevated_batch(vec![spec], prefer_pwsh7, tx));
    let mut final_res: Option<anyhow::Result<()>> = None;
    while let Some(ev) = rx.recv().await {
        match ev {
            ElevatedBatchEvent::Started(_) => {
                let _ = prog_tx
                    .send(ProgressEvent::Status(
                        "Installing with Machine scope (Admin)...".into(),
                    ))
                    .await;
            }
            ElevatedBatchEvent::Output(_, pev) => {
                let _ = prog_tx.send(pev).await;
            }
            ElevatedBatchEvent::Finished { result, .. } => {
                final_res = Some(result);
            }
        }
    }
    let _ = runner.await;
    final_res.unwrap_or_else(|| {
        Err(anyhow::anyhow!(
            "Elevated WinGet install exited unexpectedly."
        ))
    })
}

async fn run_winget_install_with_scope_recovery(
    p: &WingetProvider,
    ctx: &StandardOpContext<'_>,
) -> anyhow::Result<()> {
    let first_res = p.install(ctx.req, ctx.prog_tx.clone()).await;
    let Err(first_err) = first_res else {
        return Ok(());
    };
    let err_str = first_err.to_string();
    let can_retry_scope = ctx.req.scope == altair_core::InstallScope::User
        && ctx.effective_scope_override.is_none()
        && altair_pm::is_winget_scope_mismatch_error(&err_str);
    if !can_retry_scope {
        return Err(first_err);
    }

    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[winget] No user-scoped installer published for {}; retrying with Machine / default scope...",
            ctx.package_id
        )))
        .await;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Status("Retrying in Machine scope...".into()))
        .await;

    if altair_pm::is_running_elevated() {
        let mut machine_req = ctx.req.clone();
        machine_req.scope = altair_core::InstallScope::Machine;
        match p.install(&machine_req, ctx.prog_tx.clone()).await {
            Ok(()) => return Ok(()),
            Err(m_err) if altair_pm::is_winget_scope_mismatch_error(&m_err.to_string()) => {
                return p.install_unscoped(ctx.req, ctx.prog_tx.clone()).await;
            }
            Err(m_err) => return Err(m_err),
        }
    }

    if ctx.auto_elevate {
        return run_winget_elevated_install(
            ctx.package_id,
            ctx.req,
            ctx.prefer_pwsh7,
            ctx.skip_desktop_shortcut,
            ctx.skip_start_menu_shortcuts,
            ctx.prog_tx,
        )
        .await;
    }

    p.install_unscoped(ctx.req, ctx.prog_tx.clone()).await
}

async fn dispatch_basic_provider<P: altair_pm::PackageProvider>(
    p: &P,
    ctx: &StandardOpContext<'_>,
) -> anyhow::Result<()> {
    match ctx.kind {
        QueueTaskKind::Install | QueueTaskKind::Adopt => {
            if let Err(err) = p.install(ctx.req, ctx.prog_tx.clone()).await {
                if let Some(fallback_res) =
                    try_standard_fallback_source(ctx, &err.to_string()).await
                {
                    return fallback_res;
                }
                return Err(err);
            }
            Ok(())
        }
        QueueTaskKind::Update => p.upgrade(ctx.package_id, ctx.prog_tx.clone()).await,
        QueueTaskKind::Uninstall => p.uninstall(ctx.package_id, ctx.prog_tx.clone()).await,
    }
}

async fn try_standard_fallback_source(
    ctx: &StandardOpContext<'_>,
    reason: &str,
) -> Option<anyhow::Result<()>> {
    let (alt_src, alt_id) = ctx.fallback_source?;
    let err_low = reason.to_ascii_lowercase();
    if err_low.contains("cancel") || err_low.contains("1223") {
        return None;
    }
    if ctx.kind == QueueTaskKind::Update && ctx.prevent_duplicate_install_on_update {
        let has_custom_loc = ctx.location_is_explicit
            || ctx.inst_install_loc.is_some_and(|loc| {
                altair_pm::is_non_default_install_location(loc, &altair_pm::default_portable_root())
            });
        let alt_preserves_custom_dir = *alt_src == PackageSourceKind::GitHub
            && ctx
                .req
                .custom_location
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty());
        if has_custom_loc && !alt_preserves_custom_dir {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[duplicate-guard] Skipping fallback to {} ({alt_id}) during update to avoid creating a duplicate install away from your custom folder.",
                    alt_src.display_name()
                )))
                .await;
            return None;
        }
    }
    if matches!(ctx.kind, QueueTaskKind::Install | QueueTaskKind::Adopt) {
        let app_name = ctx.app_name.to_string();
        let pkg_id = ctx.package_id.to_string();
        let already_landed =
            tokio::task::spawn_blocking(move || detect_registry_landing(&app_name, &pkg_id))
                .await
                .unwrap_or(false);
        if already_landed {
            return None;
        }
    }
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[{}] {reason} — falling back to {alt_src:?} ({alt_id})...",
            ctx.source.display_name()
        )))
        .await;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Status(format!(
            "Falling back to {}...",
            alt_src.display_name()
        )))
        .await;
    let mut alt_req = ctx.req.clone();
    alt_req.package_id = alt_id.clone();
    alt_req.source = *alt_src;
    alt_req.version = None;
    if *alt_src == PackageSourceKind::GitHub {
        return Some(
            Box::pin(run_github_package_op(GitHubOpContext {
                kind: ctx.kind,
                package_id: alt_id,
                github_repo: alt_id,
                app_slug: ctx.app_slug,
                app_name: ctx.app_name,
                publisher: ctx.publisher,
                req: &alt_req,
                github_asset_hints: None,
                github_enabled: ctx.github_enabled,
                http: ctx.http,
                stage_dir: ctx.stage_dir,
                portable_roots: ctx.portable_roots,
                portable_root_override: ctx.portable_root_override,
                preserve_custom_location_on_update: ctx.preserve_custom_location_on_update,
                prevent_duplicate_install_on_update: ctx.prevent_duplicate_install_on_update,
                location_is_explicit: ctx.location_is_explicit,
                preserve_patterns: ctx.preserve_patterns,
                portable_backup_mode: ctx.portable_backup_mode,
                backup_root_dir: ctx.backup_root_dir,
                backup_retention_count: ctx.backup_retention_count,
                skip_desktop_shortcut: ctx.skip_desktop_shortcut,
                skip_start_menu_shortcuts: ctx.skip_start_menu_shortcuts,
                elevate: ctx.elevate,
                auto_elevate: ctx.auto_elevate,
                prefer_pwsh7: ctx.prefer_pwsh7,
                inst_uninstall_cmd: ctx.inst_uninstall_cmd,
                inst_install_loc: ctx.inst_install_loc,
                inst_winget_id: ctx.inst_winget_id,
                fallback_source: None,
                clean_upgrade: ctx.clean_upgrade,
                effective_scope_override: ctx.effective_scope_override,
                force_allusers: ctx.force_allusers,
                prog_tx: ctx.prog_tx,
            }))
            .await,
        );
    }
    Some(
        run_standard_provider_op(&StandardOpContext {
            source: *alt_src,
            kind: ctx.kind,
            package_id: alt_id,
            app_slug: ctx.app_slug,
            app_name: ctx.app_name,
            publisher: ctx.publisher,
            req: &alt_req,
            github_enabled: ctx.github_enabled,
            http: ctx.http,
            stage_dir: ctx.stage_dir,
            portable_roots: ctx.portable_roots,
            portable_root_override: ctx.portable_root_override,
            preserve_custom_location_on_update: ctx.preserve_custom_location_on_update,
            prevent_duplicate_install_on_update: ctx.prevent_duplicate_install_on_update,
            location_is_explicit: ctx.location_is_explicit,
            preserve_patterns: ctx.preserve_patterns,
            portable_backup_mode: ctx.portable_backup_mode,
            backup_root_dir: ctx.backup_root_dir,
            backup_retention_count: ctx.backup_retention_count,
            skip_desktop_shortcut: ctx.skip_desktop_shortcut,
            skip_start_menu_shortcuts: ctx.skip_start_menu_shortcuts,
            clean_upgrade: ctx.clean_upgrade,
            effective_scope_override: ctx.effective_scope_override,
            force_allusers: ctx.force_allusers,
            elevate: ctx.elevate,
            auto_elevate: ctx.auto_elevate,
            prefer_pwsh7: ctx.prefer_pwsh7,
            inst_uninstall_cmd: ctx.inst_uninstall_cmd,
            inst_install_loc: ctx.inst_install_loc,
            inst_winget_id: ctx.inst_winget_id,
            fallback_source: None,
            prog_tx: ctx.prog_tx,
        })
        .await,
    )
}

async fn run_winget_upgrade_with_scope_recovery(
    p: &WingetProvider,
    ctx: &StandardOpContext<'_>,
) -> anyhow::Result<()> {
    let custom_loc_owned = ctx
        .req
        .custom_location
        .as_deref()
        .and_then(altair_core::AltairSettings::normalize_location_path)
        .filter(|loc| {
            ctx.location_is_explicit
                || altair_pm::is_non_default_install_location(
                    loc,
                    &altair_pm::default_portable_root(),
                )
        });
    let custom_loc = custom_loc_owned.as_deref();
    if let Some(loc) = custom_loc {
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[winget] Preserving custom install location during update: {loc}"
            )))
            .await;
    }
    let first_res = p
        .upgrade_with_location(
            ctx.package_id,
            ctx.effective_scope_override,
            ctx.force_allusers,
            false,
            custom_loc,
            ctx.prog_tx.clone(),
        )
        .await;
    let Err(first_err) = first_res else {
        return Ok(());
    };
    let err_str = first_err.to_string();
    if !altair_pm::is_winget_scope_mismatch_error(&err_str) {
        return Err(first_err);
    }

    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[winget] Upgrade scope mismatch for {} ({err_str}); retrying unscoped...",
            ctx.package_id
        )))
        .await;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Status("Retrying update unscoped...".into()))
        .await;

    if let Ok(()) = p
        .upgrade_with_location(
            ctx.package_id,
            None,
            ctx.force_allusers,
            false,
            custom_loc,
            ctx.prog_tx.clone(),
        )
        .await
    {
        return Ok(());
    }

    if ctx.auto_elevate
        && !altair_pm::is_running_elevated()
        && let Some(program) =
            altair_pm::resolve_elevated_winget_program().map(|p| p.to_string_lossy().into_owned())
    {
        let args = WingetProvider::build_upgrade_args_with_location(
            ctx.package_id,
            Some(altair_core::InstallScope::Machine),
            true,
            false,
            custom_loc,
        );
        let unscoped_args = WingetProvider::build_upgrade_args_with_location(
            ctx.package_id,
            None,
            false,
            false,
            custom_loc,
        );
        let spec = ElevatedCommandSpec {
            display_cmd: format!("winget {}", args.join(" ")),
            program,
            args,
            machine_fallback_args: Some(unscoped_args),
            follow_up_args: None,
            note: Some(format!(
                "[winget] Retrying elevated upgrade for {}...",
                ctx.package_id
            )),
            skip_desktop_shortcut: ctx.skip_desktop_shortcut,
            skip_start_menu_shortcuts: ctx.skip_start_menu_shortcuts,
        };
        let (tx, mut rx) = mpsc::unbounded_channel::<ElevatedBatchEvent>();
        let runner = tokio::spawn(altair_pm::run_elevated_batch(
            vec![spec],
            ctx.prefer_pwsh7,
            tx,
        ));
        let mut final_res: Option<anyhow::Result<()>> = None;
        while let Some(ev) = rx.recv().await {
            match ev {
                ElevatedBatchEvent::Output(_, pev) => {
                    let _ = ctx.prog_tx.send(pev).await;
                }
                ElevatedBatchEvent::Finished { result, .. } => {
                    final_res = Some(result);
                }
                ElevatedBatchEvent::Started(_) => {}
            }
        }
        let _ = runner.await;
        if let Some(res) = final_res {
            return res;
        }
    }

    Err(first_err)
}

pub(super) fn run_standard_provider_op<'a>(
    ctx: &'a StandardOpContext<'a>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send + 'a>> {
    Box::pin(async move {
        match ctx.source {
            PackageSourceKind::MsStore => {
                dispatch_basic_provider(&altair_pm::MsStoreProvider::new(), ctx).await?;
            }
            PackageSourceKind::Scoop => {
                dispatch_basic_provider(&ScoopProvider::new(), ctx).await?;
            }
            PackageSourceKind::Chocolatey => {
                dispatch_basic_provider(&ChocoProvider::new(), ctx).await?;
            }
            PackageSourceKind::Npm => {
                dispatch_basic_provider(&altair_pm::NpmProvider::new(), ctx).await?;
            }
            PackageSourceKind::Pipx => {
                dispatch_basic_provider(&altair_pm::PipxProvider::new(), ctx).await?;
            }
            PackageSourceKind::UvTool => {
                dispatch_basic_provider(&altair_pm::UvToolProvider::new(), ctx).await?;
            }
            PackageSourceKind::DotNet => {
                dispatch_basic_provider(&altair_pm::DotNetToolProvider::new(), ctx).await?;
            }
            PackageSourceKind::Cargo => {
                dispatch_basic_provider(&altair_pm::CargoProvider::new(), ctx).await?;
            }
            PackageSourceKind::PowerShellGallery => {
                dispatch_basic_provider(&altair_pm::PowerShellGalleryProvider::new(), ctx).await?;
            }
            PackageSourceKind::Bun => {
                dispatch_basic_provider(&altair_pm::BunProvider::new(), ctx).await?;
            }
            PackageSourceKind::Pip => {
                dispatch_basic_provider(&altair_pm::PipProvider::new(), ctx).await?;
            }
            PackageSourceKind::Vcpkg => {
                dispatch_basic_provider(&altair_pm::VcpkgProvider::new(), ctx).await?;
            }
            PackageSourceKind::Unknown => {
                if ctx.kind == QueueTaskKind::Uninstall {
                    if let Some(cmd) = ctx.inst_uninstall_cmd {
                        altair_pm::execute_arp_uninstall(
                            cmd,
                            ctx.req.interactive,
                            ctx.elevate,
                            ctx.prog_tx,
                        )
                        .await?;
                    } else if !ctx.package_id.to_ascii_lowercase().starts_with("msix\\")
                        && let Some(wid) = ctx.inst_winget_id
                    {
                        WingetProvider::new()
                            .uninstall(wid, ctx.prog_tx.clone())
                            .await?;
                    } else {
                        anyhow::bail!(
                            "No standalone uninstall command recorded for {}.",
                            ctx.app_name
                        );
                    }
                } else {
                    anyhow::bail!("Unknown package source for {}.", ctx.app_name);
                }
            }
            _ => {
                let p = WingetProvider::new();
                match ctx.kind {
                    QueueTaskKind::Install | QueueTaskKind::Adopt => {
                        if let Err(err) = run_winget_install_with_scope_recovery(&p, ctx).await {
                            let err_str = err.to_string();
                            let recoverable = altair_pm::is_winget_package_missing_error(&err_str)
                                || altair_pm::is_winget_scope_mismatch_error(&err_str);
                            if recoverable
                                && let Some(fallback_res) =
                                    try_standard_fallback_source(ctx, &err_str).await
                            {
                                return fallback_res;
                            }
                            return Err(err);
                        }
                    }
                    QueueTaskKind::Update => {
                        if ctx.clean_upgrade {
                            p.clean_upgrade_with_location(
                                ctx.package_id,
                                ctx.effective_scope_override.unwrap_or(ctx.req.scope),
                                ctx.req.custom_location.as_deref(),
                                ctx.prog_tx.clone(),
                            )
                            .await?
                        } else {
                            run_winget_upgrade_with_scope_recovery(&p, ctx).await?
                        }
                    }
                    QueueTaskKind::Uninstall => {
                        if let Err(err) = p.uninstall(ctx.package_id, ctx.prog_tx.clone()).await {
                            if let Some(cmd) = ctx.inst_uninstall_cmd {
                                let _ = ctx
                                    .prog_tx
                                    .send(ProgressEvent::LogLine(format!(
                                        "[winget] WinGet uninstall failed ({err}); falling back to Windows uninstall command..."
                                    )))
                                    .await;
                                altair_pm::execute_arp_uninstall(
                                    cmd,
                                    ctx.req.interactive,
                                    ctx.elevate,
                                    ctx.prog_tx,
                                )
                                .await?;
                            } else {
                                return Err(err);
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    })
}

async fn try_github_fallback_source(
    ctx: &GitHubOpContext<'_>,
    reason: &str,
) -> Option<anyhow::Result<()>> {
    let (alt_src, alt_id) = ctx.fallback_source?;
    let low = reason.to_ascii_lowercase();
    if low.contains("cancel") || low.contains("1223") || low.contains("declined") {
        return None;
    }
    if !matches!(ctx.kind, QueueTaskKind::Install | QueueTaskKind::Adopt) {
        return None;
    }
    // Avoid overwriting/duplicating when the failed GitHub installer already registered an ARP entry.
    let app_name = ctx.app_name.to_string();
    let pkg_id = ctx.package_id.to_string();
    let already_landed =
        tokio::task::spawn_blocking(move || detect_registry_landing(&app_name, &pkg_id))
            .await
            .unwrap_or(false);
    if already_landed {
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[github] Detected installed entry in Windows Registry after installer exit — skipping secondary fallback ({alt_id})."
            )))
            .await;
        return Some(Ok(()));
    }
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[github] {reason} — automatically falling back to {alt_src:?} ({alt_id})..."
        )))
        .await;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Status(format!(
            "Falling back to {alt_src:?}..."
        )))
        .await;
    let mut alt_req = ctx.req.clone();
    alt_req.package_id = alt_id.clone();
    alt_req.source = *alt_src;
    alt_req.version = None;
    Some(
        run_standard_provider_op(&StandardOpContext {
            source: *alt_src,
            kind: ctx.kind,
            package_id: alt_id,
            app_slug: ctx.app_slug,
            app_name: ctx.app_name,
            publisher: ctx.publisher,
            req: &alt_req,
            github_enabled: ctx.github_enabled,
            http: ctx.http,
            stage_dir: ctx.stage_dir,
            portable_roots: ctx.portable_roots,
            portable_root_override: ctx.portable_root_override,
            preserve_custom_location_on_update: ctx.preserve_custom_location_on_update,
            prevent_duplicate_install_on_update: ctx.prevent_duplicate_install_on_update,
            location_is_explicit: ctx.location_is_explicit,
            preserve_patterns: ctx.preserve_patterns,
            portable_backup_mode: ctx.portable_backup_mode,
            backup_root_dir: ctx.backup_root_dir,
            backup_retention_count: ctx.backup_retention_count,
            skip_desktop_shortcut: ctx.skip_desktop_shortcut,
            skip_start_menu_shortcuts: ctx.skip_start_menu_shortcuts,
            clean_upgrade: ctx.clean_upgrade,
            effective_scope_override: ctx.effective_scope_override,
            force_allusers: ctx.force_allusers,
            elevate: ctx.elevate,
            auto_elevate: ctx.auto_elevate,
            prefer_pwsh7: ctx.prefer_pwsh7,
            inst_uninstall_cmd: ctx.inst_uninstall_cmd,
            inst_install_loc: ctx.inst_install_loc,
            inst_winget_id: ctx.inst_winget_id,
            fallback_source: None,
            prog_tx: ctx.prog_tx,
        })
        .await,
    )
}

pub(super) async fn run_github_package_op(ctx: GitHubOpContext<'_>) -> anyhow::Result<()> {
    if ctx.kind == QueueTaskKind::Uninstall {
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::Status(
                "Uninstalling GitHub package...".into(),
            ))
            .await;
        let mut uninstall_roots = ctx.portable_roots.to_vec();
        if let Some(custom_parent) = ctx
            .req
            .custom_location
            .as_deref()
            .and_then(altair_core::AltairSettings::normalize_location_path)
            .and_then(|s| {
                std::path::PathBuf::from(s)
                    .parent()
                    .map(std::path::Path::to_path_buf)
            })
            && custom_parent.is_dir()
            && !uninstall_roots.iter().any(|r| r == &custom_parent)
        {
            uninstall_roots.push(custom_parent);
        }
        if altair_pm::uninstall_github_portable_app_in_roots(
            &uninstall_roots,
            ctx.package_id,
            ctx.inst_install_loc,
        )? {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] Removed portable installation and Start Menu shortcut for {}.",
                    ctx.app_name
                )))
                .await;
            return Ok(());
        }
        if let Some(cmd) = ctx.inst_uninstall_cmd {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] Running registered Windows uninstaller for {}...",
                    ctx.app_name
                )))
                .await;
            return altair_pm::execute_arp_uninstall(
                cmd,
                ctx.req.interactive,
                ctx.elevate,
                ctx.prog_tx,
            )
            .await;
        }
        if let Some(wid) = ctx
            .inst_winget_id
            .filter(|w| !w.eq_ignore_ascii_case(ctx.package_id))
        {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] No local ARP uninstall string found; delegating uninstall to WinGet ({wid})..."
                )))
                .await;
            return WingetProvider::new()
                .uninstall(wid, ctx.prog_tx.clone())
                .await;
        }
        anyhow::bail!(
            "Could not find a portable receipt, Windows ARP uninstall command, or WinGet ID for {}. Remove it manually via Windows Installed Apps if it was installed outside Altair.",
            ctx.app_name
        );
    }

    if !ctx.github_enabled {
        anyhow::bail!("GitHub Releases source is disabled in Settings → Packages & Hooks.");
    }

    let requested_tag = ctx
        .req
        .version
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let repo_slug = ctx.github_repo;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(match requested_tag {
            Some(tag) => format!(
                "[github] Querying release tag {tag} for {repo_slug} via HTTPS API..."
            ),
            None => format!(
                "[github] Querying latest release for {repo_slug} via HTTPS API (with pre-release fallback)..."
            ),
        }))
        .await;

    let release = match requested_tag {
        Some(tag) => altair_pm::fetch_release_by_tag(ctx.http, repo_slug, tag).await,
        None => altair_pm::fetch_latest_release(ctx.http, repo_slug).await,
    };
    let release = match release {
        Ok(rel) => rel,
        Err(err) => {
            if requested_tag.is_none()
                && let Some(fallback_res) = try_github_fallback_source(
                    &ctx,
                    &format!("GitHub release lookup failed ({err})"),
                )
                .await
            {
                return fallback_res;
            }
            return Err(err);
        }
    };

    let candidates = altair_pm::list_compatible_windows_assets_with_hints(
        &release,
        ctx.req.arch,
        ctx.req.prefer_portable,
        ctx.github_asset_hints,
    );
    if candidates.is_empty() {
        let msg = format!(
            "GitHub release {} for {repo_slug} has no compatible Windows (.msi / .msix / .exe / .zip) asset.",
            release.tag_name
        );
        if let Some(fallback_res) = try_github_fallback_source(&ctx, &msg).await {
            return fallback_res;
        }
        anyhow::bail!(msg);
    }

    let dest_dir = ctx
        .stage_dir
        .join(ctx.package_id.replace(['/', '\\', ':'], "_"));
    let mut downloaded_asset = None;
    let mut last_download_err = None;
    for (idx, asset) in candidates.iter().enumerate() {
        let kind = altair_pm::classify_github_asset(&asset.name);
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[github] Selected asset{}: {} [{}] ({:.1} MB)",
                if idx > 0 { " (fallback)" } else { "" },
                asset.name,
                kind.display_label(),
                asset.size as f64 / (1024.0 * 1024.0)
            )))
            .await;
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::Status(format!(
                "Downloading {}...",
                asset.name
            )))
            .await;

        let expected_sha = if ctx.req.skip_hash_check {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(
                    "[github] SHA-256 checksum verification skipped by package option.".to_string(),
                ))
                .await;
            None
        } else {
            let sha = altair_pm::resolve_release_asset_sha256(ctx.http, &release, asset).await;
            if let Some((ref hex_digest, ref sum_src)) = sha {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(format!(
                        "[github] Found SHA-256 ({sum_src}): {}…",
                        &hex_digest[..12.min(hex_digest.len())]
                    )))
                    .await;
            } else {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(
                        "[github] Info: no companion SHA-256 checksum asset published in this release."
                            .to_string(),
                    ))
                    .await;
            }
            sha
        };

        match altair_pm::download_github_release_asset_with_progress(
            ctx.http,
            asset,
            &dest_dir,
            expected_sha.as_ref().map(|(h, _)| h.as_str()),
            Some(ctx.prog_tx),
        )
        .await
        {
            Ok(path) => {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(format!(
                        "[github] Verified download saved to {}",
                        path.display()
                    )))
                    .await;
                downloaded_asset = Some(((*asset).clone(), kind, path));
                break;
            }
            Err(err) => {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(format!(
                        "[github] Download/verification failed for {}: {err}",
                        asset.name
                    )))
                    .await;
                last_download_err = Some(err);
            }
        }
    }

    let Some((_, asset_kind, downloaded_path)) = downloaded_asset else {
        let reason = last_download_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "All compatible release asset downloads failed.".to_string());
        if let Some(fallback_res) = try_github_fallback_source(&ctx, &reason).await {
            return fallback_res;
        }
        anyhow::bail!(reason);
    };

    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Status("Installing GitHub release...".into()))
        .await;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::Progress {
            percent: 82.0,
            speed_mbps: None,
        })
        .await;

    let install_res =
        run_github_downloaded_installer(&ctx, &release.tag_name, asset_kind, &downloaded_path)
            .await;
    if let Err(err) = install_res {
        if let Some(fallback_res) =
            try_github_fallback_source(&ctx, &format!("GitHub installer failed ({err})")).await
        {
            return fallback_res;
        }
        return Err(err);
    }
    Ok(())
}

async fn install_github_portable_dir(
    ctx: &GitHubOpContext<'_>,
    release_tag: &str,
    install_dir: &std::path::Path,
) -> anyhow::Result<()> {
    let exe_path =
        altair_pm::find_primary_portable_exe(install_dir, ctx.app_name).ok_or_else(|| {
            anyhow::anyhow!(
                "Portable package extracted to {}, but no runnable .exe was found inside.",
                install_dir.display()
            )
        })?;
    let shortcut_path = if !ctx.skip_start_menu_shortcuts {
        let name_owned = ctx.app_name.to_string();
        let exe_owned = exe_path.clone();
        tokio::task::spawn_blocking(move || {
            altair_pm::create_start_menu_shortcut(&name_owned, &exe_owned)
        })
        .await
        .unwrap_or(None)
    } else {
        None
    };
    let receipt = altair_pm::PortableAppReceipt {
        slug: ctx
            .app_slug
            .map(str::to_string)
            .unwrap_or_else(|| altair_pm::sanitize_portable_folder_name(ctx.package_id)),
        name: ctx.app_name.to_string(),
        publisher: if ctx.publisher.is_empty() {
            ctx.github_repo
                .split('/')
                .next()
                .unwrap_or("GitHub")
                .to_string()
        } else {
            ctx.publisher.to_string()
        },
        version: release_tag.trim_start_matches(['v', 'V']).to_string(),
        github_repo: ctx.github_repo.to_string(),
        exe_path: exe_path.to_string_lossy().to_string(),
        shortcut_path: shortcut_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        install_dir: install_dir.to_string_lossy().to_string(),
        installed_at: Utc::now().to_rfc3339(),
    };
    let _ = altair_pm::write_portable_receipt(&receipt)?;
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[github] Registered portable app ({}) → {}{}",
            receipt.version,
            exe_path.display(),
            shortcut_path
                .as_ref()
                .map(|p| format!(" (Start Menu shortcut: {})", p.display()))
                .unwrap_or_default()
        )))
        .await;
    Ok(())
}

async fn run_exe_with_optional_elevation(
    program: &std::path::Path,
    args: &[String],
    interactive: bool,
    force_elevate: bool,
    prog_tx: &mpsc::Sender<ProgressEvent>,
) -> anyhow::Result<i32> {
    if force_elevate {
        return altair_pm::run_elevated_executable(program, args, interactive).await;
    }

    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(err)
            if matches!(err.raw_os_error(), Some(740 | 5 | 1625))
                && !altair_pm::is_running_elevated() =>
        {
            let _ = prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] Installer requested Administrator privileges (spawn error: {err}); prompting UAC elevation..."
                )))
                .await;
            return altair_pm::run_elevated_executable(program, args, interactive).await;
        }
        Err(err) => return Err(err.into()),
    };
    let _job = altair_pm::ChildJobGuard::attach(&child);
    let status = child.wait().await?;
    drop(_job);
    let code = status.code().unwrap_or(-1);
    // Win32 740 = ERROR_ELEVATION_REQUIRED, 5 = access denied, 1625 = MSI policy block.
    if matches!(code, 740 | 5 | 1625) && !altair_pm::is_running_elevated() {
        let _ = prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[github] Installer requested Administrator privileges (exit {code}); prompting UAC elevation..."
            )))
            .await;
        return altair_pm::run_elevated_executable(program, args, interactive).await;
    }
    Ok(code)
}

async fn run_github_downloaded_installer(
    ctx: &GitHubOpContext<'_>,
    release_tag: &str,
    asset_kind: altair_pm::GitHubAssetKind,
    path: &std::path::Path,
) -> anyhow::Result<()> {
    let custom_location = ctx
        .req
        .custom_location
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let custom_args = ctx
        .req
        .custom_args
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let canonical_portable_dir = || {
        if let Some(loc) = custom_location {
            std::path::PathBuf::from(loc)
        } else if ctx.kind == QueueTaskKind::Update
            && ctx.preserve_custom_location_on_update
            && let Some(existing_loc) = ctx
                .inst_install_loc
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            std::path::PathBuf::from(existing_loc)
        } else {
            let folder =
                altair_pm::sanitize_portable_folder_name(ctx.app_slug.unwrap_or(ctx.app_name));
            ctx.portable_root_override
                .map(std::path::Path::to_path_buf)
                .unwrap_or_else(altair_pm::default_portable_root)
                .join(folder)
        }
    };

    match asset_kind {
        altair_pm::GitHubAssetKind::PortableZip => {
            let extract_dir = canonical_portable_dir();
            let folder_label =
                altair_pm::sanitize_portable_folder_name(ctx.app_slug.unwrap_or(ctx.app_name));
            let is_existing = extract_dir.is_dir();
            if is_existing && ctx.kind == QueueTaskKind::Update {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(format!(
                        "[github] Updating portable app in-place at {} (no duplicate copy created).",
                        extract_dir.display()
                    )))
                    .await;
                run_pre_update_portable_backup(ctx, &extract_dir, &folder_label).await;
            }
            let path_owned = path.to_path_buf();
            let extract_owned = extract_dir.clone();
            let pats_owned = if is_existing {
                ctx.preserve_patterns.to_vec()
            } else {
                Vec::new()
            };
            let report = tokio::task::spawn_blocking(move || {
                altair_pm::extract_github_portable_zip_preserving(
                    &path_owned,
                    &extract_owned,
                    &pats_owned,
                )
            })
            .await??;
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(if report.preserved_files > 0 {
                    format!(
                        "[github] Extracted {} portable file(s) to {} (preserved {} existing user data/config file(s)).",
                        report.extracted_files,
                        extract_dir.display(),
                        report.preserved_files
                    )
                } else {
                    format!(
                        "[github] Extracted {} portable file(s) to {}",
                        report.extracted_files,
                        extract_dir.display()
                    )
                }))
                .await;
            return install_github_portable_dir(ctx, release_tag, &extract_dir).await;
        }
        altair_pm::GitHubAssetKind::Msix => {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(
                    "[github] Installing MSIX/AppX package via PowerShell Add-AppxPackage..."
                        .to_string(),
                ))
                .await;
            let ps_exe = altair_pm::resolve_powershell_exe(false);
            let mut cmd = tokio::process::Command::new(&ps_exe);
            cmd.env("ALTAIR_APPX_PATH", path);
            cmd.kill_on_drop(true);
            cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Add-AppxPackage -LiteralPath $env:ALTAIR_APPX_PATH",
            ]);
            #[cfg(windows)]
            {
                cmd.creation_flags(0x0800_0000);
            }
            let status = cmd.status().await?;
            let code = status.code().unwrap_or(-1);
            if status.success() {
                return Ok(());
            }
            anyhow::bail!("Add-AppxPackage exited with code {code}");
        }
        altair_pm::GitHubAssetKind::Msi => {
            let mut args = vec![
                "/i".to_string(),
                path.to_string_lossy().to_string(),
                if ctx.req.interactive {
                    "/passive".to_string()
                } else {
                    "/qn".to_string()
                },
                "/norestart".to_string(),
            ];
            if ctx.req.scope == altair_core::InstallScope::Machine {
                args.push("ALLUSERS=1".to_string());
            }
            if let Some(loc) = custom_location {
                let clean_loc = loc.trim().trim_matches('"');
                if clean_loc.contains(' ') {
                    args.push(format!("INSTALLDIR=\"{clean_loc}\""));
                } else {
                    args.push(format!("INSTALLDIR={clean_loc}"));
                }
            }
            if let Some(extra) = custom_args {
                args.extend(altair_pm::split_cli_args_safe(extra));
            }
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[github] Running msiexec.exe with {}...",
                    args.get(2).map(String::as_str).unwrap_or("/qn")
                )))
                .await;
            let code = run_exe_with_optional_elevation(
                std::path::Path::new("msiexec.exe"),
                &args,
                ctx.req.interactive,
                ctx.elevate,
                ctx.prog_tx,
            )
            .await?;
            if matches!(code, 0 | 3010) {
                return Ok(());
            }
            anyhow::bail!("GitHub MSI installer exited with code {code}");
        }
        altair_pm::GitHubAssetKind::InstallerExe | altair_pm::GitHubAssetKind::PortableExe => {}
    }

    let path_owned = path.to_path_buf();
    let flavor =
        tokio::task::spawn_blocking(move || altair_pm::detect_exe_installer_flavor(&path_owned))
            .await
            .unwrap_or(altair_pm::ExeInstallerFlavor::Unknown);
    let _ = ctx
        .prog_tx
        .send(ProgressEvent::LogLine(format!(
            "[github] Detected executable profile: {}",
            flavor.display_label()
        )))
        .await;

    if flavor == altair_pm::ExeInstallerFlavor::PortableStandalone
        || (asset_kind == altair_pm::GitHubAssetKind::PortableExe
            && flavor == altair_pm::ExeInstallerFlavor::Unknown
            && ctx.req.prefer_portable)
    {
        let install_dir = canonical_portable_dir();
        if install_dir.is_dir() && ctx.kind == QueueTaskKind::Update {
            let app_f =
                altair_pm::sanitize_portable_folder_name(ctx.app_slug.unwrap_or(ctx.app_name));
            run_pre_update_portable_backup(ctx, &install_dir, &app_f).await;
        }
        std::fs::create_dir_all(&install_dir)?;
        let exe_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("app.exe");
        let target_exe = install_dir.join(exe_name);
        std::fs::copy(path, &target_exe)?;
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[github] Installed standalone portable binary to {}",
                target_exe.display()
            )))
            .await;
        return install_github_portable_dir(ctx, release_tag, &install_dir).await;
    }

    let candidates = altair_pm::build_exe_installer_arg_candidates(
        flavor,
        ctx.req.interactive,
        ctx.req.scope,
        custom_location,
        custom_args,
    );
    let mut last_code = -1;
    for (idx, args) in candidates.iter().enumerate() {
        if idx > 0 {
            let app_name = ctx.app_name.to_string();
            let pkg_id = ctx.package_id.to_string();
            let landed =
                tokio::task::spawn_blocking(move || detect_registry_landing(&app_name, &pkg_id))
                    .await
                    .unwrap_or(false);
            if landed {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(
                        "[github] App appeared in Windows Registry after initial run; skipping fallback installer retry."
                            .to_string(),
                    ))
                    .await;
                return Ok(());
            }
        }
        let preview = if args.is_empty() {
            "(interactive GUI)".to_string()
        } else {
            args.join(" ")
        };
        let _ = ctx
            .prog_tx
            .send(ProgressEvent::LogLine(format!(
                "[github] Launching {}{} [{}]",
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("installer.exe"),
                if idx > 0 {
                    " (retry with fallback flags)"
                } else {
                    ""
                },
                preview
            )))
            .await;

        let code = run_exe_with_optional_elevation(
            path,
            args,
            ctx.req.interactive || args.is_empty(),
            ctx.elevate,
            ctx.prog_tx,
        )
        .await?;
        last_code = code;
        if matches!(code, 0 | 3010) {
            if code == 3010 {
                let _ = ctx
                    .prog_tx
                    .send(ProgressEvent::LogLine(
                        "[github] Installer completed cleanly (exit 3010: restart recommended)."
                            .to_string(),
                    ))
                    .await;
            }
            return Ok(());
        }
    }

    anyhow::bail!("GitHub release installer exited with code {last_code}")
}

fn detect_registry_landing(app_name: &str, pkg_id: &str) -> bool {
    let target_name = altair_pm::normalize_app_name(app_name);
    if target_name.len() < 3 {
        return false;
    }
    let repo_tail = pkg_id
        .split(['/', '.'])
        .next_back()
        .map(altair_pm::normalize_app_name)
        .unwrap_or_default();
    altair_pm::scan_registry_installed_apps()
        .into_iter()
        .any(|entry| {
            let norm = altair_pm::normalize_app_name(&entry.name);
            norm == target_name
                || (!repo_tail.is_empty() && repo_tail.len() >= 3 && norm == repo_tail)
        })
}

async fn run_pre_update_portable_backup(
    ctx: &GitHubOpContext<'_>,
    install_dir: &std::path::Path,
    app_folder: &str,
) {
    if ctx.portable_backup_mode == altair_core::PortableUpdateBackupMode::Off
        || !install_dir.is_dir()
    {
        return;
    }
    let dir_bkp = install_dir.to_path_buf();
    let bkp_root = ctx.backup_root_dir.to_path_buf();
    let app_f = app_folder.to_string();
    let mode = ctx.portable_backup_mode;
    let pats = ctx.preserve_patterns.to_vec();
    let policy = altair_pm::BackupPolicy::with_retention(ctx.backup_retention_count);
    match tokio::task::spawn_blocking(move || {
        altair_pm::backup_portable_dir_with_report(
            &dir_bkp, &bkp_root, &app_f, None, mode, &pats, policy,
        )
    })
    .await
    {
        Ok(Ok(Some(report))) => {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[backup] {}",
                    report.status_summary(mode)
                )))
                .await;
            if !report.complete || report.truncated {
                for w in report.warnings.iter().take(5) {
                    let _ = ctx
                        .prog_tx
                        .send(ProgressEvent::LogLine(format!("[backup]   warning: {w}")))
                        .await;
                }
            }
        }
        Ok(Ok(None)) => {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[backup] Pre-update snapshot ({}) found no matching user data files to copy.",
                    mode.display_label()
                )))
                .await;
        }
        Ok(Err(err)) => {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[backup] Warning: pre-update safety snapshot failed ({err}); continuing in-place update with preservation rules."
                )))
                .await;
        }
        Err(join_err) => {
            let _ = ctx
                .prog_tx
                .send(ProgressEvent::LogLine(format!(
                    "[backup] Warning: pre-update backup task aborted ({join_err})."
                )))
                .await;
        }
    }
}
