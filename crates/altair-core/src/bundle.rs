use crate::error::{AltairError, Result};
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
        if app.source.is_dev_tool() {
            return Some(Self {
                name: app.name.clone(),
                slug: None,
                source: app.source,
                package_id: app.id.clone(),
                version: if app.is_pinned {
                    Some(app.installed_version.clone())
                } else {
                    None
                },
                pinned: app.is_pinned,
                custom_args: None,
            });
        }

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

use crate::settings::{
    AltairSettings, CustomAppEntry, CustomScanFolder, DriveScanMode, FavoriteAppEntry,
    PackageInstallOptions,
};
use std::collections::BTreeMap;

/// Optional user preferences snapshot bundled into automated/manual `.toml` backups.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupPreferencesSnapshot {
    pub pinned_packages: Vec<String>,
    pub ignored_packages: Vec<String>,
    pub skipped_versions: Vec<(String, String)>,
    pub custom_github_repos: BTreeMap<String, String>,
    pub package_options: BTreeMap<String, PackageInstallOptions>,
    pub favorite_apps: Vec<FavoriteAppEntry>,
    #[serde(default)]
    pub custom_scan_folders: Vec<CustomScanFolder>,
    #[serde(default)]
    pub custom_apps: Vec<CustomAppEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portable_custom_root: Option<String>,
    #[serde(default)]
    pub drive_scan_mode: Option<DriveScanMode>,
    #[serde(default)]
    pub scanned_drives: Vec<String>,
    #[serde(default)]
    pub excluded_drives: Vec<String>,
    #[serde(default)]
    pub scan_exclude_patterns: Vec<String>,
}

/// Exportable & importable `.toml` software bundle and user pack format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltairBundle {
    pub meta: BundleMeta,
    #[serde(default)]
    pub apps: Vec<BundleAppEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dev_tools: Vec<BundleAppEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferences: Option<BackupPreferencesSnapshot>,
}

impl AltairBundle {
    /// Builds a snapshot bundle from currently installed applications, separating global dev tools.
    pub fn from_installed(name: impl Into<String>, apps: &[InstalledApp]) -> Self {
        let machine_name = std::env::var("COMPUTERNAME").ok();
        let mut desktop_entries = Vec::new();
        let mut dev_tool_entries = Vec::new();
        for app in apps {
            if let Some(entry) = BundleAppEntry::from_installed_app(app) {
                if entry.source.is_dev_tool() {
                    dev_tool_entries.push(entry);
                } else {
                    desktop_entries.push(entry);
                }
            }
        }

        Self {
            meta: BundleMeta {
                name: name.into(),
                pack_id: None,
                description: None,
                exported_at: Utc::now(),
                altair_version: env!("CARGO_PKG_VERSION").to_string(),
                machine_name,
            },
            apps: desktop_entries,
            dev_tools: dev_tool_entries,
            preferences: None,
        }
    }

    /// Builds a portable `.toml` reinstall bundle from the user's favorited apps.
    pub fn from_favorites(name: impl Into<String>, favorites: &[FavoriteAppEntry]) -> Self {
        let mut apps = Vec::new();
        let mut dev_tools = Vec::new();
        for fav in favorites {
            let Some(source) = fav.preferred_source else {
                continue;
            };
            let Some(package_id) = fav.package_id.as_deref().filter(|s| !s.trim().is_empty())
            else {
                continue;
            };
            if source == PackageSourceKind::Unknown {
                continue;
            }
            let entry = BundleAppEntry {
                name: fav.display_name.clone(),
                slug: fav.catalog_slug.clone(),
                source,
                package_id: package_id.to_string(),
                version: None,
                pinned: false,
                custom_args: None,
            };
            if source.is_dev_tool() {
                dev_tools.push(entry);
            } else {
                apps.push(entry);
            }
        }
        let machine_name = std::env::var("COMPUTERNAME").ok();
        Self {
            meta: BundleMeta {
                name: name.into(),
                pack_id: None,
                description: Some("Exported from Altair Favorites".to_string()),
                exported_at: Utc::now(),
                altair_version: env!("CARGO_PKG_VERSION").to_string(),
                machine_name,
            },
            apps,
            dev_tools,
            preferences: None,
        }
    }

