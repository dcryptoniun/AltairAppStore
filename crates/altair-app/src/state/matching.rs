use super::types::*;
use altair_core::{
    AltairSettings, AppMedia, BadgeKind, CatalogApp, InstallScope, InstalledApp, PackageSourceKind,
    PackageSources, QueueAutoClearScope, QueueTask, QueueTaskKind, QueueTaskStatus,
};
use altair_pm::WingetSearchHit;
use chrono::{DateTime, Utc};

/// Checks whether a `CatalogApp` matches a search query (handling spaceless & WinGet ID forms).
pub fn catalog_app_matches_query(app: &CatalogApp, query: &str) -> bool {
    let q_lower = query.trim().to_ascii_lowercase();
    if q_lower.is_empty() {
        return true;
    }
    let q_compact: String = q_lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let name_lower = app.name.to_ascii_lowercase();
    let name_compact: String = name_lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let id_lower = app
        .sources
        .winget
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();

    name_lower.contains(&q_lower)
        || (!q_compact.is_empty() && name_compact.contains(&q_compact))
        || app.slug.to_ascii_lowercase().contains(&q_lower)
        || app.publisher.to_ascii_lowercase().contains(&q_lower)
        || id_lower.contains(&q_lower)
        || app
            .tags
            .iter()
            .any(|t| t.to_ascii_lowercase().contains(&q_lower))
}

/// Deterministic detail slug for non-curated installed applications.
pub fn installed_synthetic_slug(inst: &InstalledApp) -> String {
    let raw_key = inst.effective_package_id();
    let sanitized: String = raw_key
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("inst-{}", sanitized.trim_matches('-'))
}

/// Converts an installed system/package-manager record into a rich `CatalogApp` for App Detail.
pub fn installed_app_to_catalog_app(inst: &InstalledApp) -> CatalogApp {
    let raw_key = inst.effective_package_id();
    let slug = inst
        .catalog_slug
        .clone()
        .unwrap_or_else(|| installed_synthetic_slug(inst));

    let scope_desc = match inst.install_scope {
        Some(InstallScope::Machine) => "All Users (HKLM / Machine)",
        Some(InstallScope::User) => "Per-User (HKCU / User Profile)",
        None => "Unknown Scope",
    };
    let mut details = vec![
        format!("Source: {}", inst.source.display_name()),
        format!("Package ID: {raw_key}"),
        format!("Install Scope: {scope_desc}"),
    ];
    if !inst.installed_version.is_empty() {
        details.push(format!("Installed Version: v{}", inst.installed_version));
    }
    if let Some(avail) = &inst.available_version {
        details.push(format!("Available Update: v{avail}"));
    }
    if let Some(loc) = &inst.install_location {
        details.push(format!("Install Folder: {loc}"));
    }
    if let Some(kb) = inst.estimated_size_kb {
        details.push(format!("Estimated Footprint: {:.1} MB", kb as f64 / 1024.0));
    }

    let winget = inst
        .winget_id
        .clone()
        .or_else(|| (inst.source == PackageSourceKind::Winget).then(|| inst.id.clone()));
    let scoop = (inst.source == PackageSourceKind::Scoop).then(|| inst.id.clone());
    let choco = (inst.source == PackageSourceKind::Chocolatey).then(|| inst.id.clone());
    let mut badges = Vec::new();
    if inst.source != PackageSourceKind::Unknown {
        badges.push(BadgeKind::Verified);
    }
    if inst.install_scope == Some(InstallScope::User)
        || matches!(
            inst.source,
            PackageSourceKind::Scoop
                | PackageSourceKind::MsStore
                | PackageSourceKind::Pipx
                | PackageSourceKind::UvTool
                | PackageSourceKind::DotNet
                | PackageSourceKind::Cargo
                | PackageSourceKind::PowerShellGallery
                | PackageSourceKind::Bun
                | PackageSourceKind::Pip
                | PackageSourceKind::Vcpkg
        )
    {
        badges.push(BadgeKind::NoAdminRequired);
    }
    if inst.is_self_updating {
        badges.push(BadgeKind::SelfUpdating);
    }

    CatalogApp {
        slug,
        name: inst.name.clone(),
        publisher: if inst.publisher.is_empty() {
            "Installed Application".to_string()
        } else {
            inst.publisher.clone()
        },
        summary: format!(
            "Installed locally via {} ({scope_desc}).",
            inst.source.display_name()
        ),
        description: details.join(" • "),
        categories: vec![if inst.source.is_dev_tool() {
            "developer".to_string()
        } else {
            "utilities".to_string()
        }],
        tags: vec![inst.source.display_name().to_ascii_lowercase()],
        badges,
        license: String::new(),
        homepage: String::new(),
        repository: None,
        version: inst
            .available_version
            .clone()
            .unwrap_or_else(|| inst.installed_version.clone()),
        size_mb: inst.estimated_size_kb.map(|kb| kb as f32 / 1024.0),
        installer_type: if inst.is_msi() {
            "msi".to_string()
        } else {
            String::new()
        },
        self_updating: inst.is_self_updating,
        no_admin_required: inst.install_scope == Some(InstallScope::User),
        sources: PackageSources {
            winget,
            scoop,
            choco,
            github_repo: (inst.source == PackageSourceKind::GitHub
                && !inst.id.starts_with("arp::")
                && inst.id.contains('/'))
            .then(|| inst.id.clone())
            .or_else(|| {
                inst.is_altair_app()
                    .then(|| altair_pm::ALTAIR_GITHUB_REPO.to_string())
            }),
            portable_available: inst.source == PackageSourceKind::Scoop,
            ..Default::default()
        },
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: 50,
        updated_at: inst.install_date.clone(),
    }
}

