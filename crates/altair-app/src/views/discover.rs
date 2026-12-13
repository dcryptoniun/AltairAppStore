use crate::app::AltairApp;
use crate::components::{
    CardAction, animate_pop_in, app_squircle_icon_with_cache, badge_pill, filter_chip_with_hint,
    loading_banner, render_app_card_with_selection, section_header, sticky_page,
};
use crate::state::{AltairState, Screen};
use altair_core::{CardDensity, CatalogApp, Category};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;

const QUICK_CATEGORIES: &[Category] = &[
    Category::SystemUtilities,
    Category::DeveloperTerminal,
    Category::MediaEntertainment,
    Category::BrowsersPrivacy,
    Category::SecurityNetworking,
    Category::AiLocalModels,
    Category::OpenSourceGems,
];

const ESSENTIAL_PRIORITY_SLUGS: &[&str] = &[
    "powertoys",
    "everything",
    "nanazip",
    "vlc",
    "localsend",
    "sharex",
    "bitwarden",
    "obsidian",
    "greenshot",
    "flow-launcher",
    "ear-trumpet",
    "notepadplusplus",
];

fn deterministic_mix(seed: u64, rail_idx: u64, slug: &str) -> u64 {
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

fn fill_discover_rail<'a>(
    mut candidates: Vec<&'a CatalogApp>,
    used_slugs: &mut HashSet<&'a str>,
    seed: u64,
    rail_idx: u64,
    limit: usize,
) -> Vec<&'a CatalogApp> {
    candidates.retain(|a| !used_slugs.contains(a.slug.as_str()));
    candidates.sort_by_key(|a| deterministic_mix(seed, rail_idx, &a.slug));
    let mut out = Vec::with_capacity(limit);
    for app in candidates {
        if out.len() >= limit {
            break;
        }
        if used_slugs.insert(app.slug.as_str()) {
            out.push(app);
        }
    }
    out
}

pub(crate) fn select_discover_rails(
    curated: &[CatalogApp],
    show_installed: bool,
    is_installed: impl Fn(&CatalogApp) -> bool,
    seed: u64,
) -> (Vec<&CatalogApp>, Vec<&CatalogApp>, Vec<&CatalogApp>) {
    let mut used = HashSet::new();
    let eligible = |a: &&CatalogApp| show_installed || !is_installed(a);

    // Rail 1: Essential Windows Upgrades — prefer core essentials, rotate & backfill from utilities/media so grid stays full.
    let mut r1_pool: Vec<&CatalogApp> = Vec::new();
    let mut priority_apps: Vec<&CatalogApp> = ESSENTIAL_PRIORITY_SLUGS
        .iter()
        .filter_map(|slug| curated.iter().find(|a| a.slug == *slug))
        .filter(&eligible)
        .collect();
    priority_apps.sort_by_key(|a| deterministic_mix(seed, 0, &a.slug));
    r1_pool.extend(priority_apps);
    let mut fallback_r1: Vec<&CatalogApp> = curated
        .iter()
        .filter(&eligible)
        .filter(|a| {
            a.in_category(Category::SystemUtilities)
                || a.in_category(Category::MediaEntertainment)
                || a.in_category(Category::BrowsersPrivacy)
        })
        .collect();
    fallback_r1.sort_by_key(|a| deterministic_mix(seed, 10, &a.slug));
    for app in fallback_r1 {
        if !r1_pool.iter().any(|p| p.slug == app.slug) {
            r1_pool.push(app);
        }
    }
    let mut upgrades = Vec::with_capacity(6);
    for app in r1_pool {
        if upgrades.len() >= 6 {
            break;
        }
        if used.insert(app.slug.as_str()) {
            upgrades.push(app);
        }
    }

    // Rail 2: 100% Open Source Picks — deduplicated, rotated per inventory refresh, backfilled to 6.
    let mut foss_candidates: Vec<&CatalogApp> = curated
        .iter()
        .filter(&eligible)
        .filter(|a| a.has_badge(altair_core::BadgeKind::Foss))
        .collect();
    if foss_candidates
        .iter()
        .filter(|a| !used.contains(a.slug.as_str()))
        .count()
        < 6
    {
        foss_candidates.extend(curated.iter().filter(&eligible));
    }
    let foss_picks = fill_discover_rail(foss_candidates, &mut used, seed, 1, 6);

    // Rail 3: AI & Developer Workstation — deduplicated, rotated per inventory refresh, backfilled to 6.
    let mut aidev_candidates: Vec<&CatalogApp> = curated
        .iter()
        .filter(&eligible)
        .filter(|a| {
            a.in_category(Category::AiLocalModels) || a.in_category(Category::DeveloperTerminal)
        })
        .collect();
    if aidev_candidates
        .iter()
        .filter(|a| !used.contains(a.slug.as_str()))
        .count()
        < 6
    {
        aidev_candidates.extend(curated.iter().filter(&eligible));
    }
    let ai_dev = fill_discover_rail(aidev_candidates, &mut used, seed, 2, 6);

    (upgrades, foss_picks, ai_dev)
}

