use crate::models::{BadgeKind, StarterPack};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Localized text fields for an externalized category.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CategoryLocaleText {
    pub display_name: Option<String>,
    pub short_name: Option<String>,
    pub description: Option<String>,
}

/// Externalizable category definition loaded from remote `catalog.sqlite` `meta.categories_json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryMeta {
    pub slug: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default = "default_category_icon")]
    pub icon: String,
    #[serde(default)]
    pub order: u32,
    #[serde(default)]
    pub quick_discover: bool,
    pub display_name: String,
    pub short_name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub i18n: BTreeMap<String, CategoryLocaleText>,
}

fn default_category_icon() -> String {
    "folder".to_string()
}

/// Localized text fields for an externalized Discover collection rail.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CollectionLocaleText {
    pub title: Option<String>,
    pub subtitle: Option<String>,
}

/// Externalizable Discover rail / spotlight collection definition loaded from
/// `meta.discover_collections_json` with compiled fallback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoverCollectionMeta {
    pub id: String,
    #[serde(default)]
    pub order: u32,
    #[serde(default = "default_max_items")]
    pub max_items: usize,
    #[serde(default = "default_collection_icon")]
    pub icon: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub priority_slugs: Vec<String>,
    #[serde(default)]
    pub category_slugs: Vec<String>,
    #[serde(default)]
    pub required_badges: Vec<BadgeKind>,
    #[serde(default = "default_true")]
    pub backfill_from_curated: bool,
    #[serde(default)]
    pub i18n: BTreeMap<String, CollectionLocaleText>,
}

const fn default_max_items() -> usize {
    6
}

fn default_collection_icon() -> String {
    "sparkles".to_string()
}

const fn default_true() -> bool {
    true
}

/// Localized text overrides for a Starter Pack (`meta.starter_packs_i18n_json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StarterPackLocaleText {
    pub name: Option<String>,
    pub tagline: Option<String>,
    pub description: Option<String>,
}

pub type StarterPackI18nMap = BTreeMap<String, BTreeMap<String, StarterPackLocaleText>>;

/// Active catalog taxonomy loaded from remote `catalog.sqlite` `meta.*` metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogTaxonomy {
    pub categories: Vec<CategoryMeta>,
    pub discover_collections: Vec<DiscoverCollectionMeta>,
    pub starter_packs_i18n: StarterPackI18nMap,
    alias_to_canonical: HashMap<String, String>,
}

impl CatalogTaxonomy {
    /// Builds a taxonomy from remote SQLite `meta.*` JSON strings.
    /// Sections that are missing or invalid stay empty so the UI can prompt for a catalog sync.
    pub fn from_meta_json(
        categories_json: Option<&str>,
        collections_json: Option<&str>,
        packs_i18n_json: Option<&str>,
    ) -> Self {
        let mut taxonomy = Self::default();

        if let Some(raw) = categories_json.map(str::trim).filter(|s| !s.is_empty())
            && let Ok(mut parsed) = serde_json::from_str::<Vec<CategoryMeta>>(raw)
            && !parsed.is_empty()
        {
            parsed.sort_by_key(|c| c.order);
            taxonomy.categories = parsed;
        }

        if let Some(raw) = collections_json.map(str::trim).filter(|s| !s.is_empty())
            && let Ok(mut parsed) = serde_json::from_str::<Vec<DiscoverCollectionMeta>>(raw)
            && !parsed.is_empty()
        {
            parsed.sort_by_key(|c| c.order);
            taxonomy.discover_collections = parsed;
        }

        if let Some(raw) = packs_i18n_json.map(str::trim).filter(|s| !s.is_empty())
            && let Ok(parsed) = serde_json::from_str::<StarterPackI18nMap>(raw)
            && !parsed.is_empty()
        {
            taxonomy.starter_packs_i18n = parsed;
        }

        taxonomy.rebuild_alias_index();
        taxonomy
    }

    fn rebuild_alias_index(&mut self) {
        self.alias_to_canonical.clear();
        for cat in &self.categories {
            let canon = cat.slug.trim().to_ascii_lowercase();
            self.alias_to_canonical.insert(canon.clone(), canon.clone());
            for alias in &cat.aliases {
                self.alias_to_canonical
                    .insert(alias.trim().to_ascii_lowercase(), canon.clone());
            }
        }
    }

