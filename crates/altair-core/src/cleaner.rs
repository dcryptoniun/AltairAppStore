//! Pure domain models and helpers for Altair's Storage & Maintenance Cleaner.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Default minimum age (in hours) before temporary/cache files are eligible for cleanup.
pub const DEFAULT_CLEANER_AGE_HOURS: u64 = 24;

/// Maximum supported minimum-age filter (1 year) to prevent arithmetic overflow in cutoffs.
pub const MAX_CLEANER_AGE_HOURS: u64 = 24 * 365;

/// Maximum individual preview items retained per category (totals remain exact).
pub const MAX_CLEANER_PREVIEW_ITEMS: usize = 200;

/// Organizational tier for cleanup targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanerTier {
    /// Tier 1: Package & App Store caches (core Altair fit).
    PackageStore,
    /// Tier 2: Safe Windows temporary files & OS caches.
    WindowsJunk,
    /// Tier 3: Opt-in power-user, browser HTTP/GPU, media, and dev caches.
    PowerUser,
}

impl CleanerTier {
    pub const ALL: &'static [Self] = &[Self::PackageStore, Self::WindowsJunk, Self::PowerUser];

    pub const fn i18n_title_key(self) -> &'static str {
        match self {
            Self::PackageStore => "cleaner-tier-1-title",
            Self::WindowsJunk => "cleaner-tier-2-title",
            Self::PowerUser => "cleaner-tier-3-title",
        }
    }

    pub const fn i18n_desc_key(self) -> &'static str {
        match self {
            Self::PackageStore => "cleaner-tier-1-desc",
            Self::WindowsJunk => "cleaner-tier-2-desc",
            Self::PowerUser => "cleaner-tier-3-desc",
        }
    }
}

/// Visual trust/status badge displayed on cleaner categories and items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanerBadge {
    Recommended,
    SafeToClean,
    ReviewFirst,
    OptIn,
    AdminRequired,
    PartialAdmin,
    RunningSkipped,
}

impl CleanerBadge {
    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Recommended => "cleaner-badge-recommended",
            Self::SafeToClean => "cleaner-badge-safe",
            Self::ReviewFirst => "cleaner-badge-review",
            Self::OptIn => "cleaner-badge-optin",
            Self::AdminRequired => "cleaner-badge-admin",
            Self::PartialAdmin => "cleaner-badge-partial-admin",
            Self::RunningSkipped => "cleaner-badge-running",
        }
    }
}

/// All supported Storage & Maintenance Cleaner categories across Tiers 1, 2, and 3.
///
/// Explicitly excludes standalone registry cleaning, `C:\Windows\Prefetch`, RAM boosters,
/// browser cookies/logins/sessions, and the user's `Downloads` folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanerCategoryId {
    // Tier 1: Package & App Store
    AltairInternalCache,
    WingetTemp,
    ScoopChocoCache,
    OrphanedLeftovers,
    // Tier 2: Safe Windows Junk
    UserTemp,
    SystemTemp,
    CrashDumpsWer,
    ThumbnailShaderCache,
    WindowsUpdateCache,
    RecycleBin,
    // Tier 3: Power-User & Dev Caches (Opt-in)
    BrowserCaches,
    DevPackageCaches,
    AppMediaCaches,
}