/// Converts a live GitHub repository search hit into a browsable & installable `CatalogApp`.
pub fn github_hit_to_catalog_app(hit: altair_pm::GitHubRepoSearchHit) -> CatalogApp {
    let slug_clean: String = hit
        .full_name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let slug = format!("gh-{}", slug_clean.trim_matches('-'));
    let summary = if hit.description.trim().is_empty() {
        format!("GitHub repository {} ({} ★)", hit.full_name, hit.stars)
    } else {
        hit.description.clone()
    };
    let mut tags = vec!["github".to_string()];
    tags.extend(hit.topics.into_iter().take(6));
    let mut badges = vec![BadgeKind::Foss];
    if hit.stars >= 500 {
        badges.push(BadgeKind::Verified);
    }
    CatalogApp {
        slug,
        name: hit.name,
        publisher: hit.owner,
        summary,
        description: format!(
            "Live GitHub repository discovery: {} ({} stars). Inspect the What's New or Sources tab to check releases & download verified Windows assets (HTTPS API — no git.exe required).",
            hit.full_name, hit.stars
        ),
        categories: vec!["utilities".to_string()],
        tags,
        badges,
        license: hit.license_spdx.unwrap_or_default(),
        homepage: hit.homepage.unwrap_or_else(|| hit.html_url.clone()),
        repository: Some(hit.html_url),
        version: String::new(),
        size_mb: None,
        installer_type: "GitHub Release".to_string(),
        self_updating: false,
        no_admin_required: false,
        sources: PackageSources {
            winget: None,
            scoop: None,
            choco: None,
            github_repo: Some(hit.full_name),
            portable_available: true,
            ..Default::default()
        },
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: hit.stars.min(100_000),
        updated_at: None,
    }
}

/// Maps a live `winget search` row into a browsable & installable `CatalogApp`.
pub fn winget_hit_to_catalog_app(hit: WingetSearchHit) -> CatalogApp {
    let slug = format!(
        "wg-{}",
        hit.id.to_ascii_lowercase().replace(['.', '/', ' '], "-")
    );
    let publisher = hit
        .id
        .split('.')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("WinGet Community")
        .to_string();
    let summary = if hit.match_hint.is_empty() {
        format!("WinGet package {} ({})", hit.id, hit.source)
    } else {
        format!("WinGet package {} ({})", hit.id, hit.match_hint)
    };
    let mut tags = vec!["winget".to_string()];
    if !hit.match_hint.is_empty() {
        tags.push(hit.match_hint.clone());
    }

    CatalogApp {
        slug,
        name: if hit.name.is_empty() {
            hit.id.clone()
        } else {
            hit.name
        },
        publisher,
        summary,
        description: format!(
            "Live WinGet repository package `{}` (Source: {}). Discovered via `winget search`.",
            hit.id, hit.source
        ),
        categories: vec!["utilities".to_string()],
        tags,
        badges: Vec::new(),
        license: String::new(),
        homepage: String::new(),
        repository: None,
        version: hit.version,
        size_mb: None,
        installer_type: String::new(),
        self_updating: false,
        no_admin_required: false,
        sources: PackageSources {
            winget: Some(hit.id),
            scoop: None,
            choco: None,
            github_repo: None,
            portable_available: false,
            ..Default::default()
        },
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: 10,
        updated_at: None,
    }
}