    /// Resolves any category slug or legacy alias into its canonical lowercase slug.
    pub fn canonical_category_slug(&self, raw: &str) -> String {
        let lower = raw.trim().to_ascii_lowercase();
        self.alias_to_canonical
            .get(&lower)
            .cloned()
            .unwrap_or(lower)
    }

    /// Looks up category metadata by canonical slug or alias.
    pub fn category(&self, slug_or_alias: &str) -> Option<&CategoryMeta> {
        let canon = self.canonical_category_slug(slug_or_alias);
        self.categories
            .iter()
            .find(|c| c.slug.eq_ignore_ascii_case(&canon))
    }

    /// Returns categories flagged for Discover quick chips in canonical order.
    pub fn quick_categories(&self) -> Vec<&CategoryMeta> {
        let mut quick: Vec<&CategoryMeta> = self
            .categories
            .iter()
            .filter(|c| c.quick_discover)
            .collect();
        if quick.is_empty() {
            quick = self.categories.iter().take(10).collect();
        }
        quick
    }

    /// Resolves localized category display name with fallback:
    /// active locale -> catalog `en-US` -> humanized slug.
    pub fn localized_category_display(&self, slug_or_alias: &str, locale: &str) -> String {
        let canon = self.canonical_category_slug(slug_or_alias);
        if let Some(cat) = self.category(&canon) {
            if let Some(t) = pick_locale_entry(&cat.i18n, locale)
                .and_then(|e| non_empty(e.display_name.as_deref()))
            {
                return t.to_string();
            }
            if !cat.display_name.trim().is_empty() {
                return cat.display_name.clone();
            }
        }
        humanize_slug(&canon)
    }

    /// Resolves localized short chip name for a category.
    pub fn localized_category_short(&self, slug_or_alias: &str, locale: &str) -> String {
        let canon = self.canonical_category_slug(slug_or_alias);
        if let Some(cat) = self.category(&canon) {
            if let Some(t) = pick_locale_entry(&cat.i18n, locale)
                .and_then(|e| non_empty(e.short_name.as_deref()))
            {
                return t.to_string();
            }
            if !cat.short_name.trim().is_empty() {
                return cat.short_name.clone();
            }
        }
        humanize_slug(&canon)
    }

    /// Resolves localized category description.
    pub fn localized_category_description(&self, slug_or_alias: &str, locale: &str) -> String {
        let canon = self.canonical_category_slug(slug_or_alias);
        if let Some(cat) = self.category(&canon) {
            if let Some(t) = pick_locale_entry(&cat.i18n, locale)
                .and_then(|e| non_empty(e.description.as_deref()))
            {
                return t.to_string();
            }
            if !cat.description.trim().is_empty() {
                return cat.description.clone();
            }
        }
        String::new()
    }

    /// Resolves localized title for a Discover collection rail.
    pub fn localized_collection_title(&self, col: &DiscoverCollectionMeta, locale: &str) -> String {
        if let Some(t) =
            pick_locale_entry(&col.i18n, locale).and_then(|e| non_empty(e.title.as_deref()))
        {
            return t.to_string();
        }
        col.title.clone()
    }

    /// Resolves localized subtitle for a Discover collection rail.
    pub fn localized_collection_subtitle(
        &self,
        col: &DiscoverCollectionMeta,
        locale: &str,
    ) -> String {
        if let Some(t) =
            pick_locale_entry(&col.i18n, locale).and_then(|e| non_empty(e.subtitle.as_deref()))
        {
            return t.to_string();
        }
        col.subtitle.clone()
    }

    /// Resolves localized Starter Pack name with fallback to catalog English.
    pub fn localized_pack_name(&self, pack: &StarterPack, locale: &str) -> String {
        self.starter_packs_i18n
            .get(&pack.slug)
            .and_then(|m| pick_locale_entry(m, locale))
            .and_then(|e| non_empty(e.name.as_deref()))
            .map(str::to_string)
            .unwrap_or_else(|| pack.name.clone())
    }