impl CleanerCategoryId {
    pub const ALL: &'static [Self] = &[
        Self::AltairInternalCache,
        Self::WingetTemp,
        Self::ScoopChocoCache,
        Self::OrphanedLeftovers,
        Self::UserTemp,
        Self::SystemTemp,
        Self::CrashDumpsWer,
        Self::ThumbnailShaderCache,
        Self::WindowsUpdateCache,
        Self::RecycleBin,
        Self::BrowserCaches,
        Self::DevPackageCaches,
        Self::AppMediaCaches,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AltairInternalCache => "altair_internal_cache",
            Self::WingetTemp => "winget_temp",
            Self::ScoopChocoCache => "scoop_choco_cache",
            Self::OrphanedLeftovers => "orphaned_leftovers",
            Self::UserTemp => "user_temp",
            Self::SystemTemp => "system_temp",
            Self::CrashDumpsWer => "crash_dumps_wer",
            Self::ThumbnailShaderCache => "thumbnail_shader_cache",
            Self::WindowsUpdateCache => "windows_update_cache",
            Self::RecycleBin => "recycle_bin",
            Self::BrowserCaches => "browser_caches",
            Self::DevPackageCaches => "dev_package_caches",
            Self::AppMediaCaches => "app_media_caches",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|id| id.as_str() == raw)
    }

    pub const fn tier(self) -> CleanerTier {
        match self {
            Self::AltairInternalCache
            | Self::WingetTemp
            | Self::ScoopChocoCache
            | Self::OrphanedLeftovers => CleanerTier::PackageStore,
            Self::UserTemp
            | Self::SystemTemp
            | Self::CrashDumpsWer
            | Self::ThumbnailShaderCache
            | Self::WindowsUpdateCache
            | Self::RecycleBin => CleanerTier::WindowsJunk,
            Self::BrowserCaches | Self::DevPackageCaches | Self::AppMediaCaches => {
                CleanerTier::PowerUser
            }
        }
    }

    /// Whether items in this category are checked by default after a **manual** scan.
    /// Note: Altair **never** auto-cleans without user review and confirmation.
    pub const fn default_checked(self) -> bool {
        matches!(
            self,
            Self::AltairInternalCache
                | Self::WingetTemp
                | Self::ScoopChocoCache
                | Self::UserTemp
                | Self::CrashDumpsWer
        )
    }

    /// Badges shown on the category card so users know risk & elevation requirements immediately.
    pub const fn badges(self) -> &'static [CleanerBadge] {
        match self {
            Self::AltairInternalCache | Self::WingetTemp | Self::ScoopChocoCache => {
                &[CleanerBadge::Recommended, CleanerBadge::SafeToClean]
            }
            Self::OrphanedLeftovers => &[CleanerBadge::ReviewFirst, CleanerBadge::PartialAdmin],
            Self::UserTemp => &[CleanerBadge::Recommended, CleanerBadge::SafeToClean],
            Self::SystemTemp => &[CleanerBadge::SafeToClean, CleanerBadge::AdminRequired],
            Self::CrashDumpsWer => &[CleanerBadge::SafeToClean, CleanerBadge::PartialAdmin],
            Self::ThumbnailShaderCache => &[CleanerBadge::SafeToClean],
            Self::WindowsUpdateCache => &[CleanerBadge::ReviewFirst, CleanerBadge::AdminRequired],
            Self::RecycleBin => &[CleanerBadge::ReviewFirst],
            Self::BrowserCaches => &[CleanerBadge::OptIn, CleanerBadge::SafeToClean],
            Self::DevPackageCaches | Self::AppMediaCaches => &[CleanerBadge::OptIn],
        }
    }

    pub const fn i18n_name_key(self) -> &'static str {
        match self {
            Self::AltairInternalCache => "cleaner-cat-altair-name",
            Self::WingetTemp => "cleaner-cat-winget-name",
            Self::ScoopChocoCache => "cleaner-cat-scoop-choco-name",
            Self::OrphanedLeftovers => "cleaner-cat-orphans-name",
            Self::UserTemp => "cleaner-cat-user-temp-name",
            Self::SystemTemp => "cleaner-cat-sys-temp-name",
            Self::CrashDumpsWer => "cleaner-cat-crash-wer-name",
            Self::ThumbnailShaderCache => "cleaner-cat-thumb-shader-name",
            Self::WindowsUpdateCache => "cleaner-cat-win-update-name",
            Self::RecycleBin => "cleaner-cat-recycle-name",
            Self::BrowserCaches => "cleaner-cat-browser-name",
            Self::DevPackageCaches => "cleaner-cat-dev-name",
            Self::AppMediaCaches => "cleaner-cat-media-name",
        }
    }

    pub const fn i18n_desc_key(self) -> &'static str {
        match self {
            Self::AltairInternalCache => "cleaner-cat-altair-desc",
            Self::WingetTemp => "cleaner-cat-winget-desc",
            Self::ScoopChocoCache => "cleaner-cat-scoop-choco-desc",
            Self::OrphanedLeftovers => "cleaner-cat-orphans-desc",
            Self::UserTemp => "cleaner-cat-user-temp-desc",
            Self::SystemTemp => "cleaner-cat-sys-temp-desc",
            Self::CrashDumpsWer => "cleaner-cat-crash-wer-desc",
            Self::ThumbnailShaderCache => "cleaner-cat-thumb-shader-desc",
            Self::WindowsUpdateCache => "cleaner-cat-win-update-desc",
            Self::RecycleBin => "cleaner-cat-recycle-desc",
            Self::BrowserCaches => "cleaner-cat-browser-desc",
            Self::DevPackageCaches => "cleaner-cat-dev-desc",
            Self::AppMediaCaches => "cleaner-cat-media-desc",
        }
    }

    /// Categories that require or may require UAC elevation for some or all items.
    pub const fn can_require_admin(self) -> bool {
        matches!(
            self,
            Self::OrphanedLeftovers
                | Self::SystemTemp
                | Self::CrashDumpsWer
                | Self::WindowsUpdateCache
        )
    }

    /// Whether the category applies the 24h file age filter during scanning.
    pub const fn applies_age_filter(self) -> bool {
        !matches!(
            self,
            Self::RecycleBin | Self::OrphanedLeftovers | Self::WindowsUpdateCache
        )
    }

    pub fn categories_in_tier(tier: CleanerTier) -> impl Iterator<Item = Self> {
        Self::ALL.iter().copied().filter(move |c| c.tier() == tier)
    }
}

