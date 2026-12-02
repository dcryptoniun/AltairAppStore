use crate::error::Result;
use crate::models::{CatalogApp, InstalledApp, PackageSourceKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Snapshot metadata for exported `.toml` PC bundles and user-created custom packs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleMeta {
    pub name: String,
    #[serde(default)]
    pub pack_id: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    pub exported_at: DateTime<Utc>,
    pub altair_version: String,
    pub machine_name: Option<String>,
}

/// Single package entry in an Altair `.toml` snapshot/bundle or custom pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleAppEntry {
    pub name: String,
    pub slug: Option<String>,
    pub source: PackageSourceKind,
    pub package_id: String,
    pub version: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    pub custom_args: Option<String>,
}

impl BundleAppEntry {
    /// Converts a curated or WinGet search `CatalogApp` into a pack entry.
    pub fn from_catalog_app(app: &CatalogApp) -> Option<Self> {
        let (source, package_id) = if let Some(id) = &app.sources.winget {
            (PackageSourceKind::Winget, id.clone())
        } else if let Some(id) = &app.sources.scoop {
            (PackageSourceKind::Scoop, id.clone())
        } else if let Some(id) = &app.sources.choco {
            (PackageSourceKind::Chocolatey, id.clone())
        } else if let Some(id) = &app.sources.github_repo {
            (PackageSourceKind::GitHub, id.clone())
        } else {
            return None;
        };

        Some(Self {
            name: app.name.clone(),
            slug: Some(app.slug.clone()),
            source,
            package_id,
            version: (!app.version.is_empty()).then(|| app.version.clone()),
            pinned: false,
            custom_args: None,
        })
    }

    /// Converts an installed application row into a pack entry if it has a package identifier.
    pub fn from_installed_app(app: &InstalledApp) -> Option<Self> {
        let package_id = app.winget_id.clone().or_else(|| {
            if app.source != PackageSourceKind::Unknown {
                Some(app.id.clone())
            } else {
                None
            }
        })?;

        Some(Self {
            name: app.name.clone(),
            slug: app.catalog_slug.clone(),
            source: if app.winget_id.is_some() {
                PackageSourceKind::Winget
            } else {
                app.source
            },
            package_id,
            version: if app.is_pinned {
                Some(app.installed_version.clone())
            } else {
                None
            },
            pinned: app.is_pinned,
            custom_args: None,
        })
    }
}

/// Exportable & importable `.toml` software bundle and user pack format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltairBundle {
    pub meta: BundleMeta,
    #[serde(default)]
    pub apps: Vec<BundleAppEntry>,
}

impl AltairBundle {
    /// Builds a snapshot bundle from currently installed applications.
    pub fn from_installed(name: impl Into<String>, apps: &[InstalledApp]) -> Self {
        let machine_name = std::env::var("COMPUTERNAME").ok();
        let entries = apps
            .iter()
            .filter_map(BundleAppEntry::from_installed_app)
            .collect();

        Self {
            meta: BundleMeta {
                name: name.into(),
                pack_id: None,
                description: None,
                exported_at: Utc::now(),
                altair_version: env!("CARGO_PKG_VERSION").to_string(),
                machine_name,
            },
            apps: entries,
        }
    }

    /// Creates a user-authored custom pack with a stable filesystem slug ID.
    pub fn new_custom_pack(
        name: impl Into<String>,
        description: Option<String>,
        pack_id: Option<String>,
        apps: Vec<BundleAppEntry>,
    ) -> Self {
        let name = name.into();
        let slug = pack_id
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| sanitize_pack_slug(&name));

        Self {
            meta: BundleMeta {
                name,
                pack_id: Some(slug),
                description: description.and_then(|d| {
                    let trimmed = d.trim().to_string();
                    (!trimmed.is_empty()).then_some(trimmed)
                }),
                exported_at: Utc::now(),
                altair_version: env!("CARGO_PKG_VERSION").to_string(),
                machine_name: None,
            },
            apps,
        }
    }

    /// Returns a clean filename stem suitable for saving/downloading this pack.
    pub fn file_slug(&self) -> String {
        self.meta
            .pack_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(sanitize_pack_slug)
            .unwrap_or_else(|| sanitize_pack_slug(&self.meta.name))
    }

    /// Serializes the bundle into pretty TOML.
    pub fn to_toml(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Parses a bundle from TOML contents.
    pub fn from_toml(raw: &str) -> Result<Self> {
        Ok(toml::from_str(raw)?)
    }

    /// Writes the bundle to disk atomically via temp file + rename.
    pub fn save_to_file(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let toml = self.to_toml()?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, toml)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Reads a bundle from disk.
    pub fn load_from_file(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)?;
        Self::from_toml(&raw)
    }
}

/// Converts any pack name into a lowercase filesystem-safe slug (`[a-z0-9-]`).
pub fn sanitize_pack_slug(input: &str) -> String {
    let mut slug = String::with_capacity(input.len());
    let mut prev_dash = false;
    for ch in input.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "custom-pack".to_string()
    } else {
        slug
    }
}

/// Loads all saved custom packs (`*.toml`) from `packs_dir`, sorted by name.
pub fn load_custom_packs(packs_dir: &Path) -> Vec<AltairBundle> {
    let Ok(entries) = fs::read_dir(packs_dir) else {
        return Vec::new();
    };
    let mut packs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("toml")
            && let Ok(mut bundle) = AltairBundle::load_from_file(&path)
        {
            if bundle.meta.pack_id.is_none() {
                bundle.meta.pack_id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(sanitize_pack_slug);
            }
            packs.push(bundle);
        }
    }
    packs.sort_by_key(|p| p.meta.name.to_ascii_lowercase());
    packs
}

/// Persists a custom pack inside `packs_dir` and returns the written file path.
pub fn save_custom_pack(packs_dir: &Path, pack: &AltairBundle) -> Result<PathBuf> {
    fs::create_dir_all(packs_dir)?;
    let path = packs_dir.join(format!("{}.toml", pack.file_slug()));
    pack.save_to_file(&path)?;
    Ok(path)
}

/// Removes a persisted custom pack from `packs_dir`.
pub fn delete_custom_pack(packs_dir: &Path, pack_id: &str) -> Result<()> {
    let path = packs_dir.join(format!("{}.toml", sanitize_pack_slug(pack_id)));
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}
