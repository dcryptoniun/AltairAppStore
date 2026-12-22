use super::AltairState;
use altair_core::{
    CatalogApp, FavoriteAppEntry, InstalledApp, PackageSourceKind, installed_aliases,
};
use chrono::Utc;
use std::collections::HashSet;

/// Computes the canonical normalized identity key for a curated/live `CatalogApp`.
pub fn catalog_favorite_key(app: &CatalogApp) -> String {
    if let Some(wg) = app
        .sources
        .winget
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        return wg.trim().to_ascii_lowercase();
    }
    if let Some(scoop) = app
        .sources
        .scoop
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        let short = scoop
            .trim()
            .rsplit('/')
            .next()
            .unwrap_or(scoop)
            .to_ascii_lowercase();
        return format!("scoop:{short}");
    }
    if let Some(choco) = app
        .sources
        .choco
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        return format!("choco:{}", choco.trim().to_ascii_lowercase());
    }
    if let Some(gh) = app
        .sources
        .github_repo
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        return format!("gh:{}", gh.trim().to_ascii_lowercase());
    }
    app.slug.trim().to_ascii_lowercase()
}

/// Computes the canonical normalized identity key for an `InstalledApp`.
pub fn installed_favorite_key(app: &InstalledApp) -> String {
    if app.source.is_dev_tool() {
        return altair_core::namespaced_package_id(app.source, &app.id);
    }
    if let Some(wg) = app.winget_id.as_deref().filter(|s| !s.trim().is_empty()) {
        return wg.trim().to_ascii_lowercase();
    }
    match app.source {
        PackageSourceKind::Scoop => {
            let short = app
                .id
                .trim()
                .rsplit('/')
                .next()
                .unwrap_or(&app.id)
                .to_ascii_lowercase();
            format!("scoop:{short}")
        }
        PackageSourceKind::Chocolatey => format!("choco:{}", app.id.trim().to_ascii_lowercase()),
        PackageSourceKind::GitHub => format!("gh:{}", app.id.trim().to_ascii_lowercase()),
        _ => app
            .catalog_slug
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| app.effective_package_id().trim().to_ascii_lowercase()),
    }
}

/// Collects all lowercase matching aliases for a `CatalogApp` against `favorite_keys`.
pub fn catalog_favorite_aliases(app: &CatalogApp) -> Vec<String> {
    let mut aliases = Vec::with_capacity(6);
    let mut push = |raw: &str| {
        let lower = raw.trim().to_ascii_lowercase();
        if !lower.is_empty() && !aliases.contains(&lower) {
            aliases.push(lower);
        }
    };
    push(&catalog_favorite_key(app));
    push(&app.slug);
    if let Some(wg) = app.sources.winget.as_deref() {
        push(wg);
    }
    if let Some(sc) = app.sources.scoop.as_deref() {
        let short = sc.trim().rsplit('/').next().unwrap_or(sc);
        push(&format!("scoop:{short}"));
        push(sc);
        push(short);
    }
    if let Some(ch) = app.sources.choco.as_deref() {
        push(&format!("choco:{ch}"));
        push(ch);
    }
    if let Some(gh) = app.sources.github_repo.as_deref() {
        push(&format!("gh:{gh}"));
        push(gh);
    }
    aliases
}

/// Collects all lowercase matching aliases for an `InstalledApp` against `favorite_keys`.
pub fn installed_favorite_aliases(app: &InstalledApp) -> Vec<String> {
    let mut aliases = Vec::with_capacity(8);
    let mut push = |raw: &str| {
        let lower = raw.trim().to_ascii_lowercase();
        if !lower.is_empty() && !aliases.contains(&lower) {
            aliases.push(lower);
        }
    };
    push(&installed_favorite_key(app));
    for a in installed_aliases(app) {
        push(&a);
    }
    match app.source {
        PackageSourceKind::Scoop => {
            let short = app.id.trim().rsplit('/').next().unwrap_or(&app.id);
            push(&format!("scoop:{short}"));
            push(short);
        }
        PackageSourceKind::Chocolatey => {
            push(&format!("choco:{}", app.id));
        }
        PackageSourceKind::GitHub => {
            push(&format!("gh:{}", app.id));
        }
        _ => {}
    }
    aliases
}

/// Builds the preferred `(source, package_id)` tuple from a `CatalogApp` for 1-click reinstall.
fn catalog_preferred_source(app: &CatalogApp) -> (Option<PackageSourceKind>, Option<String>) {
    if let Some(wg) = app
        .sources
        .winget
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        (Some(PackageSourceKind::Winget), Some(wg.trim().to_string()))
    } else if let Some(sc) = app
        .sources
        .scoop
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        (Some(PackageSourceKind::Scoop), Some(sc.trim().to_string()))
    } else if let Some(ch) = app
        .sources
        .choco
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        (
            Some(PackageSourceKind::Chocolatey),
            Some(ch.trim().to_string()),
        )
    } else if let Some(gh) = app
        .sources
        .github_repo
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        (Some(PackageSourceKind::GitHub), Some(gh.trim().to_string()))
    } else {
        (None, None)
    }
}