    /// Resolves localized Starter Pack tagline.
    pub fn localized_pack_tagline(&self, pack: &StarterPack, locale: &str) -> String {
        self.starter_packs_i18n
            .get(&pack.slug)
            .and_then(|m| pick_locale_entry(m, locale))
            .and_then(|e| non_empty(e.tagline.as_deref()))
            .map(str::to_string)
            .unwrap_or_else(|| pack.tagline.clone())
    }

    /// Resolves localized Starter Pack description.
    pub fn localized_pack_description(&self, pack: &StarterPack, locale: &str) -> String {
        self.starter_packs_i18n
            .get(&pack.slug)
            .and_then(|m| pick_locale_entry(m, locale))
            .and_then(|e| non_empty(e.description.as_deref()))
            .map(str::to_string)
            .unwrap_or_else(|| pack.description.clone())
    }
}

fn non_empty(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|v| !v.is_empty())
}

fn pick_locale_entry<'a, T>(map: &'a BTreeMap<String, T>, locale: &str) -> Option<&'a T> {
    let trimmed = locale.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("en-us")
        || trimmed.eq_ignore_ascii_case("en")
    {
        return None;
    }
    if let Some(exact) = map
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(trimmed))
        .map(|(_, v)| v)
    {
        return Some(exact);
    }
    let base = trimmed.split(['-', '_']).next().unwrap_or(trimmed);
    map.iter()
        .find(|(k, _)| {
            k.eq_ignore_ascii_case(base)
                || k.split(['-', '_'])
                    .next()
                    .is_some_and(|kb| kb.eq_ignore_ascii_case(base))
        })
        .map(|(_, v)| v)
}

fn humanize_slug(slug: &str) -> String {
    slug.split('-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_taxonomy_is_empty_until_remote_catalog_sync() {
        let tax = CatalogTaxonomy::default();
        assert!(tax.categories.is_empty());
        assert!(tax.discover_collections.is_empty());
        assert!(tax.starter_packs_i18n.is_empty());
        assert_eq!(tax.canonical_category_slug("Browsers"), "browsers");
        assert_eq!(
            tax.localized_category_display("brand-new-slug", "fr-FR"),
            "Brand New Slug"
        );
    }

    #[test]
    fn taxonomy_remote_metadata_and_locale_fallback() {
        let remote_cats = r#"[
            {
                "slug": "retro-tools",
                "aliases": ["classic-tools"],
                "icon": "wrench",
                "order": 200,
                "quick_discover": true,
                "display_name": "Retro Utilities",
                "short_name": "Retro",
                "description": "Classic tools",
                "i18n": {
                    "es-ES": { "display_name": "Utilidades Retro", "short_name": "Retro" }
                }
            },
            {
                "slug": "browsers",
                "aliases": [],
                "icon": "globe",
                "order": 1,
                "quick_discover": true,
                "display_name": "Browsers & Privacy",
                "short_name": "Browsers",
                "description": "",
                "i18n": {
                    "de-DE": { "display_name": "Browser & Datenschutz" }
                }
            }
        ]"#;
        let tax = CatalogTaxonomy::from_meta_json(Some(remote_cats), None, None);
        assert_eq!(tax.categories[0].slug, "browsers");
        assert_eq!(tax.canonical_category_slug("classic-tools"), "retro-tools");
        assert_eq!(
            tax.localized_category_display("retro-tools", "es-ES"),
            "Utilidades Retro"
        );
        assert_eq!(
            tax.localized_category_display("retro-tools", "es-MX"),
            "Utilidades Retro"
        );
        // Missing de-DE falls back to catalog en-US display_name
        assert_eq!(
            tax.localized_category_display("retro-tools", "de-DE"),
            "Retro Utilities"
        );
        assert_eq!(
            tax.localized_category_display("browsers", "de-DE"),
            "Browser & Datenschutz"
        );
        // Unknown slug falls back cleanly
        assert_eq!(
            tax.localized_category_display("brand-new-slug", "fr-FR"),
            "Brand New Slug"
        );
    }
}