/// A single inspectable, selectable file or directory discovered during a Cleaner scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanerItem {
    pub id: String,
    pub category: CleanerCategoryId,
    pub label: String,
    pub path: Option<PathBuf>,
    pub size_bytes: u64,
    pub file_count: u64,
    pub requires_admin: bool,
    pub is_recycle_bin: bool,
    pub is_running_skipped: bool,
    pub running_app: Option<String>,
    pub selected: bool,
    pub note: Option<String>,
}

/// Aggregated scan result for one cleaner category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanerCategoryScan {
    pub id: CleanerCategoryId,
    pub items: Vec<CleanerItem>,
    pub total_bytes: u64,
    pub total_files: u64,
    pub skipped_recent_count: u64,
    pub skipped_recent_bytes: u64,
    pub truncated_items: usize,
    pub running_apps_skipped: Vec<String>,
    pub unavailable_reason: Option<String>,
}

impl CleanerCategoryScan {
    pub fn empty(id: CleanerCategoryId) -> Self {
        Self {
            id,
            items: Vec::new(),
            total_bytes: 0,
            total_files: 0,
            skipped_recent_count: 0,
            skipped_recent_bytes: 0,
            truncated_items: 0,
            running_apps_skipped: Vec::new(),
            unavailable_reason: None,
        }
    }

    pub fn selectable_items_count(&self) -> usize {
        self.items.iter().filter(|i| !i.is_running_skipped).count()
    }

    pub fn selected_items_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| i.selected && !i.is_running_skipped)
            .count()
    }

    pub fn selected_bytes(&self) -> u64 {
        self.items
            .iter()
            .filter(|i| i.selected && !i.is_running_skipped)
            .map(|i| i.size_bytes)
            .sum()
    }

    pub fn selected_requires_admin(&self) -> bool {
        self.items
            .iter()
            .any(|i| i.selected && !i.is_running_skipped && i.requires_admin)
    }

    pub fn all_selected(&self) -> bool {
        let total = self.selectable_items_count();
        total > 0 && self.selected_items_count() == total
    }

    pub fn partially_selected(&self) -> bool {
        let sel = self.selected_items_count();
        sel > 0 && sel < self.selectable_items_count()
    }

    pub fn set_all_selected(&mut self, selected: bool) {
        for item in &mut self.items {
            if !item.is_running_skipped {
                item.selected = selected;
            }
        }
    }
}

/// Complete report returned by a manual Cleaner scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanerScanReport {
    pub scanned_at: DateTime<Utc>,
    pub age_filter_hours: u64,
    pub categories: Vec<CleanerCategoryScan>,
    pub scan_duration_ms: u64,
}

impl CleanerScanReport {
    pub fn category(&self, id: CleanerCategoryId) -> Option<&CleanerCategoryScan> {
        self.categories.iter().find(|c| c.id == id)
    }

    pub fn category_mut(&mut self, id: CleanerCategoryId) -> Option<&mut CleanerCategoryScan> {
        self.categories.iter_mut().find(|c| c.id == id)
    }

