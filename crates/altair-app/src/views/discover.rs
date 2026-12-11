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

const QUICK_CATEGORIES: &[Category] = &[
    Category::SystemUtilities,
    Category::DeveloperTerminal,
    Category::MediaEntertainment,
    Category::BrowsersPrivacy,
    Category::SecurityNetworking,
    Category::AiLocalModels,
    Category::OpenSourceGems,
];

/// Screen 1: Discover (Curated Home Storefront).
pub fn render_discover(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let compact = state.settings.card_density == CardDensity::Compact;
    let packs = &state.starter_packs;
    let spotlight_pack = packs.get(state.spotlight_index % packs.len().max(1));

    let show_installed = state.settings.show_installed_on_discover;
    let upgrades: Vec<&CatalogApp> = state
        .curated_apps
        .iter()
        .filter(|a| {
            matches!(
                a.slug.as_str(),
                "powertoys" | "everything" | "nanazip" | "vlc" | "localsend" | "sharex"
            )
        })
        .filter(|a| show_installed || state.find_installed_for_app(a).is_none())
        .collect();

    let foss_picks: Vec<&CatalogApp> = state
        .curated_apps
        .iter()
        .filter(|a| a.has_badge(altair_core::BadgeKind::Foss))
        .filter(|a| show_installed || state.find_installed_for_app(a).is_none())
        .take(6)
        .collect();

    let ai_dev: Vec<&CatalogApp> = state
        .curated_apps
        .iter()
        .filter(|a| {
            a.in_category(Category::AiLocalModels) || a.in_category(Category::DeveloperTerminal)
        })
        .filter(|a| show_installed || state.find_installed_for_app(a).is_none())
        .take(6)
        .collect();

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
                                .child(format!(
                                    "{} curated apps • {} installed on PC",
                                    state.catalog_stats.curated_count,
                                    state.installed.len()
                                )),
                        )
                        .when(pending_updates > 0, |this| {
                            this.child(
                                Button::new("disc-upd-pill")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::ArrowUp)
                                    .label(format!("{pending_updates} update(s) ready"))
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
                            "Refreshing..."
                        } else {
                            "Refresh"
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
                    "All Categories",
                    true,
                    Some(IconName::LayoutGrid),
                    Some("Browse full catalog across all 12 categories"),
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

    sticky_page(header, body, cx)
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