/// Maps a live npm registry hit into a browsable & installable `CatalogApp`.
pub fn npm_hit_to_catalog_app(hit: altair_pm::NpmPackageHit) -> CatalogApp {
    let clean_slug: String = hit
        .name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    CatalogApp {
        slug: format!("npm-{}", clean_slug.trim_matches('-')),
        name: hit.name.clone(),
        publisher: hit.publisher,
        summary: if hit.description.trim().is_empty() {
            format!("Global npm CLI package `{}`", hit.name)
        } else {
            hit.description
        },
        description: format!(
            "Live npm registry package `{}` (v{}). Installed globally via `npm install -g {}` without touching local node_modules.",
            hit.name, hit.version, hit.name
        ),
        categories: vec!["developer".to_string()],
        tags: vec!["npm".to_string(), hit.name],
        badges: vec![BadgeKind::NoAdminRequired],
        license: String::new(),
        homepage: hit.homepage.unwrap_or_default(),
        repository: None,
        version: hit.version,
        size_mb: None,
        installer_type: "npm global".to_string(),
        self_updating: false,
        no_admin_required: true,
        sources: PackageSources::default(),
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: 20,
        updated_at: None,
    }
}

/// Maps a live NuGet `.NET Tool` hit into a browsable & installable `CatalogApp`.
pub fn dotnet_hit_to_catalog_app(hit: altair_pm::DotNetToolHit) -> CatalogApp {
    let clean_slug: String = hit
        .id
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    CatalogApp {
        slug: format!("dotnet-{}", clean_slug.trim_matches('-')),
        name: hit.id.clone(),
        publisher: hit.authors,
        summary: if hit.description.trim().is_empty() {
            format!(".NET global tool `{}`", hit.id)
        } else {
            hit.description
        },
        description: format!(
            "Live NuGet .NET global tool `{}` (v{}). Installed globally via `dotnet tool install --global {}`.",
            hit.id, hit.version, hit.id
        ),
        categories: vec!["developer".to_string()],
        tags: vec!["dotnet".to_string(), hit.id],
        badges: vec![BadgeKind::NoAdminRequired],
        license: String::new(),
        homepage: hit.project_url.unwrap_or_default(),
        repository: None,
        version: hit.version,
        size_mb: None,
        installer_type: ".NET Tool".to_string(),
        self_updating: false,
        no_admin_required: true,
        sources: PackageSources::default(),
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: 20,
        updated_at: None,
    }
}

struct SynthesizedToolSpec<'a> {
    slug_prefix: &'a str,
    name: String,
    publisher: String,
    description: String,
    homepage: Option<String>,
    version: String,
    installer_type: &'a str,
    source_tag: &'a str,
    summary_fallback: String,
    long_desc: String,
}

fn synthesized_tool_catalog_app(spec: SynthesizedToolSpec<'_>) -> CatalogApp {
    let clean_slug: String = spec
        .name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    CatalogApp {
        slug: format!("{}-{}", spec.slug_prefix, clean_slug.trim_matches('-')),
        name: spec.name.clone(),
        publisher: spec.publisher,
        summary: if spec.description.trim().is_empty() {
            spec.summary_fallback
        } else {
            spec.description
        },
        description: spec.long_desc,
        categories: vec!["developer".to_string()],
        tags: vec![spec.source_tag.to_string(), spec.name],
        badges: vec![BadgeKind::NoAdminRequired],
        license: String::new(),
        homepage: spec.homepage.unwrap_or_default(),
        repository: None,
        version: spec.version,
        size_mb: None,
        installer_type: spec.installer_type.to_string(),
        self_updating: false,
        no_admin_required: true,
        sources: PackageSources::default(),
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: 20,
        updated_at: None,
    }
}

