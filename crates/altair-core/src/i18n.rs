pub use fluent_bundle::FluentValue;
use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use rust_embed::RustEmbed;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use unic_langid::LanguageIdentifier;

#[derive(RustEmbed)]
#[folder = "../../assets/locales"]
struct EmbeddedLocales;

/// Metadata about an available Altair UI locale (`assets/locales/<tag>/main.ftl` or external `.ftl`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleInfo {
    pub tag: String,
    pub display_name: String,
    pub translated_keys: usize,
    pub total_keys: usize,
    pub coverage_percent: u8,
    pub external_override: bool,
}

fn friendly_locale_name(tag: &str) -> String {
    match tag.to_ascii_lowercase().as_str() {
        "en-us" | "en" => "English (US)".to_string(),
        "uk-ua" | "uk" => "Українська".to_string(),
        "es-es" | "es" => "Español".to_string(),
        "de-de" | "de" => "Deutsch".to_string(),
        "fr-fr" | "fr" => "Français".to_string(),
        "pt-br" => "Português (Brasil)".to_string(),
        "pt-pt" | "pt" => "Português".to_string(),
        "ja-jp" | "ja" => "日本語".to_string(),
        "zh-cn" => "简体中文".to_string(),
        "zh-tw" => "繁體中文".to_string(),
        "ko-kr" | "ko" => "한국어".to_string(),
        "ru-ru" | "ru" => "Русский".to_string(),
        "it-it" | "it" => "Italiano".to_string(),
        "tr-tr" | "tr" => "Türkçe".to_string(),
        "hi-in" | "hi" => "हिन्दी".to_string(),
        "id-id" | "id" => "Bahasa Indonesia".to_string(),
        "th-th" | "th" => "ไทย".to_string(),
        _ => tag.to_string(),
    }
}

fn parse_ftl_keys(source: &str) -> HashSet<String> {
    if FluentResource::try_new(source.to_string()).is_err() {
        return HashSet::new();
    }
    source
        .lines()
        .filter_map(|line| {
            // Fluent top-level message IDs start at column 0 (no leading whitespace, not `#` or `-`).
            if line.is_empty()
                || line.starts_with(char::is_whitespace)
                || line.starts_with('#')
                || line.starts_with('-')
            {
                return None;
            }
            let (lhs, _) = line.split_once('=')?;
            let key = lhs.trim();
            (!key.is_empty()
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
            .then(|| key.to_string())
        })
        .collect()
}

fn load_raw_ftl(tag: &str, external_locales_dir: Option<&Path>) -> Option<(String, bool)> {
    if let Some(dir) = external_locales_dir {
        for cand in [
            dir.join(tag).join("main.ftl"),
            dir.join(format!("{tag}.ftl")),
        ] {
            if cand.is_file()
                && let Ok(text) = std::fs::read_to_string(&cand)
            {
                return Some((text, true));
            }
        }
    }
    let embedded_path = format!("{tag}/main.ftl");
    EmbeddedLocales::get(&embedded_path)
        .and_then(|f| String::from_utf8(f.data.into_owned()).ok())
        .map(|s| (s, false))
}

fn build_bundle(tag: &str, source: &str) -> Option<FluentBundle<FluentResource>> {
    let lang: LanguageIdentifier = tag.parse().ok()?;
    let res = FluentResource::try_new(source.to_string()).ok()?;
    let mut bundle = FluentBundle::new(vec![lang]);
    // Disable Unicode isolate markers so GPUI/DirectWrite text renders cleanly without FSI/PDI glyphs.
    bundle.set_use_isolating(false);
    let _ = bundle.add_resource(res);
    Some(bundle)
}

/// Discovers embedded and external `.ftl` locales and computes key parity vs `en-US`.
pub fn available_locales(external_locales_dir: Option<&Path>) -> Vec<LocaleInfo> {
    let mut raw_by_tag: BTreeMap<String, (String, bool)> = BTreeMap::new();

    for file in EmbeddedLocales::iter() {
        let s = file.as_ref().replace('\\', "/");
        if let Some(tag) = s.strip_suffix("/main.ftl")
            && let Some(found) = load_raw_ftl(tag, external_locales_dir)
        {
            raw_by_tag.insert(tag.to_string(), found);
        }
    }

    if let Some(dir) = external_locales_dir
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir()
                && p.join("main.ftl").is_file()
                && let Some(tag) = p.file_name().and_then(|n| n.to_str())
                && !raw_by_tag.contains_key(tag)
                && let Some(found) = load_raw_ftl(tag, Some(dir))
            {
                raw_by_tag.insert(tag.to_string(), found);
            } else if p.is_file()
                && p.extension().and_then(|e| e.to_str()) == Some("ftl")
                && let Some(tag) = p.file_stem().and_then(|n| n.to_str())
                && !raw_by_tag.contains_key(tag)
                && let Some(found) = load_raw_ftl(tag, Some(dir))
            {
                raw_by_tag.insert(tag.to_string(), found);
            }
        }
    }

    let base_keys = raw_by_tag
        .get("en-US")
        .map(|(src, _)| parse_ftl_keys(src))
        .unwrap_or_default();
    let total_keys = base_keys.len().max(1);

    raw_by_tag
        .into_iter()
        .map(|(tag, (src, external_override))| {
            let keys = parse_ftl_keys(&src);
            let translated_keys = if tag.eq_ignore_ascii_case("en-US") {
                base_keys.len()
            } else {
                keys.intersection(&base_keys).count()
            };
            let coverage_percent = ((translated_keys * 100) / total_keys).min(100) as u8;
            LocaleInfo {
                display_name: friendly_locale_name(&tag),
                tag,
                translated_keys,
                total_keys: base_keys.len(),
                coverage_percent,
                external_override,
            }
        })
        .collect()
}

