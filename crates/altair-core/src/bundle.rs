use crate::error::Result;
use crate::models::{InstalledApp, PackageSourceKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Snapshot metadata for exported `.toml` PC bundles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleMeta {
    pub name: String,
    pub exported_at: DateTime<Utc>,
    pub altair_version: String,
    pub machine_name: Option<String>,
}

/// Single package entry in an Altair `.toml` snapshot/bundle.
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

/// Exportable & importable `.toml` software bundle format.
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
            .filter_map(|app| {
                let package_id = app.winget_id.clone().or_else(|| {
                    if app.source != PackageSourceKind::Unknown {
                        Some(app.id.clone())
                    } else {
                        None
                    }
                })?;
                Some(BundleAppEntry {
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
            })
            .collect();

        Self {
            meta: BundleMeta {
                name: name.into(),
                exported_at: Utc::now(),
                altair_version: env!("CARGO_PKG_VERSION").to_string(),
                machine_name,
            },
            apps: entries,
        }
    }

    /// Serializes the bundle into pretty TOML.
    pub fn to_toml(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Parses a bundle from TOML contents.
    pub fn from_toml(raw: &str) -> Result<Self> {
        Ok(toml::from_str(raw)?)
    }

    /// Writes the bundle to disk.
    pub fn save_to_file(&self, path: &Path) -> Result<()> {
        let toml = self.to_toml()?;
        fs::write(path, toml)?;
        Ok(())
    }

    /// Reads a bundle from disk.
    pub fn load_from_file(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)?;
        Self::from_toml(&raw)
    }
}
