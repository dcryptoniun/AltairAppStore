//! Pure domain models for Altair's True App Storage Footprint tracker.

use serde::{Deserialize, Serialize};

/// Cache freshness TTL for persisted app footprint rows (24 hours).
pub const FOOTPRINT_CACHE_TTL_SECS: i64 = 24 * 60 * 60;

/// Absolute reclaimable-cache threshold (`250 MiB`) that flags an app as having a large cache.
pub const LARGE_CACHE_BYTES_THRESHOLD: u64 = 250 * 1024 * 1024;

/// Relative reclaimable-cache share (`30%`) that flags an app as having a large cache.
pub const LARGE_CACHE_PERCENT_THRESHOLD: u64 = 30;

/// Non-overlapping storage bucket assigned to every attributed folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FootprintBucket {
    Install,
    UserData,
    Cache,
}

impl FootprintBucket {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::UserData => "user_data",
            Self::Cache => "cache",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Install => "App Binaries",
            Self::UserData => "User Data",
            Self::Cache => "Cache & Temp",
        }
    }
}

/// Overall attribution confidence level stored in `app_footprint_cache`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FootprintConfidence {
    Exact,
    High,
    Partial,
}

impl FootprintConfidence {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::High => "high",
            Self::Partial => "partial",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "exact" => Self::Exact,
            "partial" => Self::Partial,
            _ => Self::High,
        }
    }
}

/// A single directory attributed to an installed application's footprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributedPath {
    pub path: String,
    pub bucket: FootprintBucket,
    pub bytes: u64,
    /// `"exact"` or `"matched"`.
    pub confidence: String,
    #[serde(default)]
    pub access_denied: bool,
}

/// Three-bucket storage footprint snapshot for one installed application.
///
/// Always maintains `total_bytes() == install_bytes + data_bytes + cache_bytes` with zero
/// double-counting across nested paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppFootprint {
    pub app_id: String,
    #[serde(default)]
    pub provider: String,
    pub install_bytes: u64,
    pub data_bytes: u64,
    pub cache_bytes: u64,
    #[serde(default = "default_confidence")]
    pub confidence: FootprintConfidence,
    #[serde(default)]
    pub partial_access: bool,
    #[serde(default)]
    pub paths: Vec<AttributedPath>,
    /// Fuzzy/ambiguous folders shown for inspection only — **never** included in totals.
    #[serde(default)]
    pub possibly_related: Vec<String>,
    pub scanned_at: i64,
}

fn default_confidence() -> FootprintConfidence {
    FootprintConfidence::High
}

impl AppFootprint {
    pub const fn total_bytes(&self) -> u64 {
        self.install_bytes
            .saturating_add(self.data_bytes)
            .saturating_add(self.cache_bytes)
    }

    /// Returns `true` when the app's rebuildable cache exceeds `250 MiB` or `30%` of total size.
    pub const fn has_large_cache(&self) -> bool {
        if self.cache_bytes == 0 {
            return false;
        }
        if self.cache_bytes > LARGE_CACHE_BYTES_THRESHOLD {
            return true;
        }
        let total = self.total_bytes();
        // Require at least 16 MiB cache before flagging tiny apps purely by percentage.
        self.cache_bytes >= 16 * 1024 * 1024
            && total > 0
            && self.cache_bytes.saturating_mul(100)
                > total.saturating_mul(LARGE_CACHE_PERCENT_THRESHOLD)
    }

    /// Returns `true` when `now_unix - scanned_at` exceeds the 24-hour TTL.
    pub const fn is_stale(&self, now_unix: i64) -> bool {
        now_unix.saturating_sub(self.scanned_at) >= FOOTPRINT_CACHE_TTL_SECS
    }

