use crate::app::AltairApp;
use crate::components::{
    CardAction, filter_chip_with_hint, loading_banner, render_app_card, sticky_page,
};
use crate::state::AltairState;
use altair_core::{CardDensity, CatalogSort, Category, PackageSourceKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 2: Categories & Browse with FTS5 search, multi-filter chips, and WinGet raw index toggle.
pub fn render_browse(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let compact = state.settings.card_density == CardDensity::Compact;
    let title = state
        .browse_category
        .map(|c| c.display_name().to_string())
        .unwrap_or_else(|| "All Applications".to_string());

    let v_foss = view.clone();
    let v_port = view.clone();
    let v_noadmin = view.clone();
    let v_verified = view.clone();
    let v_raw = view.clone();
    let v_sort = view.clone();
    let v_sync = view.clone();
    let v_refresh = view.clone();

    let header = v_flex()
        .gap_3()
        .w_full()
        .when(state.syncing_index, |this| {
            this.child(loading_banner(
                "Downloading and indexing Microsoft WinGet source2.msix catalog...",
                cx,
            ))
        })
        .when(!state.syncing_index && state.searching_winget, |this| {
            this.child(loading_banner(
                &format!(
                    "Searching live WinGet repository for \"{}\"...",
                    state.search_text.trim()
                ),
                cx,
            ))
        })
        .when(
            !state.syncing_index && !state.searching_winget && state.scanning_inventory,
            |this| {
                this.child(loading_banner(
                    "Refreshing local installed package inventory...",
                    cx,
                ))
            },
        )
        // Header row
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_3()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xl()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} matching apps ({} curated • {} total indexed)",
                                    state.browse_results.len(),
                                    state.catalog_stats.curated_count,
                                    state.catalog_stats.total_count
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("browse-refresh-inv")
                                .outline()
                                .small()
                                .icon(IconName::RefreshCw)
                                .loading(state.scanning_inventory)
                                .label(if state.scanning_inventory {
                                    "Refreshing..."
                                } else {
                                    "Refresh"
                                })
                                .tooltip("Rescan installed Windows apps & update states")
                                .on_click(move |_, _, cx| {
                                    v_refresh.update(cx, |app, cx| {
                                        app.refresh_installed_inventory(true, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("browse-sync-winget")
                                .outline()
                                .small()
                                .icon(IconName::RefreshCw)
                                .loading(state.syncing_index)
                                .label(if state.syncing_index {
                                    "Syncing WinGet Index..."
                                } else {
                                    "Sync WinGet Index (source2)"
                                })
                                .tooltip("Download & index the full WinGet source2.msix SQLite repository")
                                .on_click(move |_, window, cx| {
                                    v_sync.update(cx, |app, cx| {
                                        app.sync_winget_index(window, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("browse-sort-btn")
                                .outline()
                                .small()
                                .icon(IconName::ArrowUpDown)
                                .label(match state.browse_sort {
                                    CatalogSort::Popular => "Sort: Popular",
                                    CatalogSort::Alphabetical => "Sort: A–Z",
                                    CatalogSort::RecentlyUpdated => "Sort: Updated",
                                })
                                .tooltip("Cycle sort order: Popular → Alphabetical → Updated")
                                .on_click(move |_, _, cx| {
                                    v_sort.update(cx, |app, cx| {
                                        app.state.browse_sort = match app.state.browse_sort {
                                            CatalogSort::Popular => CatalogSort::Alphabetical,
                                            CatalogSort::Alphabetical => {
                                                CatalogSort::RecentlyUpdated
                                            }
                                            CatalogSort::RecentlyUpdated => CatalogSort::Popular,
                                        };
                                        app.state.refresh_browse_results();
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
        )
        // Category chips
        .child(
            h_flex()
                .gap_1p5()
                .flex_wrap()
                .child(filter_chip_with_hint(
                    "cat-all",
                    "All",
                    state.browse_category.is_none(),
                    None,
                    Some("Show apps from every category"),
                    cx,
                    {
                        let v = view.clone();
                        move |_, cx| {
                            v.update(cx, |app, cx| {
                                app.state.browse_category = None;
                                app.state.refresh_browse_results();
                                cx.notify();
                            });
                        }
                    },
                ))
                .children(Category::all().iter().map(|&cat| {
                    let count = state.category_counts.get(&cat).copied().unwrap_or(0);
                    let active = state.browse_category == Some(cat);
                    let v = view.clone();
                    filter_chip_with_hint(
                        &format!("cat-{}", cat.slug()),
                        &format!("{} ({count})", cat.short_name()),
                        active,
                        None,
                        Some(cat.display_name()),
                        cx,
                        move |_, cx| {
                            v.update(cx, |app, cx| {
                                app.state.browse_category = if active { None } else { Some(cat) };
                                app.state.refresh_browse_results();
                                cx.notify();
                            });
                        },
                    )
                })),
        )
        // Filter & source bar
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .items_center()
                .p_3()
                .rounded(px(10.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(filter_chip_with_hint(
                    "flt-foss",
                    "Open Source Only",
                    state.filter_foss,
                    Some(IconName::ShieldCheck),
                    Some("Show only free & open-source packages"),
                    cx,
                    move |_, cx| {
                        v_foss.update(cx, |app, cx| {
                            app.state.filter_foss = !app.state.filter_foss;
                            app.state.refresh_browse_results();
                            cx.notify();
                        });
                    },
                ))
                .child(filter_chip_with_hint(
                    "flt-portable",
                    "Portable Available",
                    state.filter_portable,
                    Some(IconName::Package),
                    Some("Apps available as portable / Scoop builds without full installation"),
                    cx,
                    move |_, cx| {
                        v_port.update(cx, |app, cx| {
                            app.state.filter_portable = !app.state.filter_portable;
                            app.state.refresh_browse_results();
                            cx.notify();
                        });
                    },
                ))
                .child(filter_chip_with_hint(
                    "flt-noadmin",
                    "No Admin Required",
                    state.filter_no_admin,
                    None,
                    Some("Apps that install per-user cleanly without UAC prompts"),
                    cx,
                    move |_, cx| {
                        v_noadmin.update(cx, |app, cx| {
                            app.state.filter_no_admin = !app.state.filter_no_admin;
                            app.state.refresh_browse_results();
                            cx.notify();
                        });
                    },
                ))
                .child(filter_chip_with_hint(
                    "flt-verified",
                    "Verified",
                    state.filter_verified,
                    Some(IconName::Check),
                    Some("Filter to verified official publisher entries"),
                    cx,
                    move |_, cx| {
                        v_verified.update(cx, |app, cx| {
                            app.state.filter_verified = !app.state.filter_verified;
                            app.state.refresh_browse_results();
                            cx.notify();
                        });
                    },
                ))
                .child(filter_chip_with_hint(
                    "flt-raw",
                    "Search All Sources (WinGet Index)",
                    state.browse_raw_sources,
                    Some(IconName::Globe),
                    Some("Include raw source2.msix & live WinGet packages beyond the curated storefront"),
                    cx,
                    move |_, cx| {
                        v_raw.update(cx, |app, cx| {
                            app.state.browse_raw_sources = !app.state.browse_raw_sources;
                            app.state.refresh_browse_results();
                            cx.notify();
                        });
                    },
                ))
                .child(render_source_cycle_chip(
                    state.browse_source,
                    view.clone(),
                    cx,
                )),
        );

    let body = if state.browse_results.is_empty() {
        let live_q = state.search_text.trim().to_string();
        let v_live = view.clone();
        div()
                .p_10()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(if state.searching_winget {
                            "Searching WinGet catalog..."
                        } else {
                            "No matching applications found"
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(
                            "Searches curated apps and live WinGet packages automatically. Clear restrictive filters or search live WinGet below.",
                        ),
                )
                .when(live_q.len() >= 2, |this| {
                    this.child(
                        Button::new("browse-live-search")
                            .outline()
                            .small()
                            .icon(IconName::Search)
                            .loading(state.searching_winget)
                            .label(format!("Search WinGet for \"{live_q}\""))
                            .on_click(move |_, _, cx| {
                                let q = live_q.clone();
                                v_live.update(cx, |app, cx| {
                                    app.trigger_live_winget_search(&q, 0, cx);
                                });
                            }),
                    )
                })
                .into_any_element()
    } else {
        div()
            .grid()
            .grid_cols(3)
            .gap_3()
            .children(state.browse_results.iter().map(|app| {
                let installed = state.find_installed_for_app(app);
                let active_task = state.active_task_for_app(app);
                let slug_open = app.slug.clone();
                let slug_act = app.slug.clone();
                let v_open = view.clone();
                let v_act = view.clone();
                render_app_card(
                    "browse",
                    app,
                    state.icon_paths.get(&app.slug).map(|p| p.as_path()),
                    installed,
                    active_task,
                    compact,
                    cx,
                    move |_, cx| {
                        let s = slug_open.clone();
                        v_open.update(cx, |this, cx| this.open_app_detail(&s, cx));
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
            }))
            .into_any_element()
    };

    sticky_page(header, body, cx)
}

fn render_source_cycle_chip(
    current: Option<PackageSourceKind>,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let label = match current {
        None => "Source: Curated Best",
        Some(PackageSourceKind::Winget) => "Source: WinGet",
        Some(PackageSourceKind::Scoop) => "Source: Scoop",
        Some(PackageSourceKind::Chocolatey) => "Source: Chocolatey",
        Some(PackageSourceKind::GitHub) => "Source: GitHub",
        Some(PackageSourceKind::Unknown) => "Source: All",
    };
    filter_chip_with_hint(
        "flt-src",
        label,
        current.is_some(),
        None,
        Some("Cycle package source filter (WinGet, Scoop, GitHub, Chocolatey)"),
        cx,
        move |_, cx| {
            view.update(cx, |app, cx| {
                app.state.browse_source = match app.state.browse_source {
                    None => Some(PackageSourceKind::Winget),
                    Some(PackageSourceKind::Winget) => Some(PackageSourceKind::Scoop),
                    Some(PackageSourceKind::Scoop) => Some(PackageSourceKind::GitHub),
                    Some(PackageSourceKind::GitHub) => Some(PackageSourceKind::Chocolatey),
                    _ => None,
                };
                app.state.refresh_browse_results();
                cx.notify();
            });
        },
    )
}