/// Maps a live Microsoft Store (`winget --source msstore`) hit into a browsable `CatalogApp`.
pub fn msstore_hit_to_catalog_app(hit: altair_pm::WingetSearchHit) -> CatalogApp {
    let clean_slug: String = hit
        .id
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let sources = PackageSources {
        winget: Some(hit.id.clone()),
        ..PackageSources::default()
    };
    CatalogApp {
        slug: format!("msstore-{}", clean_slug.trim_matches('-')),
        name: hit.name,
        publisher: "Microsoft Store".to_string(),
        summary: format!(
            "Microsoft Store app `{}` (via WinGet `msstore` source).",
            hit.id
        ),
        description: format!(
            "Live Microsoft Store listing `{}` discovered via `winget search --source msstore`.",
            hit.id
        ),
        categories: vec!["utilities".to_string()],
        tags: vec!["msstore".to_string(), hit.id],
        badges: vec![BadgeKind::NoAdminRequired],
        license: String::new(),
        homepage: String::new(),
        repository: None,
        version: hit.version,
        size_mb: None,
        installer_type: "MSIX / Store".to_string(),
        self_updating: false,
        no_admin_required: true,
        sources,
        media: AppMedia::default(),
        is_curated: false,
        popularity_score: 18,
        updated_at: None,
    }
}

/// Maps a live crates.io search hit into a browsable & installable Cargo `CatalogApp`.
pub fn cargo_hit_to_catalog_app(hit: altair_pm::CargoCrateHit) -> CatalogApp {
    synthesized_tool_catalog_app(SynthesizedToolSpec {
        slug_prefix: "cargo",
        name: hit.id.clone(),
        publisher: "crates.io".to_string(),
        description: hit.description,
        homepage: hit.homepage,
        version: hit.version.clone(),
        installer_type: "Cargo binary",
        source_tag: "cargo",
        summary_fallback: format!("Rust Cargo binary crate `{}`", hit.id),
        long_desc: format!(
            "Live crates.io package `{}` (v{}). Installed globally via `cargo install {} --locked`.",
            hit.id, hit.version, hit.id
        ),
    })
}

/// Maps a live PowerShell Gallery search hit into a browsable & installable `CatalogApp`.
pub fn psgallery_hit_to_catalog_app(hit: altair_pm::PsGalleryModuleHit) -> CatalogApp {
    synthesized_tool_catalog_app(SynthesizedToolSpec {
        slug_prefix: "psgallery",
        name: hit.id.clone(),
        publisher: hit.author,
        description: hit.description,
        homepage: None,
        version: hit.version.clone(),
        installer_type: "PowerShell Module",
        source_tag: "psgallery",
        summary_fallback: format!("PowerShell Gallery module `{}`", hit.id),
        long_desc: format!(
            "Live PowerShell Gallery module `{}` (v{}). Installed in CurrentUser scope.",
            hit.id, hit.version
        ),
    })
}

/// Maps a live npm registry hit into a browsable & installable global Bun `CatalogApp`.
pub fn bun_hit_to_catalog_app(hit: altair_pm::NpmPackageHit) -> CatalogApp {
    synthesized_tool_catalog_app(SynthesizedToolSpec {
        slug_prefix: "bun",
        name: hit.name.clone(),
        publisher: hit.publisher,
        description: hit.description,
        homepage: hit.homepage,
        version: hit.version.clone(),
        installer_type: "Bun global",
        source_tag: "bun",
        summary_fallback: format!("Global Bun package `{}`", hit.name),
        long_desc: format!(
            "Live npm registry package `{}` (v{}). Installed globally via `bun add -g {}`.",
            hit.name, hit.version, hit.name
        ),
    })
}

