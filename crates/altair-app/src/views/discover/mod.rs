mod hero;
mod rails;

pub use hero::render_pack_preview_modal;

use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, animate_pop_in, badge_pill,
    filter_chip_with_hint, loading_banner, skeleton_discover_page, sticky_page,
};
use crate::state::{AltairState, Screen};
use altair_core::{BadgeKind, CardDensity, CatalogApp, DiscoverCollectionMeta};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;

pub(super) fn deterministic_mix(seed: u64, rail_idx: u64, slug: &str) -> u64 {
    let mut h = seed ^ (rail_idx.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    for &b in slug.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Returns today's deterministic calendar seed (`YYYYMMDD`) so daily featured apps
/// stay stable throughout the day and refresh automatically each new day.
pub(crate) fn daily_featured_seed() -> u64 {
    chrono::Local::now()
        .format("%Y%m%d")
        .to_string()
        .parse::<u64>()
        .unwrap_or(20_260_101)
}

/// Returns `true` when a curated catalog entry has required identity metadata
/// and at least one valid install source.
pub(crate) fn is_valid_discover_app(app: &CatalogApp) -> bool {
    !app.slug.trim().is_empty()
        && !app.name.trim().is_empty()
        && !app.sources.all_entries().is_empty()
}

/// Computes responsive grid column count for Discover card rails based on available content width.
pub(crate) fn compute_discover_grid_cols(content_width: f32, max_cols: u16) -> u16 {
    let max_c = max_cols.max(1);
    if content_width < 680.0 {
        1
    } else if content_width < 980.0 {
        2.min(max_c)
    } else if content_width < 1260.0 {
        3.min(max_c)
    } else {
        max_c
    }
}

/// Selects `count` pseudo-random distinct valid apps from `curated` for the given `day_seed`.
pub(crate) fn select_daily_featured_indices(
    curated: &[CatalogApp],
    day_seed: u64,
    count: usize,
) -> Vec<usize> {
    if curated.is_empty() || count == 0 {
        return Vec::new();
    }
    let mut ranked: Vec<(u64, usize)> = curated
        .iter()
        .enumerate()
        .filter(|(_, app)| is_valid_discover_app(app))
        .map(|(ix, app)| (deterministic_mix(day_seed, 777, &app.slug), ix))
        .collect();
    ranked.sort_unstable_by_key(|&(score, ix)| (score, ix));
    ranked.into_iter().take(count).map(|(_, ix)| ix).collect()
}

/// Selects `count` distinct high-popularity / FOSS / portable spotlight apps for the
/// Discover hero bento tiles, excluding indices already shown in Featured Today.
pub(crate) fn select_hero_promo_indices(
    curated: &[CatalogApp],
    day_seed: u64,
    excluded: &[usize],
    count: usize,
) -> Vec<usize> {
    if curated.is_empty() || count == 0 {
        return Vec::new();
    }
    let mut ranked: Vec<(u8, std::cmp::Reverse<u32>, u64, usize)> = curated
        .iter()
        .enumerate()
        .filter(|(ix, app)| is_valid_discover_app(app) && !excluded.contains(ix))
        .map(|(ix, app)| {
            let preferred = app.has_badge(BadgeKind::Foss) || app.has_badge(BadgeKind::Portable);
            let tier = if preferred { 0u8 } else { 1u8 };
            let pop_bucket = std::cmp::Reverse(app.popularity_score / 20);
            let mix = deterministic_mix(day_seed, 999, &app.slug);
            (tier, pop_bucket, mix, ix)
        })
        .collect();
    ranked.sort_unstable();
    ranked
        .into_iter()
        .take(count)
        .map(|(_, _, _, ix)| ix)
        .collect()
}

#[cfg(test)]
pub(crate) fn select_discover_collections<'a>(
    curated: &'a [CatalogApp],
    collections: &[DiscoverCollectionMeta],
    show_installed: bool,
    is_installed: impl Fn(&CatalogApp) -> bool,
    seed: u64,
) -> Vec<(String, Vec<&'a CatalogApp>)> {
    select_discover_collections_excluding(
        curated,
        collections,
        show_installed,
        is_installed,
        seed,
        &HashSet::new(),
    )
}

pub(crate) fn select_discover_collections_excluding<'a>(
    curated: &'a [CatalogApp],
    collections: &[DiscoverCollectionMeta],
    show_installed: bool,
    is_installed: impl Fn(&CatalogApp) -> bool,
    seed: u64,
    excluded_slugs: &HashSet<&str>,
) -> Vec<(String, Vec<&'a CatalogApp>)> {
    let mut used: HashSet<&'a str> = HashSet::new();
    let eligible = |a: &&CatalogApp| {
        is_valid_discover_app(a)
            && !excluded_slugs.contains(a.slug.as_str())
            && (show_installed || !is_installed(a))
    };
    let mut out = Vec::with_capacity(collections.len());

    for (rail_idx, col) in collections.iter().enumerate() {
        let limit = col.max_items.max(1);
        let mut pool: Vec<&'a CatalogApp> = Vec::new();

        if !col.priority_slugs.is_empty() {
            let mut priority_apps: Vec<&'a CatalogApp> = col
                .priority_slugs
                .iter()
                .filter_map(|slug| curated.iter().find(|a| a.slug == *slug))
                .filter(&eligible)
                .filter(|a| !used.contains(a.slug.as_str()))
                .collect();
            priority_apps.sort_by_key(|a| deterministic_mix(seed, rail_idx as u64, &a.slug));
            pool.extend(priority_apps);
        }

        let mut primary: Vec<&'a CatalogApp> = curated
            .iter()
            .filter(&eligible)
            .filter(|a| !used.contains(a.slug.as_str()))
            .filter(|a| !pool.iter().any(|p| p.slug == a.slug))
            .filter(|a| {
                let cat_ok = col.category_slugs.is_empty()
                    || col.category_slugs.iter().any(|slug| a.in_category(slug));
                let badges_ok = col.required_badges.iter().all(|badge| a.has_badge(*badge));
                cat_ok && badges_ok
            })
            .collect();
        primary.sort_by_key(|a| deterministic_mix(seed, (rail_idx + 10) as u64, &a.slug));
        pool.extend(primary);

        if col.backfill_from_curated && pool.len() < limit {
            let mut fallback: Vec<&'a CatalogApp> = curated
                .iter()
                .filter(&eligible)
                .filter(|a| !used.contains(a.slug.as_str()))
                .filter(|a| !pool.iter().any(|p| p.slug == a.slug))
                .collect();
            fallback.sort_by_key(|a| deterministic_mix(seed, (rail_idx + 100) as u64, &a.slug));
            pool.extend(fallback);
        }

        let mut picked = Vec::with_capacity(limit);
        for app in pool {
            if picked.len() >= limit {
                break;
            }
            if used.insert(app.slug.as_str()) {
                picked.push(app);
            }
        }
        out.push((col.id.clone(), picked));
    }

    out
}