    pub fn total_reclaimable_bytes(&self) -> u64 {
        self.categories
            .iter()
            .flat_map(|c| c.items.iter())
            .filter(|i| !i.is_running_skipped)
            .map(|i| i.size_bytes)
            .sum()
    }

    pub fn selected_bytes(&self) -> u64 {
        self.categories.iter().map(|c| c.selected_bytes()).sum()
    }

    pub fn selected_item_count(&self) -> usize {
        self.categories
            .iter()
            .map(|c| c.selected_items_count())
            .sum()
    }

    pub fn selected_file_count(&self) -> u64 {
        self.categories
            .iter()
            .flat_map(|c| c.items.iter())
            .filter(|i| i.selected && !i.is_running_skipped)
            .map(|i| i.file_count)
            .sum()
    }

    pub fn selected_requires_admin(&self) -> bool {
        self.categories.iter().any(|c| c.selected_requires_admin())
    }

    pub fn tier_reclaimable_bytes(&self, tier: CleanerTier) -> u64 {
        self.categories
            .iter()
            .filter(|c| c.id.tier() == tier)
            .flat_map(|c| c.items.iter())
            .filter(|i| !i.is_running_skipped)
            .map(|i| i.size_bytes)
            .sum()
    }

    pub fn tier_selected_count(&self, tier: CleanerTier) -> usize {
        self.categories
            .iter()
            .filter(|c| c.id.tier() == tier)
            .map(|c| c.selected_items_count())
            .sum()
    }

    pub fn select_all(&mut self, selected: bool) {
        for cat in &mut self.categories {
            cat.set_all_selected(selected);
        }
    }

    pub fn select_tier(&mut self, tier: CleanerTier, selected: bool) {
        for cat in &mut self.categories {
            if cat.id.tier() == tier {
                cat.set_all_selected(selected);
            }
        }
    }

    pub fn select_safe_defaults(&mut self) {
        for cat in &mut self.categories {
            let def = cat.id.default_checked();
            for item in &mut cat.items {
                if !item.is_running_skipped {
                    // Never auto-select admin-required items inside partial-admin categories
                    item.selected = def && !item.requires_admin;
                }
            }
        }
    }

    pub fn toggle_category(&mut self, id: CleanerCategoryId) {
        if let Some(cat) = self.category_mut(id) {
            let target = !cat.all_selected();
            cat.set_all_selected(target);
        }
    }

    pub fn toggle_item(&mut self, id: CleanerCategoryId, item_id: &str) {
        if let Some(cat) = self.category_mut(id)
            && let Some(item) = cat.items.iter_mut().find(|i| i.id == item_id)
            && !item.is_running_skipped
        {
            item.selected = !item.selected;
        }
    }

    pub fn selected_items(&self) -> Vec<CleanerItem> {
        self.categories
            .iter()
            .flat_map(|c| c.items.iter())
            .filter(|i| i.selected && !i.is_running_skipped)
            .cloned()
            .collect()
    }
}

/// Summary row inside a saved local cleanup receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanerReceiptEntry {
    pub category: CleanerCategoryId,
    pub label: String,
    pub path: Option<PathBuf>,
    pub reclaimed_bytes: u64,
    pub deleted_files: u64,
    pub skipped_locked: u64,
    #[serde(default)]
    pub skipped_recent: u64,
    #[serde(default)]
    pub skipped_missing: u64,
    #[serde(default)]
    pub blocked_safety: u64,
    #[serde(default)]
    pub failed_access_denied: u64,
    #[serde(default)]
    pub failed_io: u64,
    #[serde(default)]
    pub moved_to_recycle_bin: bool,
    pub status: String,
}

/// Persistent local receipt summarizing a single manual cleanup run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanerReceipt {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub age_filter_hours: u64,
    pub deleted_items: u64,
    pub deleted_files: u64,
    pub reclaimed_bytes: u64,
    pub skipped_locked: u64,
    pub skipped_recent: u64,
    #[serde(default)]
    pub skipped_missing: u64,
    #[serde(default)]
    pub blocked_safety: u64,
    #[serde(default)]
    pub failed_access_denied: u64,
    #[serde(default)]
    pub failed_io: u64,
    pub failed_count: u64,
    pub used_elevation: bool,
    #[serde(default)]
    pub used_recycle_bin: bool,
    pub entries: Vec<CleanerReceiptEntry>,
    pub errors: Vec<String>,
}