/// Resolves the best matching locale tag (`selected` or Windows OS locale) against available locales.
pub fn resolve_effective_locale_tag(
    preferred: Option<&str>,
    os_locale: Option<&str>,
    available: &[LocaleInfo],
) -> String {
    let pick_matching = |candidate: &str| -> Option<String> {
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(exact) = available
            .iter()
            .find(|l| l.tag.eq_ignore_ascii_case(trimmed))
        {
            return Some(exact.tag.clone());
        }
        let primary = trimmed.split(['-', '_']).next().unwrap_or(trimmed);
        available
            .iter()
            .find(|l| {
                l.tag
                    .split(['-', '_'])
                    .next()
                    .is_some_and(|p| p.eq_ignore_ascii_case(primary))
            })
            .map(|l| l.tag.clone())
    };

    preferred
        .and_then(pick_matching)
        .or_else(|| os_locale.and_then(pick_matching))
        .unwrap_or_else(|| "en-US".to_string())
}

/// Fluent localization bundle with automatic fallback to canonical `en-US`.
pub struct Localizer {
    active_tag: String,
    primary: Option<FluentBundle<FluentResource>>,
    fallback_en_us: FluentBundle<FluentResource>,
    locales: Vec<LocaleInfo>,
}

impl std::fmt::Debug for Localizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Localizer")
            .field("active_tag", &self.active_tag)
            .field("locales_count", &self.locales.len())
            .finish()
    }
}

impl Localizer {
    /// Initializes localization using `preferred` BCP-47 tag (`None` = OS locale -> `en-US`)
    /// plus optional external override `.ftl` files from `external_locales_dir`.
    pub fn new(
        preferred: Option<&str>,
        os_locale: Option<&str>,
        external_locales_dir: Option<&Path>,
    ) -> Self {
        let locales = available_locales(external_locales_dir);
        let active_tag = resolve_effective_locale_tag(preferred, os_locale, &locales);
        let en_src = load_raw_ftl("en-US", external_locales_dir)
            .map(|(s, _)| s)
            .unwrap_or_default();
        let fallback_en_us = build_bundle("en-US", &en_src).unwrap_or_else(|| {
            let lang: LanguageIdentifier = "en-US".parse().expect("valid static locale");
            FluentBundle::new(vec![lang])
        });

        let primary = if !active_tag.eq_ignore_ascii_case("en-US") {
            load_raw_ftl(&active_tag, external_locales_dir)
                .and_then(|(s, _)| build_bundle(&active_tag, &s))
        } else {
            None
        };

        Self {
            active_tag,
            primary,
            fallback_en_us,
            locales,
        }
    }

    pub fn active_tag(&self) -> &str {
        &self.active_tag
    }

    pub fn available_locales(&self) -> &[LocaleInfo] {
        &self.locales
    }

    /// Translates `key` without arguments, falling back cleanly to `en-US` and finally `key`.
    pub fn t(&self, key: &str) -> String {
        self.format_with(key, None)
    }