/// Harmonious ambient glow tint per Discover category quick-chip (MS Store style).
fn category_glow_color(slug: &str) -> Hsla {
    match slug.to_ascii_lowercase().as_str() {
        "media" | "video" | "photo" | "audio" => rgb(0x38_BD_F8).into(),
        "productivity" | "office" => rgb(0x60_A5_FA).into(),
        "utilities" | "system" => rgb(0xFB_71_85).into(),
        "developer" | "development" | "dev" => rgb(0xA7_8B_FA).into(),
        "security" | "privacy" => rgb(0x34_D3_99).into(),
        "design" | "creativity" | "graphics" => rgb(0xFB_BF_24).into(),
        "browsers" | "internet" | "networking" => rgb(0x22_D3_EE).into(),
        "communication" | "social" => rgb(0x81_8C_F8).into(),
        "gaming" | "games" => rgb(0xF4_72_B6).into(),
        _ => rgb(0x63_66_F1).into(),
    }
}

/// Screen 1: Discover (Curated Home Storefront).
pub fn render_discover(
    state: &AltairState,
    view: Entity<AltairApp>,
    content_width: f32,
    cx: &App,
) -> impl IntoElement {
    let compact = state.settings.card_density == CardDensity::Compact;
    let packs = &state.starter_packs;
    let spotlight_idx = if packs.is_empty() {
        0
    } else {
        state.spotlight_index % packs.len()
    };
    let spotlight_pack = packs.get(spotlight_idx);

    let pending_updates = state.actionable_updates_count();
    let v_go_upd = view.clone();

    let header = v_flex()
        .gap_3()
        .w_full()
        .when(state.scanning_inventory, |this| {
            this.child(loading_banner(&state.t("discover-scanning-banner"), cx))
        })
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_3()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(state.tf(
                                    "discover-stats",
                                    &[
                                        (
                                            "curated",
                                            altair_core::FluentValue::from(
                                                state.catalog_stats.curated_count as i64,
                                            ),
                                        ),
                                        (
                                            "installed",
                                            altair_core::FluentValue::from(
                                                state.installed.len() as i64
                                            ),
                                        ),
                                    ],
                                )),
                        )
                        .when(pending_updates > 0, |this| {
                            this.child(
                                Button::new("disc-upd-pill")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::ArrowUp)
                                    .label(state.tf(
                                        "discover-updates-pill",
                                        &[(
                                            "count",
                                            altair_core::FluentValue::from(pending_updates as i64),
                                        )],
                                    ))
                                    .tooltip("Jump to Updates & Auto-Update Center")
                                    .on_click(move |_, _, cx| {
                                        v_go_upd.update(cx, |app, cx| {
                                            app.navigate(Screen::Updates, cx);
                                        });
                                    }),
                            )
                        }),
                ),
        )
        // Sticky Category Quick-Chips Row (with subtle MS Store-style ambient glow)
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child({
                    let glow = cx.theme().primary;
                    filter_chip_with_hint(
                        "disc-chip-all",
                        &state.t("discover-browse-all"),
                        false,
                        Some(IconName::LayoutGrid),
                        Some("Open full catalog across all categories in Browse"),
                        cx,
                        {
                            let v = view.clone();
                            move |_, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.browse_category = None;
                                    app.state.refresh_browse_results();
                                    app.navigate(Screen::Browse, cx);
                                });
                            }
                        },
                    )
                    .border_color(glow.opacity(0.32))
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(2.), glow.opacity(0.24))
                            .blur_radius(px(12.))
                            .spread_radius(px(0.)),
                    ])
                })
                .children(state.taxonomy.quick_categories().into_iter().map(|cat| {
                    let v = view.clone();
                    let cat_slug = cat.slug.clone();
                    let glow = category_glow_color(&cat_slug);
                    let short_name = state.localized_category_short(&cat_slug);
                    let display_name = state.localized_category_name(&cat_slug);
                    let icon = AltairState::category_icon(&cat.icon);
                    filter_chip_with_hint(
                        &format!("disc-chip-{cat_slug}"),
                        &short_name,
                        false,
                        Some(icon),
                        Some(&display_name),
                        cx,
                        move |_, cx| {
                            let s = cat_slug.clone();
                            v.update(cx, |app, cx| {
                                app.state.browse_category = Some(s);
                                app.state.refresh_browse_results();
                                app.navigate(Screen::Browse, cx);
                            });
                        },
                    )
                    .border_color(glow.opacity(0.34))
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(2.), glow.opacity(0.28))
                            .blur_radius(px(14.))
                            .spread_radius(px(0.)),
                    ])
                })),
        )
        .when(!state.selected_catalog_slugs.is_empty(), |this| {
            let count = state.selected_catalog_slugs.len();
            let v_inst = view.clone();
            let v_pack = view.clone();
            let v_clr = view.clone();
            this.child(animate_pop_in(
                "disc-sel-bar-anim",
                state.effective_reduced_motion(),
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .items_center()
                    .px_3()
                    .py_2()
                    .rounded(px(10.0))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().primary.opacity(0.45))
                    .child(badge_pill(
                        &state.tf(
                            "common-selected-count",
                            &[("count", altair_core::FluentValue::from(count as i64))],
                        ),
                        cx.theme().primary,
                        cx.theme().primary.opacity(0.16),
                    ))
                    .child(
                        Button::new("disc-sel-install")
                            .primary()
                            .xsmall()
                            .icon(IconName::Download)
                            .label(state.tf(
                                "discover-install-selected",
                                &[("count", altair_core::FluentValue::from(count as i64))],
                            ))
                            .tooltip("Queue silent installs/updates for all checked apps")
                            .on_click(move |_, window, cx| {
                                v_inst.update(cx, |app, cx| {
                                    app.enqueue_selected_catalog_installs(window, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("disc-sel-pack")
                            .outline()
                            .xsmall()
                            .icon(IconName::Package)
                            .label(state.t("discover-save-as-pack"))
                            .tooltip("Open Pack Builder pre-filled with selected apps")
                            .on_click(move |_, _, cx| {
                                v_pack.update(cx, |app, cx| {
                                    app.save_selected_catalog_as_pack(cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("disc-sel-clear")
                            .outline()
                            .xsmall()
                            .label(state.t("common-clear"))
                            .on_click(move |_, _, cx| {
                                v_clr.update(cx, |app, cx| {
                                    app.state.selected_catalog_slugs.clear();
                                    cx.notify();
                                });
                            }),
                    ),
            ))
        });

    let day_seed = daily_featured_seed();
    let promo_seed = day_seed ^ state.discover_refresh_seed;
    let daily_featured = select_daily_featured_indices(&state.curated_apps, day_seed, 4);
    let hero_promo = select_hero_promo_indices(&state.curated_apps, promo_seed, &daily_featured, 2);
    let side_bento_visible = content_width >= 960.0 && spotlight_pack.is_some();
    let has_discover_content = spotlight_pack.is_some()
        || !daily_featured.is_empty()
        || !hero_promo.is_empty()
        || !state.discover_rails_cache.collections.is_empty();
    let v_browse_empty = view.clone();
    let v_sync_empty = view.clone();
    let body: AnyElement = if !has_discover_content {
        if state.curated_apps.is_empty() && (state.syncing_index || state.syncing_remote_catalog) {
            let hero_cols = compute_discover_grid_cols(content_width, 4);
            let rail_cols = compute_discover_grid_cols(content_width, 3);
            v_flex()
                .gap_4()
                .w_full()
                .child(loading_banner(&state.t("loading-catalog-title"), cx))
                .child(skeleton_discover_page(
                    hero_cols,
                    rail_cols,
                    compact,
                    state.effective_reduced_motion(),
                    cx,
                ))
                .into_any_element()
        } else {
            let mut empty = EmptyState::new(
                "disc-empty-welcome",
                IconName::Rocket,
                state.t("empty-discover-title"),
                state.t("empty-discover-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Primary)
            .reduced_motion(state.effective_reduced_motion())
            .action(
                Button::new("disc-empty-sync")
                    .primary()
                    .small()
                    .icon(IconName::RefreshCw)
                    .label(state.t("settings-btn-check-catalog"))
                    .on_click(move |_, _, cx| {
                        v_sync_empty.update(cx, |app, cx| {
                            app.sync_remote_catalog_with_mode(false, cx);
                        });
                    }),
            );
            empty = empty.secondary_actions(vec![
                Button::new("disc-empty-browse")
                    .outline()
                    .small()
                    .icon(IconName::LayoutGrid)
                    .label(state.t("empty-discover-cta"))
                    .on_click(move |_, _, cx| {
                        v_browse_empty.update(cx, |app, cx| {
                            app.state.browse_category = None;
                            app.state.refresh_browse_results();
                            app.navigate(Screen::Browse, cx);
                        });
                    })
                    .into_any_element(),
            ]);
            empty.render(cx)
        }
    } else {
        v_flex()
            .gap_6()
            .w_full()
            .when(state.favorite_count() > 0 && !side_bento_visible, |this| {
                this.child(rails::render_favorites_shelf(
                    state,
                    view.clone(),
                    content_width,
                    cx,
                ))
            })
            .when_some(spotlight_pack, |this, pack| {
                this.child(hero::render_hero_banner(
                    state,
                    pack,
                    spotlight_idx,
                    &hero_promo,
                    content_width,
                    view.clone(),
                    cx,
                ))
            })
            .when(!daily_featured.is_empty(), |this| {
                this.child(rails::render_daily_featured_rail(
                    &daily_featured,
                    state,
                    view.clone(),
                    compact,
                    content_width,
                    cx,
                ))
            })
            .children(state.discover_rails_cache.collections.iter().filter_map(
                |(col_id, app_indices)| {
                    let col_meta = state
                        .taxonomy
                        .discover_collections
                        .iter()
                        .find(|c| c.id == *col_id)?;
                    let title = state
                        .taxonomy
                        .localized_collection_title(col_meta, state.active_locale_tag());
                    let subtitle = state
                        .taxonomy
                        .localized_collection_subtitle(col_meta, state.active_locale_tag());
                    let subtitle_opt = (!subtitle.trim().is_empty()).then_some(subtitle);
                    Some(rails::render_rail(
                        &format!("disc-{col_id}"),
                        &title,
                        subtitle_opt.as_deref(),
                        app_indices,
                        state,
                        view.clone(),
                        compact,
                        content_width,
                        cx,
                    ))
                },
            ))
            .into_any_element()
    };

    sticky_page(
        "scroll-discover",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::{
        compute_discover_grid_cols, select_daily_featured_indices, select_discover_collections,
        select_discover_collections_excluding, select_hero_promo_indices,
    };
    use altair_core::{AppMedia, BadgeKind, CatalogApp, CatalogTaxonomy, PackageSources};
    use std::collections::HashSet;

    fn mock_app(slug: &str, cat: &str, foss: bool) -> CatalogApp {
        CatalogApp {
            slug: slug.to_string(),
            name: slug.to_string(),
            publisher: "Org".to_string(),
            summary: String::new(),
            description: String::new(),
            categories: vec![cat.to_string()],
            tags: Vec::new(),
            badges: if foss { vec![BadgeKind::Foss] } else { vec![] },
            license: "MIT".to_string(),
            homepage: String::new(),
            repository: None,
            version: "1.0.0".to_string(),
            size_mb: None,
            installer_type: String::new(),
            self_updating: false,
            no_admin_required: true,
            sources: PackageSources {
                winget: Some(format!("Org.{slug}")),
                ..Default::default()
            },
            media: AppMedia::default(),
            is_curated: true,
            popularity_score: 0,
            updated_at: None,
        }
    }

    #[test]
    fn discover_backfills_hidden_installed_apps_and_rotates_with_seed() {
        let mut catalog = Vec::new();
        for slug in [
            "powertoys",
            "everything",
            "nanazip",
            "vlc",
            "localsend",
            "sharex",
        ] {
            catalog.push(mock_app(slug, "system-utilities", true));
        }
        for i in 0..24 {
            let cat = if i % 2 == 0 {
                "system-utilities"
            } else {
                "developer-terminal"
            };
            catalog.push(mock_app(&format!("extra-{i}"), cat, true));
        }
        let installed: HashSet<&str> = ["powertoys", "everything", "nanazip"].into_iter().collect();
        let taxonomy = CatalogTaxonomy::from_meta_json(
            None,
            Some(
                r#"[
                    {"id":"col-1","order":1,"max_items":6,"icon":"sparkles","title":"Essentials","subtitle":"","priority_slugs":[],"category_slugs":["system-utilities"],"required_badges":[],"backfill_from_curated":true,"i18n":{}},
                    {"id":"col-2","order":2,"max_items":6,"icon":"code","title":"Dev","subtitle":"","priority_slugs":[],"category_slugs":["developer-terminal"],"required_badges":[],"backfill_from_curated":true,"i18n":{}},
                    {"id":"col-3","order":3,"max_items":6,"icon":"wrench","title":"Tools","subtitle":"","priority_slugs":[],"category_slugs":[],"required_badges":[],"backfill_from_curated":true,"i18n":{}}
                ]"#,
            ),
            None,
        );

        let rails = select_discover_collections(
            &catalog,
            &taxonomy.discover_collections,
            false,
            |a| installed.contains(a.slug.as_str()),
            101,
        );
        assert_eq!(rails.len(), 3);
        assert_eq!(rails[0].1.len(), 6);
        assert_eq!(rails[1].1.len(), 6);
        assert_eq!(rails[2].1.len(), 6);

        let all_shown: Vec<&str> = rails
            .iter()
            .flat_map(|(_, apps)| apps.iter().map(|a| a.slug.as_str()))
            .collect();
        for slug in &all_shown {
            assert!(!installed.contains(slug));
        }
        let unique: HashSet<&str> = all_shown.iter().copied().collect();
        assert_eq!(unique.len(), 18);

        let rails_next = select_discover_collections(
            &catalog,
            &taxonomy.discover_collections,
            false,
            |a| installed.contains(a.slug.as_str()),
            102,
        );
        let s1: Vec<&str> = rails[0].1.iter().map(|a| a.slug.as_str()).collect();
        let s2: Vec<&str> = rails_next[0].1.iter().map(|a| a.slug.as_str()).collect();
        assert_ne!(s1, s2);
    }

    #[test]
    fn daily_featured_is_deterministic_per_day_and_refreshes_across_days() {
        let catalog: Vec<CatalogApp> = (0..40)
            .map(|i| mock_app(&format!("app-{i}"), "system-utilities", true))
            .collect();
        let day1_a = select_daily_featured_indices(&catalog, 20261223, 4);
        let day1_b = select_daily_featured_indices(&catalog, 20261223, 4);
        let day2 = select_daily_featured_indices(&catalog, 20261224, 4);

        assert_eq!(day1_a.len(), 4);
        assert_eq!(day1_a, day1_b);
        assert_eq!(day1_a.iter().copied().collect::<HashSet<_>>().len(), 4);
        assert_ne!(day1_a, day2);
    }

    #[test]
    fn discover_excludes_invalid_entries_and_daily_featured_duplicates() {
        assert!(select_daily_featured_indices(&[], 20261223, 4).is_empty());

        let mut catalog: Vec<CatalogApp> = (0..25)
            .map(|i| mock_app(&format!("valid-{i}"), "system-utilities", true))
            .collect();
        let mut empty_slug = mock_app("bad-slug", "system-utilities", true);
        empty_slug.slug = "   ".to_string();
        let mut empty_name = mock_app("bad-name", "system-utilities", true);
        empty_name.name = String::new();
        let mut no_source = mock_app("bad-source", "system-utilities", true);
        no_source.sources = PackageSources::default();
        catalog.push(empty_slug);
        catalog.push(empty_name);
        catalog.push(no_source);

        let featured = select_daily_featured_indices(&catalog, 20261223, 4);
        let featured_slugs: HashSet<&str> = featured
            .iter()
            .map(|&ix| catalog[ix].slug.as_str())
            .collect();
        assert!(!featured_slugs.contains("   "));
        assert!(!featured_slugs.contains("bad-name"));
        assert!(!featured_slugs.contains("bad-source"));

        let taxonomy = CatalogTaxonomy::from_meta_json(
            None,
            Some(
                r#"[
                    {"id":"col-1","order":1,"max_items":6,"icon":"sparkles","title":"Essentials","subtitle":"","priority_slugs":[],"category_slugs":["system-utilities"],"required_badges":[],"backfill_from_curated":true,"i18n":{}}
                ]"#,
            ),
            None,
        );
        let rails = select_discover_collections_excluding(
            &catalog,
            &taxonomy.discover_collections,
            true,
            |_| false,
            42,
            &featured_slugs,
        );
        for (_, apps) in rails {
            for app in apps {
                assert!(!featured_slugs.contains(app.slug.as_str()));
                assert!(!app.slug.trim().is_empty());
                assert!(!app.name.trim().is_empty());
                assert!(!app.sources.all_entries().is_empty());
            }
        }
    }

    #[test]
    fn hero_promo_excludes_daily_featured_and_prefers_foss_or_portable() {
        let mut catalog: Vec<CatalogApp> = (0..10)
            .map(|i| mock_app(&format!("prop-{i}"), "system-utilities", false))
            .collect();
        let mut foss_pop = mock_app("foss-star", "system-utilities", true);
        foss_pop.popularity_score = 95;
        let mut portable_pop = mock_app("portable-star", "system-utilities", false);
        portable_pop.badges = vec![BadgeKind::Portable];
        portable_pop.popularity_score = 80;
        let mut invalid = mock_app("invalid-foss", "system-utilities", true);
        invalid.sources = PackageSources::default();
        catalog.push(foss_pop);
        catalog.push(portable_pop);
        catalog.push(invalid);

        let featured = select_daily_featured_indices(&catalog, 20261223, 4);
        let promo = select_hero_promo_indices(&catalog, 20261223, &featured, 2);
        assert_eq!(promo.len(), 2);
        for ix in &promo {
            assert!(!featured.contains(ix));
            assert!(!catalog[*ix].sources.all_entries().is_empty());
        }
        let promo_slugs: HashSet<&str> =
            promo.iter().map(|&ix| catalog[ix].slug.as_str()).collect();
        if !featured.contains(&10) {
            assert!(promo_slugs.contains("foss-star"));
        }
        if !featured.contains(&11) {
            assert!(promo_slugs.contains("portable-star"));
        }
    }

    #[test]
    fn discover_grid_cols_adapts_to_viewport_width() {
        assert_eq!(compute_discover_grid_cols(500.0, 4), 1);
        assert_eq!(compute_discover_grid_cols(800.0, 4), 2);
        assert_eq!(compute_discover_grid_cols(1100.0, 4), 3);
        assert_eq!(compute_discover_grid_cols(1400.0, 4), 4);
        assert_eq!(compute_discover_grid_cols(1400.0, 3), 3);
    }
}