    /// Attaches pinned, ignored, skipped, custom-GitHub, favorites, storage/drive rules, and per-app overrides into the snapshot.
    pub fn with_preferences_snapshot(mut self, settings: &AltairSettings) -> Self {
        self.preferences = Some(BackupPreferencesSnapshot {
            pinned_packages: settings.pinned_packages.clone(),
            ignored_packages: settings.ignored_packages.clone(),
            skipped_versions: settings.skipped_versions.clone(),
            custom_github_repos: settings.custom_github_repos.clone(),
            package_options: settings.package_options.clone(),
            favorite_apps: settings.favorite_apps.clone(),
            custom_scan_folders: settings.custom_scan_folders.clone(),
            custom_apps: settings.custom_apps.clone(),
            portable_custom_root: settings.portable_custom_root.clone(),
            drive_scan_mode: Some(settings.drive_scan_mode),
            scanned_drives: settings.scanned_drives.clone(),
            excluded_drives: settings.excluded_drives.clone(),
            scan_exclude_patterns: settings.scan_exclude_patterns.clone(),
        });
        self
    }

    /// Exports this bundle in UniGetUI `.ubundle` JSON format.
    pub fn to_unigetui_ubundle_json(&self) -> Result<String> {
        let packages: Vec<serde_json::Value> = self
            .all_entries()
            .map(|entry| {
                let manager_name = match entry.source {
                    PackageSourceKind::Winget => "WinGet",
                    PackageSourceKind::MsStore => "WinGet (msstore)",
                    PackageSourceKind::Scoop => "Scoop",
                    PackageSourceKind::Chocolatey => "Chocolatey",
                    PackageSourceKind::GitHub => "GitHub",
                    PackageSourceKind::Npm => "Npm",
                    PackageSourceKind::Pipx => "Pipx",
                    PackageSourceKind::UvTool => "Uv",
                    PackageSourceKind::DotNet => ".NET Tool",
                    PackageSourceKind::Cargo => "Cargo",
                    PackageSourceKind::PowerShellGallery => "PowerShell",
                    PackageSourceKind::Bun => "Bun",
                    PackageSourceKind::Pip => "Pip",
                    PackageSourceKind::Vcpkg => "vcpkg",
                    PackageSourceKind::Unknown => "WinGet",
                };
                let mut obj = serde_json::Map::new();
                obj.insert("Id".to_string(), serde_json::json!(entry.package_id));
                obj.insert("Name".to_string(), serde_json::json!(entry.name));
                obj.insert(
                    "Version".to_string(),
                    serde_json::json!(entry.version.as_deref().unwrap_or("Latest")),
                );
                obj.insert("Source".to_string(), serde_json::json!(manager_name));
                obj.insert("ManagerName".to_string(), serde_json::json!(manager_name));
                serde_json::Value::Object(obj)
            })
            .collect();
        let root = serde_json::json!({
            "export_version": 3.0,
            "Name": self.meta.name,
            "packages": packages,
        });
        Ok(serde_json::to_string_pretty(&root)?)
    }

    /// Parses either `.ubundle` JSON (ignoring incompatible packages gracefully) or TOML bundle.
    pub fn from_unigetui_ubundle_json_or_bundle(raw: &str) -> Self {
        Self::from_toml_or_json(Some("Backup"), raw).unwrap_or_else(|_| Self {
            meta: BundleMeta {
                name: "Backup".to_string(),
                pack_id: None,
                description: None,
                exported_at: Utc::now(),
                altair_version: env!("CARGO_PKG_VERSION").to_string(),
                machine_name: None,
            },
            apps: Vec::new(),
            dev_tools: Vec::new(),
            preferences: None,
        })
    }

