use crate::app::AltairApp;
use crate::components::{
    CardAction, EmptyState, EmptyStateTone, EmptyStateVariant, animate_pop_in,
    app_squircle_icon_with_cache, badge_pill, filter_chip_with_hint, loading_banner,
    render_app_card_with_selection, section_header, sticky_page,
};
use crate::state::{AltairState, Screen};
use altair_core::{CardDensity, CatalogApp, DiscoverCollectionMeta};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;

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

pub(crate) fn select_discover_collections<'a>(
    curated: &'a [CatalogApp],
    collections: &[DiscoverCollectionMeta],
    show_installed: bool,
    is_installed: impl Fn(&CatalogApp) -> bool,
    seed: u64,
) -> Vec<(String, Vec<&'a CatalogApp>)> {
    let mut used: HashSet<&'a str> = HashSet::new();
    let eligible = |a: &&CatalogApp| show_installed || !is_installed(a);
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

/// Screen 1: Discover (Curated Home Storefront).
pub fn render_discover(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let compact = state.settings.card_density == CardDensity::Compact;
    let packs = &state.starter_packs;
    let spotlight_pack = packs.get(state.spotlight_index % packs.len().max(1));

    let pending_updates = state.actionable_updates_count();
    let v_go_upd = view.clone();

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
                .children(state.taxonomy.quick_categories().into_iter().map(|cat| {
                    let v = view.clone();
                    let cat_slug = cat.slug.clone();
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
                            .outline()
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

    let has_discover_content =
        spotlight_pack.is_some() || !state.discover_rails_cache.collections.is_empty();
    let v_browse_empty = view.clone();
    let body: AnyElement = if !has_discover_content {
        if state.curated_apps.is_empty() && state.syncing_index {
            EmptyState::new(
                "disc-loading-catalog",
                IconName::Database,
                state.t("loading-catalog-title"),
                state.t("loading-catalog-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Primary)
            .reduced_motion(state.effective_reduced_motion())
            .render(cx)
        } else {
            EmptyState::new(
                "disc-empty-welcome",
                IconName::Rocket,
                state.t("empty-discover-title"),
                state.t("empty-discover-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Primary)
            .reduced_motion(state.effective_reduced_motion())
            .action(
                Button::new("disc-empty-browse")
                    .primary()
                    .small()
                    .icon(IconName::LayoutGrid)
                    .label(state.t("empty-discover-cta"))
                    .on_click(move |_, _, cx| {
                        v_browse_empty.update(cx, |app, cx| {
                            app.state.browse_category = None;
                            app.state.refresh_browse_results();
                            app.navigate(Screen::Browse, cx);
                        });
                    }),
            )
            .render(cx)
        }
    } else {
        v_flex()
            .gap_6()
            .w_full()
            // Collapsible ★ Your Favorites shelf near top of Discover
            .when(state.favorite_count() > 0, |this| {
                let fav_count = state.favorite_count();
                let collapsed = state.discover_favorites_collapsed;
                let v_tog = view.clone();
                let v_all = view.clone();
                let fav_items: Vec<altair_core::FavoriteAppEntry> =
                    state.settings.favorite_apps.iter().take(6).cloned().collect();
                this.child(
                    v_flex()
                        .gap_3()
                        .p_4()
                        .rounded(px(14.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(cx.theme().warning.opacity(0.32))
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_bold()
                                                .text_color(cx.theme().warning)
                                                .child("★"),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(format!("Your Favorites ({fav_count})")),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .child(
                                            Button::new("disc-fav-view-all")
                                                .ghost()
                                                .xsmall()
                                                .label("View all in Browse →")
                                                .on_click(move |_, _, cx| {
                                                    v_all.update(cx, |app, cx| {
                                                        app.state.browse_favorites_only = true;
                                                        app.state.refresh_browse_results();
                                                        app.navigate(Screen::Browse, cx);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("disc-fav-collapse")
                                                .ghost()
                                                .xsmall()
                                                .icon(if collapsed {
                                                    IconName::ChevronDown
                                                } else {
                                                    IconName::ChevronUp
                                                })
                                                .on_click(move |_, _, cx| {
                                                    v_tog.update(cx, |app, cx| {
                                                        app.state.discover_favorites_collapsed =
                                                            !app.state.discover_favorites_collapsed;
                                                        cx.notify();
                                                    });
                                                }),
                                        ),
                                ),
                        )
                        .when(!collapsed, |shelf| {
                            shelf.child(
                                div()
                                    .grid()
                                    .grid_cols(3)
                                    .gap_2p5()
                                    .children(fav_items.into_iter().map(|fav| {
                                        let is_inst = state.is_favorite_installed(&fav);
                                        let v_act_inst = view.clone();
                                        let v_act_open = view.clone();
                                        let fav_name = fav.display_name.clone();
                                        let fav_slug_inst = fav.catalog_slug.clone();
                                        let fav_slug_open = fav.catalog_slug.clone();
                                        let fav_src = fav.preferred_source;
                                        let fav_pkg = fav.package_id.clone();
                                        let has_src = fav_src.is_some()
                                            && fav_src != Some(altair_core::PackageSourceKind::Unknown)
                                            && fav_pkg.is_some();
                                        div()
                                            .p_2p5()
                                            .rounded(px(10.0))
                                            .bg(cx.theme().secondary.opacity(0.75))
                                            .border_1()
                                            .border_color(cx.theme().border)
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        v_flex()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .gap_0p5()
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_semibold()
                                                                    .text_color(cx.theme().foreground)
                                                                    .truncate()
                                                                    .child(fav.display_name.clone()),
                                                            )
                                                            .child(badge_pill(
                                                                if is_inst {
                                                                    "Installed"
                                                                } else {
                                                                    "Not Installed"
                                                                },
                                                                if is_inst {
                                                                    cx.theme().success
                                                                } else {
                                                                    cx.theme().muted_foreground
                                                                },
                                                                if is_inst {
                                                                    cx.theme().success.opacity(0.14)
                                                                } else {
                                                                    cx.theme().popover
                                                                },
                                                            )),
                                                    )
                                                    .when(!is_inst && has_src, |row| {
                                                        row.child(
                                                            Button::new(SharedString::from(format!(
                                                                "disc-fav-inst-{}",
                                                                fav.canonical_key
                                                            )))
                                                            .primary()
                                                            .xsmall()
                                                            .label("Install")
                                                            .on_click(move |_, window, cx| {
                                                                if let (Some(src), Some(pkg)) =
                                                                    (fav_src, fav_pkg.clone())
                                                                {
                                                                    let slug = fav_slug_inst.clone();
                                                                    let nm = fav_name.clone();
                                                                    v_act_inst.update(cx, |app, cx| {
                                                                        app.enqueue_package_op(
                                                                            slug,
                                                                            pkg,
                                                                            nm,
                                                                            src,
                                                                            altair_core::QueueTaskKind::Install,
                                                                            false,
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    });
                                                                }
                                                            }),
                                                        )
                                                    })
                                                    .when(is_inst && fav_slug_open.is_some(), |row| {
                                                        let slug_open = fav_slug_open.clone().unwrap_or_default();
                                                        row.child(
                                                            Button::new(SharedString::from(format!(
                                                                "disc-fav-open-{}",
                                                                fav.canonical_key
                                                            )))
                                                            .outline()
                                                            .xsmall()
                                                            .label("Details")
                                                            .on_click(move |_, _, cx| {
                                                                let s = slug_open.clone();
                                                                v_act_open.update(cx, |app, cx| {
                                                                    app.open_app_detail(&s, cx);
                                                                });
                                                            }),
                                                        )
                                                    }),
                                            )
                                    })),
                            )
                        }),
                )
            })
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
                                                                    (app.state.spotlight_index
                                                                        + len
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
                                                .child(state.localized_pack_name(pack)),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(cx.theme().muted_foreground)
                                                .max_w(px(680.0))
                                                .child(state.localized_pack_description(pack)),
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
                                                state.curated_app_by_slug(slug).map(|a| {
                                                    app_squircle_icon_with_cache(
                                                        a,
                                                        state
                                                            .icon_paths
                                                            .get(&a.slug)
                                                            .map(|p| p.as_path()),
                                                        34.0,
                                                    )
                                                })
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
                                                                app.install_pack(
                                                                    &slugs, window, cx,
                                                                );
                                                            });
                                                        }),
                                                ),
                                        ),
                                ),
                        )
                })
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
                    Some(render_rail(
                        &format!("disc-{col_id}"),
                        &title,
                        subtitle_opt.as_deref(),
                        app_indices,
                        state,
                        view.clone(),
                        compact,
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

#[allow(clippy::too_many_arguments)]
fn render_rail(
    prefix: &str,
    title: &str,
    subtitle: Option<&str>,
    app_indices: &[usize],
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
                .children(app_indices.iter().filter_map(|&curated_idx| {
                    let app = state.curated_apps.get(curated_idx)?;
                    let installed = state.discover_installed_for_curated(curated_idx);
                    let active_task = state.active_task_for_app(app);
                    let is_selected = state.selected_catalog_slugs.contains(&app.slug);
                    let is_fav = state.is_catalog_app_favorited(app);
                    let app_fav = app.clone();
                    let slug_sel = app.slug.clone();
                    let slug_open = app.slug.clone();
                    let slug_act = app.slug.clone();
                    let v_sel = view.clone();
                    let v_fav = view.clone();
                    let v_open = view.clone();
                    let v_act = view.clone();
                    Some(render_app_card_with_selection(
                        prefix,
                        app,
                        state.icon_paths.get(&app.slug).map(|p| p.as_path()),
                        installed,
                        active_task,
                        compact,
                        is_selected,
                        is_fav,
                        move |_, cx| {
                            let s = slug_sel.clone();
                            v_sel.update(cx, |this, cx| {
                                if !this.state.selected_catalog_slugs.remove(&s) {
                                    this.state.selected_catalog_slugs.insert(s);
                                }
                                cx.notify();
                            });
                        },
                        move |_, cx| {
                            let a = app_fav.clone();
                            v_fav.update(cx, |this, cx| {
                                this.toggle_favorite_catalog(&a, cx);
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
                    ))
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::select_discover_collections;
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
        let taxonomy = CatalogTaxonomy::bundled_default();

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
}