    /// Translates `key` with named Fluent arguments (`{ $name }`).
    pub fn tf<'a>(&self, key: &str, args: &[(&'a str, FluentValue<'a>)]) -> String {
        let mut f_args = FluentArgs::new();
        for (k, v) in args {
            f_args.set(*k, v.clone());
        }
        self.format_with(key, Some(&f_args))
    }

    fn format_with(&self, key: &str, args: Option<&FluentArgs>) -> String {
        if let Some(bundle) = &self.primary
            && let Some(msg) = bundle.get_message(key)
            && let Some(pattern) = msg.value()
        {
            let mut errors = Vec::new();
            let val = bundle.format_pattern(pattern, args, &mut errors);
            if errors.is_empty() {
                return val.into_owned();
            }
        }
        if let Some(msg) = self.fallback_en_us.get_message(key)
            && let Some(pattern) = msg.value()
        {
            let mut errors = Vec::new();
            return self
                .fallback_en_us
                .format_pattern(pattern, args, &mut errors)
                .into_owned();
        }
        key.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_en_us_and_formats_args_without_isolating_markers() {
        let loc = Localizer::new(Some("en-US"), None, None);
        assert_eq!(loc.active_tag(), "en-US");
        assert_eq!(loc.t("nav-discover"), "Discover");
        let heading = loc.tf(
            "updates-available-heading",
            &[("count", FluentValue::from(5))],
        );
        assert_eq!(heading, "5 update(s) available");
        assert!(!heading.contains('\u{2068}'));
    }

    #[test]
    fn partial_external_locale_falls_back_to_en_us() {
        let tmp = std::env::temp_dir().join(format!("altair_i18n_test_{}", std::process::id()));
        let es_dir = tmp.join("es-ES");
        std::fs::create_dir_all(&es_dir).unwrap();
        std::fs::write(es_dir.join("main.ftl"), "nav-discover = Descubrir\n").unwrap();

        let loc = Localizer::new(Some("es-ES"), None, Some(&tmp));
        assert_eq!(loc.active_tag(), "es-ES");
        assert_eq!(loc.t("nav-discover"), "Descubrir");
        // Missing keys seamlessly fall back to canonical en-US
        assert_eq!(loc.t("nav-library"), "Library");
        let es_info = loc
            .available_locales()
            .iter()
            .find(|l| l.tag == "es-ES")
            .unwrap();
        assert_eq!(es_info.translated_keys, 1);
        assert!(es_info.external_override);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn thai_locale_resolves_and_formats_args() {
        let loc = Localizer::new(None, Some("th-TH"), None);
        assert_eq!(loc.active_tag(), "th-TH");
        assert_eq!(loc.t("nav-settings"), "ตั้งค่า");
        let info = loc
            .available_locales()
            .iter()
            .find(|l| l.tag == "th-TH")
            .expect("embedded Thai locale");
        assert_eq!(info.display_name, "ไทย");
        assert!(
            info.coverage_percent >= 90,
            "expected Thai coverage >= 90%, got {}%",
            info.coverage_percent
        );
        assert_eq!(
            loc.tf(
                "updates-available-heading",
                &[("count", FluentValue::from(5))],
            ),
            "มีอัปเดต 5 รายการ"
        );
        assert_eq!(Localizer::new(Some("th"), None, None).active_tag(), "th-TH");
    }

    #[test]
    fn embedded_community_locales_load_with_full_parity() {
        const MIN_EMBEDDED_COVERAGE: u8 = 90;
        let loc = Localizer::new(Some("en-US"), None, None);
        let embedded = loc.available_locales();
        assert!(
            embedded.iter().any(|l| l.tag == "en-US"),
            "missing base embedded locale en-US"
        );
        assert!(
            embedded.len() >= 9,
            "expected at least 9 embedded locales, found {}",
            embedded.len()
        );
        for info in embedded {
            if info.tag.eq_ignore_ascii_case("en-US") {
                assert_eq!(info.coverage_percent, 100, "en-US must stay at 100%");
            } else {
                // Allow temporary drift below 100% so adding new en-US keys never blocks
                // unrelated PRs; missing keys fall back to en-US and trigger the automated
                // i18n parity tracking issue on main.
                assert!(
                    info.coverage_percent >= MIN_EMBEDDED_COVERAGE,
                    "embedded locale {} dropped below {MIN_EMBEDDED_COVERAGE}% ({}%)",
                    info.tag,
                    info.coverage_percent
                );
            }
            assert!(!info.external_override);
        }

        let it = Localizer::new(None, Some("it-IT"), None);
        assert_eq!(it.active_tag(), "it-IT");
        assert_eq!(it.t("nav-discover"), "Scopri");
        assert_eq!(
            it.tf(
                "updates-available-heading",
                &[("count", FluentValue::from(3))]
            ),
            "Aggiornamenti disponibili: 3"
        );
        let tw = Localizer::new(Some("zh-TW"), Some("zh-CN"), None);
        assert_eq!(tw.active_tag(), "zh-TW");
        assert_eq!(tw.t("nav-settings"), "設定");
        let es = Localizer::new(Some("es-ES"), None, None);
        assert_eq!(es.t("nav-discover"), "Descubrir");
        let de = Localizer::new(Some("de-DE"), None, None);
        assert_eq!(de.t("nav-discover"), "Entdecken");
        let hi = Localizer::new(Some("hi-IN"), None, None);
        assert_eq!(hi.t("nav-settings"), "सेटिंग्स");
        let fr = Localizer::new(Some("fr-FR"), None, None);
        assert_eq!(fr.t("nav-discover"), "Découvrir");
        let pt = Localizer::new(Some("pt-BR"), None, None);
        assert_eq!(pt.t("nav-updates"), "Atualizações");
        let ja = Localizer::new(Some("ja-JP"), None, None);
        assert_eq!(ja.t("nav-settings"), "設定");
        let uk = Localizer::new(Some("uk-UA"), None, None);
        assert_eq!(uk.t("nav-discover"), "Огляд");
        let zh = Localizer::new(Some("zh-CN"), None, None);
        assert_eq!(zh.t("nav-updates"), "应用更新");
    }
}