    /// Computes `(install_pct, data_pct, cache_pct)` as fractions in `0.0..=1.0`.
    pub fn bucket_fractions(&self) -> (f32, f32, f32) {
        let total = self.total_bytes();
        if total == 0 {
            return (0.0, 0.0, 0.0);
        }
        let t = total as f64;
        (
            (self.install_bytes as f64 / t) as f32,
            (self.data_bytes as f64 / t) as f32,
            (self.cache_bytes as f64 / t) as f32,
        )
    }

    /// Returns strictly the `Cache` bucket paths eligible for scoped cache cleaning.
    pub fn cache_paths(&self) -> Vec<String> {
        self.paths
            .iter()
            .filter(|p| p.bucket == FootprintBucket::Cache && !p.access_denied)
            .map(|p| p.path.clone())
            .collect()
    }
}

/// Aggregate summary displayed in the Library header strip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FootprintSummary {
    pub app_count: usize,
    pub scanned_count: usize,
    pub total_bytes: u64,
    pub cache_bytes: u64,
    pub large_cache_count: usize,
}

impl FootprintSummary {
    pub fn compute<'a>(
        app_ids: impl IntoIterator<Item = &'a str>,
        lookup: impl Fn(&str) -> Option<&'a AppFootprint>,
        fallback_kb: impl Fn(&str) -> Option<u64>,
    ) -> Self {
        let mut s = Self::default();
        for id in app_ids {
            s.app_count += 1;
            if let Some(fp) = lookup(id) {
                s.scanned_count += 1;
                s.total_bytes = s.total_bytes.saturating_add(fp.total_bytes());
                s.cache_bytes = s.cache_bytes.saturating_add(fp.cache_bytes);
                if fp.has_large_cache() {
                    s.large_cache_count += 1;
                }
            } else if let Some(kb) = fallback_kb(id) {
                s.total_bytes = s.total_bytes.saturating_add(kb.saturating_mul(1024));
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_and_bloat_thresholds() {
        let fp = AppFootprint {
            app_id: "Discord.Discord".into(),
            provider: "winget".into(),
            install_bytes: 300 * 1024 * 1024,
            data_bytes: 200 * 1024 * 1024,
            cache_bytes: 600 * 1024 * 1024,
            confidence: FootprintConfidence::Exact,
            partial_access: false,
            paths: vec![],
            possibly_related: vec![],
            scanned_at: 1_000,
        };
        assert_eq!(fp.total_bytes(), 1_100 * 1024 * 1024);
        assert!(fp.has_large_cache());
        assert!(!fp.is_stale(1_000 + FOOTPRINT_CACHE_TTL_SECS - 1));
        assert!(fp.is_stale(1_000 + FOOTPRINT_CACHE_TTL_SECS));

        let small_app = AppFootprint {
            app_id: "Tiny.Tool".into(),
            provider: "scoop".into(),
            install_bytes: 1_024 * 1024,
            data_bytes: 100 * 1024,
            cache_bytes: 1_024 * 1024,
            confidence: FootprintConfidence::Exact,
            partial_access: false,
            paths: vec![],
            possibly_related: vec![],
            scanned_at: 1_000,
        };
        assert!(!small_app.has_large_cache());
    }

    #[test]
    fn summary_uses_cache_and_fallback() {
        let fp = AppFootprint {
            app_id: "a".into(),
            provider: "winget".into(),
            install_bytes: 1000,
            data_bytes: 500,
            cache_bytes: 300 * 1024 * 1024,
            confidence: FootprintConfidence::High,
            partial_access: false,
            paths: vec![],
            possibly_related: vec![],
            scanned_at: 10,
        };
        let sum = FootprintSummary::compute(
            ["a", "b"],
            |id| (id == "a").then_some(&fp),
            |id| (id == "b").then_some(50),
        );
        assert_eq!(sum.app_count, 2);
        assert_eq!(sum.scanned_count, 1);
        assert_eq!(sum.large_cache_count, 1);
        assert_eq!(sum.total_bytes, fp.total_bytes() + 50 * 1024);
        assert_eq!(sum.cache_bytes, 300 * 1024 * 1024);
    }
}