/// Formats byte counts cleanly for UI labels (`0 B`, `12.4 KB`, `348.2 MB`, `2.15 GB`).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let b = bytes as f64;
    if bytes == 0 {
        "0 B".to_string()
    } else if b < KB {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else if b < TB {
        format!("{:.2} GB", b / GB)
    } else {
        format!("{:.2} TB", b / TB)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(id: &str, cat: CleanerCategoryId, size: u64, admin: bool) -> CleanerItem {
        CleanerItem {
            id: id.to_string(),
            category: cat,
            label: id.to_string(),
            path: Some(PathBuf::from(format!(r"C:\Temp\{id}"))),
            size_bytes: size,
            file_count: 1,
            requires_admin: admin,
            is_recycle_bin: false,
            is_running_skipped: false,
            running_app: None,
            selected: cat.default_checked() && !admin,
            note: None,
        }
    }

    #[test]
    fn formats_bytes_human_readably() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
    }

    #[test]
    fn category_roundtrip_and_selection_helpers() {
        for id in CleanerCategoryId::ALL {
            assert_eq!(CleanerCategoryId::parse(id.as_str()), Some(*id));
            assert!(!id.badges().is_empty());
        }

        let mut user_temp = CleanerCategoryScan::empty(CleanerCategoryId::UserTemp);
        user_temp
            .items
            .push(sample_item("a", CleanerCategoryId::UserTemp, 1000, false));
        let mut sys_temp = CleanerCategoryScan::empty(CleanerCategoryId::SystemTemp);
        sys_temp
            .items
            .push(sample_item("b", CleanerCategoryId::SystemTemp, 4000, true));

        let mut running = sample_item("chrome", CleanerCategoryId::BrowserCaches, 9000, false);
        running.is_running_skipped = true;
        running.selected = false;
        let mut browser = CleanerCategoryScan::empty(CleanerCategoryId::BrowserCaches);
        browser.items.push(running);

        let mut report = CleanerScanReport {
            scanned_at: Utc::now(),
            age_filter_hours: DEFAULT_CLEANER_AGE_HOURS,
            categories: vec![user_temp, sys_temp, browser],
            scan_duration_ms: 12,
        };

        // Running-skipped items are never counted as reclaimable or selected
        assert_eq!(report.total_reclaimable_bytes(), 5000);
        assert_eq!(report.selected_bytes(), 1000);
        assert!(!report.selected_requires_admin());

        report.select_all(true);
        assert_eq!(report.selected_item_count(), 2);
        assert!(report.selected_requires_admin());
        assert_eq!(report.selected_bytes(), 5000);

        report.select_safe_defaults();
        assert_eq!(report.selected_item_count(), 1);
        assert!(!report.selected_requires_admin());

        report.toggle_item(CleanerCategoryId::UserTemp, "a");
        assert_eq!(report.selected_item_count(), 0);
    }

    #[test]
    fn legacy_receipt_deserializes_with_defaults() {
        let legacy_json = r#"{
            "id": "clean-1",
            "timestamp": "2026-12-01T00:00:00Z",
            "age_filter_hours": 24,
            "deleted_items": 1,
            "deleted_files": 3,
            "reclaimed_bytes": 1024,
            "skipped_locked": 1,
            "skipped_recent": 0,
            "failed_count": 0,
            "used_elevation": false,
            "entries": [{
                "category": "user_temp",
                "label": "Temp",
                "path": null,
                "reclaimed_bytes": 1024,
                "deleted_files": 3,
                "skipped_locked": 1,
                "status": "partial"
            }],
            "errors": []
        }"#;
        let parsed: CleanerReceipt = serde_json::from_str(legacy_json).unwrap();
        assert!(!parsed.used_recycle_bin);
        assert_eq!(parsed.skipped_missing, 0);
        assert_eq!(parsed.blocked_safety, 0);
        assert_eq!(parsed.failed_access_denied, 0);
        assert_eq!(parsed.failed_io, 0);
        assert!(!parsed.entries[0].moved_to_recycle_bin);
        assert_eq!(parsed.entries[0].skipped_recent, 0);
    }
}