/// Screen 1: Discover (Curated Home Storefront).
pub fn render_discover(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let compact = state.settings.card_density == CardDensity::Compact;
    let packs = &state.starter_packs;
    let spotlight_pack = packs.get(state.spotlight_index % packs.len().max(1));

    let show_installed = state.settings.show_installed_on_discover;
    let (upgrades, foss_picks, ai_dev) = select_discover_rails(
        &state.curated_apps,
        show_installed,
        |a| state.find_installed_for_app(a).is_some(),
        state.discover_refresh_seed,
    );

    let pending_updates = state.actionable_updates().len();
    let v_go_upd = view.clone();
    let v_disc_ref = view.clone();

    let header = v_flex()
        .gap_3()
        .w_full()
        .when(state.scanning_inventory, |this| {
            this.child(loading_banner(
                "Scanning installed Windows apps and checking for updates...",
                cx,
            ))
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
                )
                .child(
                    Button::new("disc-refresh")
                        .ghost()
                        .xsmall()
                        .icon(IconName::RefreshCw)
                        .loading(state.scanning_inventory)
                        .label(if state.scanning_inventory {
                            state.t("library-rescanning")
                        } else {
                            state.t("action-refresh")
                        })
                        .tooltip("Rescan installed Windows apps & check updates (F5)")
                        .on_click(move |_, _, cx| {
                            v_disc_ref.update(cx, |app, cx| {
                                app.refresh_installed_inventory(true, cx);
                            });
                        }),
                ),
        )
        // Sticky Category Quick-Chips Row
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(filter_chip_with_hint(
                    "disc-chip-all",
                    "Browse All Applications",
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
                ))
                .children(QUICK_CATEGORIES.iter().map(|&cat| {
                    let v = view.clone();
                    filter_chip_with_hint(
                        &format!("disc-chip-{}", cat.slug()),
                        cat.short_name(),
                        false,
                        None,
                        Some(cat.display_name()),
                        cx,
                        move |_, cx| {
                            v.update(cx, |app, cx| {
                                app.state.browse_category = Some(cat);
                                app.state.refresh_browse_results();
                                app.navigate(Screen::Browse, cx);
                            });
                        },
                    )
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
                        &format!("{count} selected"),
                        cx.theme().primary,
                        cx.theme().primary.opacity(0.16),
                    ))
                    .child(
                        Button::new("disc-sel-install")
                            .primary()
                            .xsmall()
                            .icon(IconName::Download)
                            .label(format!("Install Selected ({count})"))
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
                            .label("Save as Pack")
                            .tooltip("Open Pack Builder pre-filled with selected apps")
                            .on_click(move |_, _, cx| {
                                v_pack.update(cx, |app, cx| {
                                    app.save_selected_catalog_as_pack(cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("disc-sel-clear")
                            .ghost()
                            .xsmall()
                            .label("Clear")
                            .on_click(move |_, _, cx| {
                                v_clr.update(cx, |app, cx| {
                                    app.state.selected_catalog_slugs.clear();
                                    cx.notify();
                                });
                            }),
                    ),
            ))
        });

    let body = v_flex()
        .gap_6()
        .w_full()
        // Hero Spotlight Banner (240px rounded card)
        .when_some(spotlight_pack, |this, pack| {
            let v_prev = view.clone();
            let v_next = view.clone();
            let v_open = view.clone();
            let v_install = view.clone();
            let pack_slug = pack.slug.clone();
            let app_slugs = pack.app_slugs.clone();

            this.child({
                let primary = cx.theme().primary;
                let border = primary.opacity(0.35);
                div()
                    .id("disc-hero-banner")
                    .w_full()
                    .min_h(px(230.0))
                    .p_6()
                    .rounded(px(16.0))
                    .bg(cx.theme().secondary)
                    .border_1()
                    .border_color(border)
                    .hover(move |s| s.border_color(primary.opacity(0.6)).shadow_md())
                    .child(
                        v_flex()
                            .h_full()
                            .justify_between()
                            .gap_4()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(badge_pill(
                                        "FEATURED STARTER PACK",
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.16),
                                    ))
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .child(
                                                Button::new("hero-prev")
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(IconName::ChevronLeft)
                                                    .on_click(move |_, _, cx| {
                                                        v_prev.update(cx, |app, cx| {
                                                            let len = app
                                                                .state
                                                                .starter_packs
                                                                .len()
                                                                .max(1);
                                                            app.state.spotlight_index =
                                                                (app.state.spotlight_index + len
                                                                    - 1)
                                                                    % len;
                                                            cx.notify();
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new("hero-next")
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(IconName::ChevronRight)
                                                    .on_click(move |_, _, cx| {
                                                        v_next.update(cx, |app, cx| {
                                                            let len = app
                                                                .state
                                                                .starter_packs
                                                                .len()
                                                                .max(1);
                                                            app.state.spotlight_index =
                                                                (app.state.spotlight_index + 1)
                                                                    % len;
                                                            cx.notify();
                                                        });
                                                    }),
                                            ),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_bold()
                                            .text_color(cx.theme().foreground)
                                            .child(pack.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .max_w(px(680.0))
                                            .child(pack.description.clone()),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .flex_wrap()
                                    .gap_3()
                                    .child(h_flex().gap_2().children(
                                        pack.app_slugs.iter().take(6).filter_map(|slug| {
                                            state.curated_apps.iter().find(|a| &a.slug == slug).map(
                                                |a| {
                                                    app_squircle_icon_with_cache(
                                                        a,
                                                        state
                                                            .icon_paths
                                                            .get(&a.slug)
                                                            .map(|p| p.as_path()),
                                                        34.0,
                                                    )
                                                },
                                            )
                                        }),
                                    ))
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .child(
                                                Button::new("hero-explore")
                                                    .outline()
                                                    .label("Explore Pack")
                                                    .on_click(move |_, _, cx| {
                                                        let _ = &pack_slug;
                                                        v_open.update(cx, |app, cx| {
                                                            app.navigate(Screen::Packs, cx);
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new("hero-install")
                                                    .primary()
                                                    .icon(IconName::Download)
                                                    .label(format!(
                                                        "Install All ({})",
                                                        app_slugs.len()
                                                    ))
                                                    .on_click(move |_, window, cx| {
                                                        let slugs = app_slugs.clone();
                                                        v_install.update(cx, |app, cx| {
                                                            app.install_pack(&slugs, window, cx);
                                                        });
                                                    }),
                                            ),
                                    ),
                            ),
                    )
            })
        })
        // Rail 1: Essential Windows Upgrades
        .child(render_rail(
            "disc-upgrades",
            "Essential Windows Upgrades",
            Some("Clean replacements for everyday Windows tasks"),
            &upgrades,
            state,
            view.clone(),
            compact,
            cx,
        ))
        // Rail 2: 100% Open Source Picks
        .child(render_rail(
            "disc-foss",
            "100% Open Source Picks",
            Some("Auditable, community-maintained software"),
            &foss_picks,
            state,
            view.clone(),
            compact,
            cx,
        ))
        // Rail 3: AI & Developer Tools
        .child(render_rail(
            "disc-aidev",
            "AI & Developer Workstation",
            Some("Local LLMs, Rust editors, and CLI tools"),
            &ai_dev,
            state,
            view,
            compact,
            cx,
        ));

    sticky_page(
        "scroll-discover",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_rail(
    prefix: &str,
    title: &str,
    subtitle: Option<&str>,
    apps: &[&CatalogApp],
    state: &AltairState,
    view: Entity<AltairApp>,
    compact: bool,
    cx: &App,
) -> Div {
    v_flex()
        .gap_3()
        .child(section_header(title, subtitle, cx))
        .child(
            div()
                .grid()
                .grid_cols(3)
                .gap_3()
                .children(apps.iter().map(|&app| {
                    let installed = state.find_installed_for_app(app);
                    let active_task = state.active_task_for_app(app);
                    let is_selected = state.selected_catalog_slugs.contains(&app.slug);
                    let slug_sel = app.slug.clone();
                    let slug_open = app.slug.clone();
                    let slug_act = app.slug.clone();
                    let v_sel = view.clone();
                    let v_open = view.clone();
                    let v_act = view.clone();
                    render_app_card_with_selection(
                        prefix,
                        app,
                        state.icon_paths.get(&app.slug).map(|p| p.as_path()),
                        installed,
                        active_task,
                        compact,
                        is_selected,
                        move |_, cx| {
                            let s = slug_sel.clone();
                            v_sel.update(cx, |this, cx| {
                                if !this.state.selected_catalog_slugs.remove(&s) {
                                    this.state.selected_catalog_slugs.insert(s);
                                }
                                cx.notify();
                            });
                        },
                        cx,
                        move |_, cx| {
                            let s = slug_open.clone();
                            v_open.update(cx, |this, cx| {
                                this.open_app_detail(&s, cx);
                            });
                        },
                        move |action, window, cx| {
                            let s = slug_act.clone();
                            v_act.update(cx, |this, cx| match action {
                                CardAction::OpenDetail => this.open_app_detail(&s, cx),
                                CardAction::Install => {
                                    this.enqueue_install_by_slug(&s, false, false, window, cx)
                                }
                                CardAction::Update => this.enqueue_upgrade_by_slug(&s, window, cx),
                            });
                        },
                    )
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::select_discover_rails;
    use altair_core::{AppMedia, BadgeKind, CatalogApp, Category, PackageSources};
    use std::collections::HashSet;

    fn mock_app(slug: &str, cat: Category, foss: bool) -> CatalogApp {
        CatalogApp {
            slug: slug.to_string(),
            name: slug.to_string(),
            publisher: "Org".to_string(),
            summary: String::new(),
            description: String::new(),
            categories: vec![cat.slug().to_string()],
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
            sources: PackageSources::default(),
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
            catalog.push(mock_app(slug, Category::SystemUtilities, true));
        }
        for i in 0..24 {
            let cat = if i % 2 == 0 {
                Category::SystemUtilities
            } else {
                Category::DeveloperTerminal
            };
            catalog.push(mock_app(&format!("extra-{i}"), cat, true));
        }
        let installed: HashSet<&str> = ["powertoys", "everything", "nanazip"].into_iter().collect();

        let (r1, r2, r3) = select_discover_rails(
            &catalog,
            false,
            |a| installed.contains(a.slug.as_str()),
            101,
        );
        assert_eq!(r1.len(), 6);
        assert_eq!(r2.len(), 6);
        assert_eq!(r3.len(), 6);

        let all_shown: Vec<&str> = r1
            .iter()
            .chain(r2.iter())
            .chain(r3.iter())
            .map(|a| a.slug.as_str())
            .collect();
        for slug in &all_shown {
            assert!(!installed.contains(slug));
        }
        let unique: HashSet<&str> = all_shown.iter().copied().collect();
        assert_eq!(unique.len(), 18);

        let (r1_next, _, _) = select_discover_rails(
            &catalog,
            false,
            |a| installed.contains(a.slug.as_str()),
            102,
        );
        let s1: Vec<&str> = r1.iter().map(|a| a.slug.as_str()).collect();
        let s2: Vec<&str> = r1_next.iter().map(|a| a.slug.as_str()).collect();
        assert_ne!(s1, s2);
    }
}