/// Maps a live vcpkg port search hit into a browsable & installable `CatalogApp`.
pub fn vcpkg_hit_to_catalog_app(hit: altair_pm::VcpkgPortHit) -> CatalogApp {
    synthesized_tool_catalog_app(SynthesizedToolSpec {
        slug_prefix: "vcpkg",
        name: hit.id.clone(),
        publisher: "vcpkg".to_string(),
        description: hit.description,
        homepage: None,
        version: hit.version.clone(),
        installer_type: "vcpkg port",
        source_tag: "vcpkg",
        summary_fallback: format!("C/C++ vcpkg port `{}`", hit.id),
        long_desc: format!(
            "Classic-mode vcpkg library port `{}` (v{}). Installed via `vcpkg install {}`.",
            hit.id, hit.version, hit.id
        ),
    })
}

/// Extracts `(PackageSourceKind, package_id)` for synthesized live provider/dev-tool Browse items.
pub fn dev_tool_source_and_id(app: &CatalogApp) -> Option<(PackageSourceKind, &str)> {
    if app.slug.starts_with("msstore-") {
        Some((
            PackageSourceKind::MsStore,
            app.sources.winget.as_deref().unwrap_or(&app.name),
        ))
    } else if app.slug.starts_with("npm-") {
        Some((PackageSourceKind::Npm, &app.name))
    } else if app.slug.starts_with("dotnet-") {
        Some((PackageSourceKind::DotNet, &app.name))
    } else if app.slug.starts_with("cargo-") {
        Some((PackageSourceKind::Cargo, &app.name))
    } else if app.slug.starts_with("psgallery-") {
        Some((PackageSourceKind::PowerShellGallery, &app.name))
    } else if app.slug.starts_with("bun-") {
        Some((PackageSourceKind::Bun, &app.name))
    } else if app.slug.starts_with("vcpkg-") {
        Some((PackageSourceKind::Vcpkg, &app.name))
    } else if app.slug.starts_with("inst-") {
        if app
            .tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case("msstore") || t.eq_ignore_ascii_case("microsoft store"))
        {
            Some((
                PackageSourceKind::MsStore,
                app.sources.winget.as_deref().unwrap_or(&app.name),
            ))
        } else if app.tags.iter().any(|t| t.eq_ignore_ascii_case("npm")) {
            Some((PackageSourceKind::Npm, &app.name))
        } else if app.tags.iter().any(|t| t.eq_ignore_ascii_case("pipx")) {
            Some((PackageSourceKind::Pipx, &app.name))
        } else if app.tags.iter().any(|t| t.eq_ignore_ascii_case("uv tool")) {
            Some((PackageSourceKind::UvTool, &app.name))
        } else if app
            .tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case(".net tools"))
        {
            Some((PackageSourceKind::DotNet, &app.name))
        } else if app.tags.iter().any(|t| t.eq_ignore_ascii_case("cargo")) {
            Some((PackageSourceKind::Cargo, &app.name))
        } else if app.tags.iter().any(|t| t.eq_ignore_ascii_case("psgallery")) {
            Some((PackageSourceKind::PowerShellGallery, &app.name))
        } else if app.tags.iter().any(|t| t.eq_ignore_ascii_case("bun")) {
            Some((PackageSourceKind::Bun, &app.name))
        } else if app.tags.iter().any(|t| t.eq_ignore_ascii_case("pip")) {
            Some((PackageSourceKind::Pip, &app.name))
        } else if app.tags.iter().any(|t| t.eq_ignore_ascii_case("vcpkg")) {
            Some((PackageSourceKind::Vcpkg, &app.name))
        } else {
            None
        }
    } else {
        None
    }
}