    /// Iterates over both desktop applications and global developer tools in this bundle.
    pub fn all_entries(&self) -> impl Iterator<Item = &BundleAppEntry> {
        self.apps.iter().chain(self.dev_tools.iter())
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
            dev_tools: Vec::new(),
            preferences: None,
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

    /// Parses either a native `.toml` bundle, a UniGetUI `.ubundle` / `.json` package list,
    /// or a `winget export` JSON manifest.
    pub fn from_toml_or_json(name_hint: Option<&str>, raw: &str) -> Result<Self> {
        let trimmed = raw.trim_start();
        if trimmed.starts_with('{') || trimmed.starts_with("[{") {
            Self::from_unigetui_or_winget_json(name_hint, trimmed)
        } else {
            Self::from_toml(raw)
        }
    }

    /// Parses UniGetUI `.ubundle` / `.json` bundles and native `winget export` JSON manifests.
    pub fn from_unigetui_or_winget_json(name_hint: Option<&str>, raw: &str) -> Result<Self> {
        let val: serde_json::Value = serde_json::from_str(raw)?;
        let mut apps = Vec::new();
        let mut dev_tools = Vec::new();

        // 1. UniGetUI `.ubundle` / `.json` (`packages` or `Packages` array)
        if let Some(pkg_arr) = val
            .get("packages")
            .or_else(|| val.get("Packages"))
            .and_then(|v| v.as_array())
        {
            for item in pkg_arr {
                let Some(pkg_id) = item
                    .get("Id")
                    .or_else(|| item.get("id"))
                    .or_else(|| item.get("PackageIdentifier"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let name = item
                    .get("Name")
                    .or_else(|| item.get("name"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(pkg_id)
                    .to_string();
                let source_raw = item
                    .get("ManagerName")
                    .or_else(|| item.get("Source"))
                    .or_else(|| item.get("source"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("winget")
                    .to_ascii_lowercase();
                let source = if source_raw.contains("scoop") {
                    PackageSourceKind::Scoop
                } else if source_raw.contains("choco") {
                    PackageSourceKind::Chocolatey
                } else if source_raw.contains("github") {
                    PackageSourceKind::GitHub
                } else if source_raw.contains("msstore") {
                    PackageSourceKind::MsStore
                } else if source_raw.contains("cargo") {
                    PackageSourceKind::Cargo
                } else if source_raw.contains("powershell") || source_raw.contains("psgallery") {
                    PackageSourceKind::PowerShellGallery
                } else if source_raw.contains("bun") {
                    PackageSourceKind::Bun
                } else if source_raw.contains("pipx") {
                    PackageSourceKind::Pipx
                } else if source_raw.contains("pip") {
                    PackageSourceKind::Pip
                } else if source_raw.contains("uv") {
                    PackageSourceKind::UvTool
                } else if source_raw.contains("dotnet") || source_raw.contains(".net") {
                    PackageSourceKind::DotNet
                } else if source_raw.contains("npm") {
                    PackageSourceKind::Npm
                } else if source_raw.contains("vcpkg") {
                    PackageSourceKind::Vcpkg
                } else {
                    PackageSourceKind::Winget
                };
                let version = item
                    .get("Version")
                    .or_else(|| item.get("version"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("latest"))
                    .map(str::to_string);
                let custom_args = item
                    .get("InstallationOptions")
                    .or_else(|| item.get("installation_options"))
                    .and_then(|opts| {
                        opts.get("CustomParameters")
                            .or_else(|| opts.get("custom_parameters"))
                    })
                    .and_then(|v| {
                        if let Some(arr) = v.as_array() {
                            let joined: Vec<&str> = arr
                                .iter()
                                .filter_map(|x| x.as_str().map(str::trim))
                                .filter(|s| !s.is_empty())
                                .collect();
                            (!joined.is_empty()).then(|| joined.join(" "))
                        } else {
                            v.as_str()
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                        }
                    });
                let entry = BundleAppEntry {
                    name,
                    slug: None,
                    source,
                    package_id: pkg_id.to_string(),
                    version,
                    pinned: false,
                    custom_args,
                };
                if entry.source.is_dev_tool() {
                    dev_tools.push(entry);
                } else {
                    apps.push(entry);
                }
            }
        } else if let Some(sources) = val.get("Sources").and_then(|v| v.as_array()) {
            // 2. Native `winget export` JSON (`Sources[].Packages[].PackageIdentifier`)
            for src in sources {
                if let Some(pkgs) = src.get("Packages").and_then(|v| v.as_array()) {
                    for pkg in pkgs {
                        let Some(pkg_id) = pkg
                            .get("PackageIdentifier")
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        else {
                            continue;
                        };
                        let version = pkg
                            .get("Version")
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string);
                        apps.push(BundleAppEntry {
                            name: pkg_id.to_string(),
                            slug: None,
                            source: PackageSourceKind::Winget,
                            package_id: pkg_id.to_string(),
                            version,
                            pinned: false,
                            custom_args: None,
                        });
                    }
                }
            }
        }

        if apps.is_empty() && dev_tools.is_empty() {
            return Err(crate::error::AltairError::Config(
                "No valid packages found in JSON / .ubundle file".into(),
            ));
        }

        let pack_name = val
            .get("Name")
            .or_else(|| val.get("name"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or(name_hint)
            .unwrap_or("Imported Package Bundle")
            .to_string();

        let mut bundle = Self::new_custom_pack(pack_name, None, None, apps);
        bundle.dev_tools = dev_tools;
        Ok(bundle)
    }

    /// Writes the bundle to disk atomically via unique temp file, `sync_all`, and atomic replace.
    pub fn save_to_file(&self, path: &Path) -> Result<()> {
        use std::io::Write as _;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let toml = self.to_toml()?;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = path.with_extension(format!("toml.tmp.{}.{nonce}", std::process::id()));
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(toml.as_bytes())?;
        f.sync_all()?;
        drop(f);
        if let Err(err) = crate::audit::atomic_replace_file(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }

    /// Reads a `.toml`, `.ubundle`, or `.json` bundle from disk (capped at 10 MiB).
    pub fn load_from_file(path: &Path) -> Result<Self> {
        const MAX_BUNDLE_BYTES: u64 = 10 * 1024 * 1024;
        let meta = fs::symlink_metadata(path)?;
        if meta.len() > MAX_BUNDLE_BYTES {
            return Err(AltairError::Config(format!(
                "Bundle file exceeds 10 MiB safety limit ({} bytes)",
                meta.len()
            )));
        }
        let raw = fs::read_to_string(path)?;
        let stem = path.file_stem().and_then(|s| s.to_str());
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "ubundle" || ext == "json" {
            Self::from_unigetui_or_winget_json(stem, &raw)
        } else if ext == "toml" {
            Self::from_toml(&raw)
        } else {
            Self::from_toml_or_json(stem, &raw)
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unigetui_ubundle_json_packages() {
        let json = r#"{
            "Name": "Dev Setup",
            "Packages": [
                {
                    "Id": "Git.Git",
                    "Name": "Git",
                    "Version": "2.47.1",
                    "ManagerName": "WinGet",
                    "InstallationOptions": {
                        "CustomParameters": ["--silent", "/NORESTART"]
                    }
                },
                {
                    "Id": "main/ripgrep",
                    "Name": "ripgrep",
                    "ManagerName": "Scoop"
                }
            ]
        }"#;
        let bundle = AltairBundle::from_unigetui_or_winget_json(Some("fallback"), json)
            .expect("should parse UniGetUI JSON");
        assert_eq!(bundle.meta.name, "Dev Setup");
        assert_eq!(bundle.apps.len(), 2);
        assert_eq!(bundle.apps[0].source, PackageSourceKind::Winget);
        assert_eq!(bundle.apps[0].package_id, "Git.Git");
        assert_eq!(bundle.apps[0].version.as_deref(), Some("2.47.1"));
        assert_eq!(
            bundle.apps[0].custom_args.as_deref(),
            Some("--silent /NORESTART")
        );
        assert_eq!(bundle.apps[1].source, PackageSourceKind::Scoop);
    }

    #[test]
    fn parses_winget_export_json_sources() {
        let json = r#"{
            "Sources": [
                {
                    "Packages": [
                        { "PackageIdentifier": "Mozilla.Firefox" },
                        { "PackageIdentifier": "7zip.7zip", "Version": "24.08" }
                    ]
                }
            ]
        }"#;
        let bundle = AltairBundle::from_unigetui_or_winget_json(Some("exported"), json)
            .expect("should parse winget export JSON");
        assert_eq!(bundle.meta.name, "exported");
        assert_eq!(bundle.apps.len(), 2);
        assert_eq!(bundle.apps[0].package_id, "Mozilla.Firefox");
        assert_eq!(bundle.apps[1].version.as_deref(), Some("24.08"));
    }
}
