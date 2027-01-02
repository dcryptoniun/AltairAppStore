use crate::error::Result;
use directories::ProjectDirs;
use std::fs;
use std::path::{Path, PathBuf};

/// Returns `true` when compiled with Rust debug assertions (development build).
pub const fn is_debug_build() -> bool {
    cfg!(debug_assertions)
}

/// Short human-readable build channel tag (`"DEV"` or `"RELEASE"`).
pub const fn build_channel_label() -> &'static str {
    if cfg!(debug_assertions) {
        "DEV"
    } else {
        "RELEASE"
    }
}

/// Resolved filesystem paths for Altair (`%LocalAppData%\com.dc.Altair` or `AltairDev` in debug builds).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub is_portable: bool,
}

impl AppPaths {
    /// Resolves Altair directories, isolating Debug vs Release builds and honoring `altair.portable`.
    pub fn resolve() -> Result<Self> {
        Self::resolve_for_profile(is_debug_build())
    }

    /// Resolves directories explicitly for either Debug (`true`) or Release (`false`) profile.
    pub fn resolve_for_profile(debug_profile: bool) -> Result<Self> {
        if let Ok(exe_path) = std::env::current_exe()
            && let Some(exe_dir) = exe_path.parent()
            && exe_dir.join("altair.portable").exists()
        {
            let clean_dir = strip_verbatim_prefix(exe_dir);
            let data_dir = clean_dir.join(if debug_profile { "data-dev" } else { "data" });
            let cache_dir = clean_dir.join(if debug_profile { "cache-dev" } else { "cache" });
            return Self::ensure_dirs(data_dir, cache_dir, true);
        }

        let qualifier_app = if debug_profile { "AltairDev" } else { "Altair" };
        let dirs = ProjectDirs::from("com", "dc", qualifier_app).ok_or_else(|| {
            crate::error::AltairError::Config(
                "Could not resolve Windows LocalAppData directory".into(),
            )
        })?;
        let data_dir = dirs.data_local_dir().to_path_buf();
        let cache_dir = dirs.cache_dir().to_path_buf();
        Self::ensure_dirs(data_dir, cache_dir, false)
    }

    /// Creates an isolated `AppPaths` rooted at a temporary or custom path (useful for tests).
    pub fn from_root(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref();
        Self::ensure_dirs(root.join("data"), root.join("cache"), true)
    }

    fn ensure_dirs(data_dir: PathBuf, cache_dir: PathBuf, is_portable: bool) -> Result<Self> {
        fs::create_dir_all(&data_dir)?;
        fs::create_dir_all(&cache_dir)?;
        fs::create_dir_all(cache_dir.join("icons"))?;
        fs::create_dir_all(cache_dir.join("screenshots"))?;
        fs::create_dir_all(data_dir.join("themes"))?;
        fs::create_dir_all(data_dir.join("packs"))?;
        fs::create_dir_all(data_dir.join("locales"))?;
        fs::create_dir_all(data_dir.join("logs"))?;
        Ok(Self {
            data_dir,
            cache_dir,
            is_portable,
        })
    }

    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join("settings.toml")
    }

    pub fn catalog_db_path(&self) -> PathBuf {
        self.data_dir.join("catalog.sqlite")
    }

    pub fn winget_index_db_path(&self) -> PathBuf {
        self.cache_dir.join("winget_source2.db")
    }

    pub fn icons_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("icons")
    }

    pub fn screenshots_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("screenshots")
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.data_dir.join("themes")
    }

    /// Device-local working theme file created when editing a locked preset.
    /// Kept outside `themes_dir()` and `settings.toml` backups so it stays local to this device.
    pub fn local_custom_theme_path(&self) -> PathBuf {
        self.data_dir.join("local-custom-theme.toml")
    }

    pub fn packs_dir(&self) -> PathBuf {
        self.data_dir.join("packs")
    }

    pub fn locales_dir(&self) -> PathBuf {
        self.data_dir.join("locales")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    pub fn audit_log_path(&self) -> PathBuf {
        self.logs_dir().join("audit.jsonl")
    }

    pub fn queue_history_path(&self) -> PathBuf {
        self.data_dir.join("queue-history.json")
    }

    pub fn self_update_dir(&self) -> PathBuf {
        self.cache_dir.join("self-update")
    }

    pub fn quarantine_dir(&self) -> PathBuf {
        self.data_dir.join("Quarantine")
    }

    pub fn uninstall_backups_dir(&self) -> PathBuf {
        self.data_dir.join("Backups").join("Uninstall")
    }

    pub fn debloat_snapshots_dir(&self) -> PathBuf {
        self.data_dir.join("Debloat").join("snapshots")
    }

    /// Resolves a writable staging directory for downloaded GitHub release assets.
    /// In portable mode on read-only media/folders, falls back to `%TEMP%\altair-github-releases`
    /// so installs and updates still succeed instead of failing on `Access is denied`.
    pub fn resolve_github_stage_dir(&self) -> (PathBuf, bool) {
        let preferred = self.cache_dir.join("github-releases");
        if is_dir_writable(&preferred) {
            (preferred, false)
        } else {
            (std::env::temp_dir().join("altair-github-releases"), true)
        }
    }
}

/// Strips Windows extended-length verbatim prefixes (`\\?\` and `\\?\UNC\`) from a path.
pub fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw
        .strip_prefix(r"\\?\UNC\")
        .or_else(|| raw.strip_prefix(r"\\?\unc\"))
    {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

/// Creates `dir` if missing and probes actual write access with a unique temporary file.
pub fn is_dir_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let probe = dir.join(format!(".altair_write_{}_{nonce}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}