pub(super) fn catalog_app_matches_installed(app: &CatalogApp, inst: &InstalledApp) -> bool {
    if let Some((dev_src, dev_id)) = dev_tool_source_and_id(app) {
        return inst.source == dev_src && inst.id.eq_ignore_ascii_case(dev_id);
    }
    if inst.source.is_dev_tool() {
        return false;
    }
    let wg_lower = app.sources.winget.as_deref().map(str::to_ascii_lowercase);
    let scoop_match = app.sources.scoop.as_deref().is_some_and(|sc| {
        inst.source == PackageSourceKind::Scoop
            && (inst.id.eq_ignore_ascii_case(sc)
                || sc
                    .rsplit('/')
                    .next()
                    .is_some_and(|bare| inst.id.eq_ignore_ascii_case(bare)))
    });
    let choco_match = app.sources.choco.as_deref().is_some_and(|ch| {
        inst.source == PackageSourceKind::Chocolatey && inst.id.eq_ignore_ascii_case(ch)
    });
    let github_match = app.sources.github_repo.as_deref().is_some_and(|gh| {
        inst.source == PackageSourceKind::GitHub && inst.id.eq_ignore_ascii_case(gh)
    });
    let winget_or_store_match = wg_lower.as_deref().is_some_and(|wg| {
        (inst.source != PackageSourceKind::Scoop
            && inst.source != PackageSourceKind::Chocolatey
            && inst.source != PackageSourceKind::GitHub
            && inst
                .winget_id
                .as_deref()
                .is_some_and(|iw| iw.eq_ignore_ascii_case(wg)))
            || (inst.source == PackageSourceKind::MsStore && inst.id.eq_ignore_ascii_case(wg))
    });
    let normalized_name_match = (inst.winget_id.is_none()
        || matches!(
            inst.source,
            PackageSourceKind::MsStore | PackageSourceKind::Unknown
        ))
        && {
            let app_norm = altair_pm::normalize_app_name(&app.name);
            app_norm.len() >= 3 && altair_pm::normalize_app_name(&inst.name) == app_norm
        };
    inst.catalog_slug.as_deref() == Some(app.slug.as_str())
        || winget_or_store_match
        || scoop_match
        || choco_match
        || github_match
        || normalized_name_match
        || inst.id.eq_ignore_ascii_case(&app.slug)
        || installed_synthetic_slug(inst) == app.slug
}

fn same_operation_lane(a: QueueTaskKind, b: QueueTaskKind) -> bool {
    a == b
        || matches!(
            (a, b),
            (
                QueueTaskKind::Install | QueueTaskKind::Adopt,
                QueueTaskKind::Install | QueueTaskKind::Adopt
            )
        )
}

/// Removes prior `Failed` or `Cancelled` tasks for the same package/slug and operation lane
/// when a fresh retry or re-queued operation starts.
pub(super) fn prune_superseded_tasks(
    queue: &mut Vec<QueueTask>,
    app_slug: Option<&str>,
    package_id: &str,
    kind: QueueTaskKind,
) {
    queue.retain(|q| {
        let is_superseded_status = matches!(
            q.status,
            QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
        );
        let same_target = q.package_id.eq_ignore_ascii_case(package_id)
            || app_slug.is_some_and(|slug| q.app_slug.as_deref() == Some(slug));
        !(is_superseded_status && same_target && same_operation_lane(q.kind, kind))
    });
}

/// Removes finished Activity Queue entries older than `max_age_minutes` according to `scope`.
pub fn prune_expired_queue_tasks(
    queue: &mut Vec<QueueTask>,
    max_age_minutes: u32,
    scope: QueueAutoClearScope,
    now_utc: DateTime<Utc>,
) -> usize {
    if max_age_minutes == 0 {
        return 0;
    }
    let max_age = chrono::Duration::minutes(i64::from(max_age_minutes));
    let before = queue.len();
    queue.retain(|q| {
        if q.status.is_active() {
            return true;
        }
        let eligible = match scope {
            QueueAutoClearScope::CompletedOnly => q.status == QueueTaskStatus::Completed,
            QueueAutoClearScope::AllFinished => matches!(
                q.status,
                QueueTaskStatus::Completed | QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
            ),
        };
        if !eligible {
            return true;
        }
        match q.finished_at {
            Some(done_at) => now_utc.signed_duration_since(done_at) < max_age,
            None => true,
        }
    });
    before.saturating_sub(queue.len())
}