/// Rebuilds the O(1) lookup set from persisted `FavoriteAppEntry` rows.
pub fn build_favorite_keys(entries: &[FavoriteAppEntry]) -> HashSet<String> {
    let mut set = HashSet::with_capacity(entries.len() * 3);
    for e in entries {
        let key = e.canonical_key.trim().to_ascii_lowercase();
        if !key.is_empty() {
            set.insert(key);
        }
        if let Some(slug) = e.catalog_slug.as_deref() {
            let s = slug.trim().to_ascii_lowercase();
            if !s.is_empty() {
                set.insert(s);
            }
        }
        if let Some(pkg) = e.package_id.as_deref() {
            let p = pkg.trim().to_ascii_lowercase();
            if !p.is_empty() {
                set.insert(p.clone());
                if let Some(src) = e.preferred_source {
                    match src {
                        PackageSourceKind::Scoop => {
                            let short = p.rsplit('/').next().unwrap_or(&p);
                            set.insert(format!("scoop:{short}"));
                        }
                        PackageSourceKind::Chocolatey => {
                            set.insert(format!("choco:{p}"));
                        }
                        PackageSourceKind::GitHub => {
                            set.insert(format!("gh:{p}"));
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    set
}

impl AltairState {
    /// Recomputes the cached O(1) `favorite_keys` lookup set from `settings.favorite_apps`.
    pub fn rebuild_favorite_keys(&mut self) {
        self.favorite_keys = build_favorite_keys(&self.settings.favorite_apps);
    }

    /// Number of favorited applications persisted in settings.
    pub fn favorite_count(&self) -> usize {
        self.settings.favorite_apps.len()
    }

    /// Returns `true` if `app` matches any favorited entry (O(1) hash lookup).
    pub fn is_catalog_app_favorited(&self, app: &CatalogApp) -> bool {
        if self.favorite_keys.is_empty() {
            return false;
        }
        catalog_favorite_aliases(app)
            .iter()
            .any(|a| self.favorite_keys.contains(a))
    }

    /// Returns `true` if `app` matches any favorited entry (O(1) hash lookup).
    pub fn is_installed_app_favorited(&self, app: &InstalledApp) -> bool {
        if self.favorite_keys.is_empty() {
            return false;
        }
        installed_favorite_aliases(app)
            .iter()
            .any(|a| self.favorite_keys.contains(a))
    }

    /// Returns `true` if `fav` matches any currently installed application.
    pub fn is_favorite_installed(&self, fav: &FavoriteAppEntry) -> bool {
        let fav_key = fav.canonical_key.to_ascii_lowercase();
        let fav_slug = fav
            .catalog_slug
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase());
        let fav_pkg = fav
            .package_id
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase());
        self.installed.iter().any(|inst| {
            let aliases = installed_favorite_aliases(inst);
            aliases.iter().any(|a| {
                a == &fav_key
                    || fav_slug.as_deref() == Some(a.as_str())
                    || fav_pkg.as_deref() == Some(a.as_str())
            })
        })
    }

    /// Returns favorited entries that are not currently installed on this machine.
    pub fn uninstalled_favorites(&self) -> Vec<&FavoriteAppEntry> {
        self.settings
            .favorite_apps
            .iter()
            .filter(|f| !self.is_favorite_installed(f))
            .collect()
    }

    /// Toggles favorite status for a `CatalogApp`, returning `true` if now favorited.
    pub fn toggle_catalog_favorite(&mut self, app: &CatalogApp) -> bool {
        let aliases = catalog_favorite_aliases(app);
        if let Some(pos) = self.settings.favorite_apps.iter().position(|f| {
            let fk = f.canonical_key.to_ascii_lowercase();
            aliases.iter().any(|a| a == &fk)
                || f.catalog_slug
                    .as_deref()
                    .is_some_and(|s| aliases.iter().any(|a| a.eq_ignore_ascii_case(s)))
                || f.package_id
                    .as_deref()
                    .is_some_and(|p| aliases.iter().any(|a| a.eq_ignore_ascii_case(p)))
        }) {
            self.settings.favorite_apps.remove(pos);
            self.rebuild_favorite_keys();
            self.save_settings();
            return false;
        }
        let (preferred_source, package_id) = catalog_preferred_source(app);
        let slug = (!app.slug.trim().is_empty() && !app.slug.starts_with("live:"))
            .then(|| app.slug.clone());
        self.settings.favorite_apps.push(FavoriteAppEntry {
            canonical_key: catalog_favorite_key(app),
            display_name: app.name.clone(),
            catalog_slug: slug,
            preferred_source,
            package_id,
            added_at_utc: Utc::now().to_rfc3339(),
        });
        self.rebuild_favorite_keys();
        self.save_settings();
        true
    }

    /// Toggles favorite status for an `InstalledApp`, returning `true` if now favorited.
    pub fn toggle_installed_favorite(&mut self, app: &InstalledApp) -> bool {
        let aliases = installed_favorite_aliases(app);
        if let Some(pos) = self.settings.favorite_apps.iter().position(|f| {
            let fk = f.canonical_key.to_ascii_lowercase();
            aliases.iter().any(|a| a == &fk)
                || f.catalog_slug
                    .as_deref()
                    .is_some_and(|s| aliases.iter().any(|a| a.eq_ignore_ascii_case(s)))
                || f.package_id
                    .as_deref()
                    .is_some_and(|p| aliases.iter().any(|a| a.eq_ignore_ascii_case(p)))
        }) {
            self.settings.favorite_apps.remove(pos);
            self.rebuild_favorite_keys();
            self.save_settings();
            return false;
        }
        let (preferred_source, package_id) =
            if let Some(wg) = app.winget_id.as_deref().filter(|s| !s.trim().is_empty()) {
                (Some(PackageSourceKind::Winget), Some(wg.trim().to_string()))
            } else if app.source != PackageSourceKind::Unknown {
                (
                    Some(app.source),
                    Some(app.effective_package_id().to_string()),
                )
            } else {
                (None, None)
            };
        self.settings.favorite_apps.push(FavoriteAppEntry {
            canonical_key: installed_favorite_key(app),
            display_name: app.name.clone(),
            catalog_slug: app.catalog_slug.clone(),
            preferred_source,
            package_id,
            added_at_utc: Utc::now().to_rfc3339(),
        });
        self.rebuild_favorite_keys();
        self.save_settings();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use altair_core::{AppMedia, PackageSources};

    fn sample_catalog_app() -> CatalogApp {
        CatalogApp {
            slug: "ripgrep".into(),
            name: "ripgrep".into(),
            publisher: "BurntSushi".into(),
            summary: "Fast recursive search".into(),
            description: String::new(),
            categories: vec!["dev".into()],
            tags: Vec::new(),
            badges: Vec::new(),
            license: "MIT".into(),
            homepage: "https://github.com/BurntSushi/ripgrep".into(),
            repository: Some("https://github.com/BurntSushi/ripgrep".into()),
            version: "14.1.1".into(),
            size_mb: None,
            installer_type: "portable".into(),
            self_updating: false,
            no_admin_required: true,
            sources: PackageSources {
                winget: Some("BurntSushi.ripgrep.MSVC".into()),
                scoop: Some("main/ripgrep".into()),
                choco: Some("ripgrep".into()),
                github_repo: Some("BurntSushi/ripgrep".into()),
                portable_available: true,
                ..Default::default()
            },
            media: AppMedia::default(),
            is_curated: true,
            popularity_score: 100,
            updated_at: None,
        }
    }

    fn sample_installed_scoop() -> InstalledApp {
        InstalledApp {
            id: "ripgrep".into(),
            name: "ripgrep".into(),
            publisher: "Scoop".into(),
            installed_version: "14.1.0".into(),
            available_version: Some("14.1.1".into()),
            source: PackageSourceKind::Scoop,
            update_source: None,
            winget_id: None,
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
            install_scope: Some(altair_core::InstallScope::User),
            is_pinned: false,
            is_ignored: false,
            is_self_updating: false,
            estimated_size_kb: None,
            install_date: None,
        }
    }

    #[test]
    fn canonical_favorite_keys_match_across_catalog_and_scoop_installed() {
        let cat = sample_catalog_app();
        let entry = FavoriteAppEntry {
            canonical_key: catalog_favorite_key(&cat),
            display_name: cat.name.clone(),
            catalog_slug: Some(cat.slug.clone()),
            preferred_source: Some(PackageSourceKind::Winget),
            package_id: Some("BurntSushi.ripgrep.MSVC".into()),
            added_at_utc: "2026-12-20T00:00:00Z".into(),
        };
        let keys = build_favorite_keys(&[entry]);
        assert!(
            catalog_favorite_aliases(&cat)
                .iter()
                .any(|a| keys.contains(a))
        );
        let inst = sample_installed_scoop();
        assert!(
            installed_favorite_aliases(&inst)
                .iter()
                .any(|a| keys.contains(a))
        );
    }

    #[test]
    fn status_banner_hover_pause_and_resume_epoch() {
        use super::super::StatusBannerState;
        use std::time::{Duration, Instant};

        let t0 = Instant::now();
        let mut b = StatusBannerState::new(1, "Saved".into(), Some(6), t0);
        assert_eq!(b.resume_epoch, 0);
        assert!(!b.is_expired(t0 + Duration::from_secs(5)));

        b.set_hovered(true, t0 + Duration::from_secs(2));
        // Still not expired even long after duration while hovered.
        assert!(!b.is_expired(t0 + Duration::from_secs(20)));
        assert_eq!(b.resume_epoch, 0);

        b.set_hovered(false, t0 + Duration::from_secs(20));
        assert_eq!(b.resume_epoch, 1);
        assert_eq!(
            b.remaining_duration(t0 + Duration::from_secs(20)),
            Some(Duration::from_secs(4))
        );
        assert!(!b.is_expired(t0 + Duration::from_secs(23)));
        assert!(b.is_expired(t0 + Duration::from_secs(24)));
    }
}