/// Formats an active-queue chip summary with the current app name, phase, progress, and multi-line tooltip.
pub fn summarize_active_queue(queue: &[QueueTask]) -> Option<ActivityChipSummary> {
    let active: Vec<&QueueTask> = queue.iter().filter(|t| t.status.is_active()).collect();
    if active.is_empty() {
        return None;
    }
    let primary = active
        .iter()
        .copied()
        .find(|t| {
            matches!(
                t.status,
                QueueTaskStatus::Downloading | QueueTaskStatus::Installing
            )
        })
        .unwrap_or(active[0]);

    let verb = match primary.status {
        QueueTaskStatus::Downloading => "Downloading",
        QueueTaskStatus::Installing => match primary.kind {
            QueueTaskKind::Install | QueueTaskKind::Adopt => "Installing",
            QueueTaskKind::Update => "Updating",
            QueueTaskKind::Uninstall => "Uninstalling",
        },
        QueueTaskStatus::Queued => "Queued",
        _ => "Running",
    };
    let total = active.len();
    let short_name = truncate_chip_name(&primary.app_name, 20);
    let pct_part = if primary.progress >= 1.0 {
        format!(" {:.0}%", primary.progress.clamp(0.0, 100.0))
    } else {
        String::new()
    };

    let label = if total == 1 {
        if primary.status == QueueTaskStatus::Queued {
            format!("Queued: {short_name}")
        } else {
            format!("{verb} {short_name}{pct_part}")
        }
    } else {
        let running = active
            .iter()
            .filter(|t| {
                matches!(
                    t.status,
                    QueueTaskStatus::Downloading | QueueTaskStatus::Installing
                )
            })
            .count()
            .max(1);
        format!("{verb} {short_name} ({running}/{total}{pct_part})")
    };

    let mut tip_lines = vec![format!(
        "Current: {verb} {} ({})",
        primary.app_name,
        primary.source.display_name()
    )];
    if let Some(detail) = primary
        .logs
        .last()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        tip_lines.push(detail.to_string());
    }
    if total > 1 {
        let queued_n = active
            .iter()
            .filter(|t| t.status == QueueTaskStatus::Queued)
            .count();
        tip_lines.push(format!(
            "{total} active queue item(s) total ({queued_n} waiting)"
        ));
    }
    tip_lines.push("Click to open Activity Queue".to_string());

    Some(ActivityChipSummary {
        label,
        tooltip: tip_lines.join("\n"),
        active_count: total,
    })
}

fn truncate_chip_name(name: &str, max_chars: usize) -> String {
    let trimmed = name.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let prefix: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{prefix}…")
}

/// Merges saved per-app overrides from `app.slug` (e.g. `preferred_source`) and `active_pkg_id`.
pub fn saved_options_from_settings(
    settings: &AltairSettings,
    app: &CatalogApp,
    active_pkg_id: &str,
) -> Option<altair_core::PackageInstallOptions> {
    let slug_opts = settings.package_options_for(&app.slug);
    let id_opts = settings.package_options_for(active_pkg_id);
    match (slug_opts, id_opts) {
        (None, None) => None,
        (Some(s), None) => (!s.is_empty()).then(|| s.clone()),
        (None, Some(i)) => (!i.is_empty()).then(|| i.clone()),
        (Some(s), Some(i)) => {
            let mut merged = i.clone();
            if merged.preferred_source.is_none() {
                merged.preferred_source = s.preferred_source;
            }
            (!merged.is_empty()).then_some(merged)
        }
    }
}

fn settings_source_enabled(settings: &AltairSettings, kind: PackageSourceKind) -> bool {
    settings.is_source_enabled(kind)
}

/// Resolves the active `(PackageSourceKind, package_id)` for installing `app` under `settings`.
pub fn resolve_install_source_with_settings(
    settings: &AltairSettings,
    app: &CatalogApp,
    prefer_scoop: bool,
) -> Option<(PackageSourceKind, String)> {
    if let Some((dev_src, dev_id)) = dev_tool_source_and_id(app) {
        return Some((dev_src, dev_id.to_string()));
    }
    if (prefer_scoop || settings.prefer_portable_scoop)
        && settings.enable_scoop
        && let Some(scoop_id) = &app.sources.scoop
    {
        return Some((PackageSourceKind::Scoop, scoop_id.clone()));
    }

    let preferred_override = settings
        .package_options_for(&app.slug)
        .and_then(|o| o.preferred_source)
        .or_else(|| {
            app.sources
                .preferred(&settings.source_priority)
                .and_then(|(_, id)| settings.package_options_for(id))
                .and_then(|o| o.preferred_source)
        });

    if let Some(src) = preferred_override
        && settings_source_enabled(settings, src)
        && let Some(id) = app.sources.id_for(src)
    {
        return Some((src, id.to_string()));
    }

    for &kind in &settings.source_priority {
        if settings_source_enabled(settings, kind)
            && let Some(id) = app.sources.id_for(kind)
        {
            return Some((kind, id.to_string()));
        }
    }
    for kind in [
        PackageSourceKind::Winget,
        PackageSourceKind::Scoop,
        PackageSourceKind::GitHub,
        PackageSourceKind::Chocolatey,
    ] {
        if settings_source_enabled(settings, kind)
            && let Some(id) = app.sources.id_for(kind)
        {
            return Some((kind, id.to_string()));
        }
    }
    app.sources
        .preferred(&settings.source_priority)
        .map(|(k, id)| (k, id.to_string()))
}

/// Returns the next enabled alternate `(PackageSourceKind, package_id)` if `failed_source` fails.
pub fn fallback_install_source_with_settings(
    settings: &AltairSettings,
    app: &CatalogApp,
    failed_source: PackageSourceKind,
) -> Option<(PackageSourceKind, String)> {
    for &kind in &settings.source_priority {
        if kind != failed_source
            && settings_source_enabled(settings, kind)
            && let Some(id) = app.sources.id_for(kind)
        {
            return Some((kind, id.to_string()));
        }
    }
    for kind in [
        PackageSourceKind::Winget,
        PackageSourceKind::Scoop,
        PackageSourceKind::GitHub,
        PackageSourceKind::Chocolatey,
    ] {
        if kind != failed_source
            && settings_source_enabled(settings, kind)
            && let Some(id) = app.sources.id_for(kind)
        {
            return Some((kind, id.to_string()));
        }
    }
    None
}

/// Immediately updates `installed` entries for a completed queue item prior to full PM re-scan.
pub fn apply_completed_update_to_installed(
    installed: &mut [InstalledApp],
    package_id: &str,
    kind: QueueTaskKind,
) {
    for inst in installed {
        let matches = inst.effective_package_id().eq_ignore_ascii_case(package_id)
            || inst.id.eq_ignore_ascii_case(package_id);
        if matches {
            if kind == QueueTaskKind::Update
                && let Some(new_ver) = inst.available_version.take()
            {
                inst.installed_version = new_ver;
            } else {
                inst.available_version = None;
            }
            inst.update_source = None;
        }
    }
}

/// Scrubs Windows profile usernames, embedded URL credentials, and common secret flags from diagnostic reports.
pub fn redact_diagnostic_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        // Redact `Users\<username>` / `Users/<username>` segments cleanly.
        let remaining: String = chars[i..].iter().take(6).collect();
        if remaining.eq_ignore_ascii_case("users\\") || remaining.eq_ignore_ascii_case("users/") {
            let sep = chars[i + 5];
            out.push_str(&remaining);
            i += 6;
            while i < chars.len()
                && !matches!(
                    chars[i],
                    '\\' | '/' | ' ' | '\t' | '\r' | '\n' | '"' | '\'' | ';' | ',' | ')'
                )
            {
                i += 1;
            }
            out.push_str("<user>");
            if i < chars.len() && (chars[i] == '\\' || chars[i] == '/') {
                out.push(sep);
                i += 1;
            }
            continue;
        }
        // Redact `://user:pass@host` credentials inside HTTP/HTTPS/SOCKS proxy or Git URLs.
        if i + 3 <= chars.len() && chars[i] == ':' && chars[i + 1] == '/' && chars[i + 2] == '/' {
            out.push_str("://");
            i += 3;
            let mut j = i;
            let mut at_pos = None;
            while j < chars.len() && !chars[j].is_whitespace() && chars[j] != '/' {
                if chars[j] == '@' {
                    at_pos = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(at) = at_pos {
                out.push_str("<redacted>@");
                i = at + 1;
            }
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}
