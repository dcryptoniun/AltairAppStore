use crate::app::AltairApp;
use crate::components::{
    CardAction, EmptyState, EmptyStateTone, EmptyStateVariant, animate_pop_in,
    attach_smooth_scroll, badge_pill, filter_chip_with_hint, loading_banner,
    render_app_card_with_selection, skeleton_card_grid, sticky_page_viewport,
};
use crate::state::{AltairState, BrowseInstallFilter};
use crate::toasts::ToastLevel;
use altair_core::{CardDensity, CatalogSort, PackageSourceKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex, v_virtual_list,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

fn browse_row(row: usize, columns: usize, count: usize) -> std::ops::Range<usize> {
    let start = (row * columns).min(count);
    start..(start + columns).min(count)
}

/// Screen 2: Categories & Browse with FTS5 search, multi-filter chips, and WinGet raw index toggle.
pub fn render_browse(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    content_width: f32,
    cx: &App,
) -> impl IntoElement {
    let state = &app_root.state;
    let compact = state.settings.card_density == CardDensity::Compact;
    let live_q = state.search_text.trim().to_string();
    let has_result_filters = state.browse_category.is_some()
        || state.filter_foss
        || state.filter_portable
        || state.filter_no_admin
        || state.filter_verified
        || state.browse_favorites_only
        || state.filter_no_telemetry
        || state.filter_self_updating
        || state.browse_install_filter != BrowseInstallFilter::All;
    let has_non_search_filters = has_result_filters || state.browse_source.is_some();
    let has_active_filters = has_non_search_filters || !live_q.is_empty();
    let title = state
        .browse_category
        .as_deref()
        .map(|slug| state.localized_category_name(slug))
        .unwrap_or_else(|| state.t("browse-title-all"));

    let v_foss = view.clone();
    let v_port = view.clone();
    let v_noadmin = view.clone();
    let v_verified = view.clone();
    let v_notelem = view.clone();
    let v_selfupd = view.clone();
    let v_raw = view.clone();
    let v_sort = view.clone();
    let v_sync = view.clone();

    let active_source = active_search_source(
        state.browse_source,
        state.searching_winget,
        state.searching_github,
        state.searching_dev_tools,
    );
    let search_message = active_source.map(|source| {
        state.tf(
            "browse-searching-source",
            &[
                ("source", source.display_name().into()),
                ("query", live_q.as_str().into()),
            ],
        )
    });
    let busy = state.syncing_index || active_source.is_some();
    let header = v_flex()
        .gap_3()
        .w_full()
        .when_some(
            search_message.as_deref().filter(|_| !state.syncing_index && !state.browse_results.is_empty()),
            |this, message| this.child(loading_banner(message, cx)),
        )
        .when(
            state.browse_source == Some(PackageSourceKind::GitHub)
                && !state.settings.enable_github_releases,
            |this| {
                let v_en_gh = view.clone();
                this.child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .px_4()
                        .py_2p5()
                        .rounded(px(10.0))
                        .bg(cx.theme().warning.opacity(0.14))
                        .border_1()
                        .border_color(cx.theme().warning.opacity(0.45))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .child("GitHub Releases discovery is disabled in Settings → Packages & Hooks (HTTPS API — works without git.exe)."),
                        )
                        .child(
                            Button::new("browse-enable-gh")
                                .primary()
                                .xsmall()
                                .label("Enable GitHub Releases")
                                .on_click(move |_, _, cx| {
                                    v_en_gh.update(cx, |app, cx| {
                                        app.set_package_source_enabled(
                                            PackageSourceKind::GitHub,
                                            true,
                                            cx,
                                        );
                                        let q = app.state.search_text.clone();
                                        if q.trim().len() >= 2 {
                                            app.trigger_live_github_search(&q, 0, cx);
                                        }
                                    });
                                }),
                        ),
                )
            },
        )
        .when(!busy && state.scanning_inventory, |this| {
            this.child(loading_banner(&state.t("browse-inventory-progress"), cx))
        })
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
                                .child(state.tf(
                                    "browse-summary",
                                    &[
                                        (
                                            "matched",
                                            altair_core::FluentValue::from(
                                                state.browse_results.len() as i64,
                                            ),
                                        ),
                                        (
                                            "curated",
                                            altair_core::FluentValue::from(
                                                state.catalog_stats.curated_count as i64,
                                            ),
                                        ),
                                        (
                                            "total",
                                            altair_core::FluentValue::from(
                                                state.catalog_stats.total_count as i64,
                                            ),
                                        ),
                                    ],
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("browse-sync-winget")
                                .outline()
                                .small()
                                .icon(IconName::RefreshCw)
                                .loading(state.syncing_index)
                                .label(if state.syncing_index {
                                    state.t("browse-index-progress")
                                } else {
                                    state.t("browse-sync-index")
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
                                    CatalogSort::Popular => state.t("browse-sort-popular"),
                                    CatalogSort::Alphabetical => state.t("browse-sort-az"),
                                    CatalogSort::RecentlyUpdated => state.t("browse-sort-updated"),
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
                    &state.t("browse-cat-all"),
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
                .children(state.taxonomy.categories.iter().map(|cat| {
                    let cat_slug = cat.slug.clone();
                    let count = state.category_counts.get(&cat_slug).copied().unwrap_or(0);
                    let active = state.browse_category.as_deref() == Some(cat_slug.as_str());
                    let short_name = state.localized_category_short(&cat_slug);
                    let display_name = state.localized_category_name(&cat_slug);
                    let desc = state.localized_category_description(&cat_slug);
                    let tip = if desc.is_empty() {
                        display_name
                    } else {
                        format!("{display_name} — {desc}")
                    };
                    let icon = AltairState::category_icon(&cat.icon);
                    let v = view.clone();
                    filter_chip_with_hint(
                        &format!("cat-{cat_slug}"),
                        &format!("{short_name} ({count})"),
                        active,
                        Some(icon),
                        Some(&tip),
                        cx,
                        move |_, cx| {
                            let s = cat_slug.clone();
                            v.update(cx, |app, cx| {
                                app.state.browse_category = if active { None } else { Some(s) };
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
                    "flt-favorites",
                    &format!("★ Favorites ({})", state.favorite_count()),
                    state.browse_favorites_only,
                    None,
                    Some("Show only your starred favorite apps"),
                    cx,
                    {
                        let v_fav_flt = view.clone();
                        move |_, cx| {
                            v_fav_flt.update(cx, |app, cx| {
                                app.state.browse_favorites_only = !app.state.browse_favorites_only;
                                app.state.refresh_browse_results();
                                cx.notify();
                            });
                        }
                    },
                ))
                .child(filter_chip_with_hint(
                    "flt-fav-first",
                    "Favorites First",
                    state.favorites_first,
                    None,
                    Some("Keep starred favorite apps sorted to the top of results"),
                    cx,
                    {
                        let v_ff = view.clone();
                        move |_, cx| {
                            v_ff.update(cx, |app, cx| {
                                app.state.favorites_first = !app.state.favorites_first;
                                app.state.refresh_browse_results();
                                cx.notify();
                            });
                        }
                    },
                ))
                .child(filter_chip_with_hint(
                    "flt-foss",
                    &state.t("browse-flt-foss"),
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
                    &state.t("browse-flt-portable"),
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
                    &state.t("browse-flt-noadmin"),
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
                    &state.t("browse-flt-verified"),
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
                    "flt-notelemetry",
                    &state.t("browse-flt-notelemetry"),
                    state.filter_no_telemetry,
                    Some(IconName::EyeOff),
                    Some("Show only apps flagged with zero built-in telemetry"),
                    cx,
                    move |_, cx| {
                        v_notelem.update(cx, |app, cx| {
                            app.state.filter_no_telemetry = !app.state.filter_no_telemetry;
                            app.state.refresh_browse_results();
                            cx.notify();
                        });
                    },
                ))
                .child(filter_chip_with_hint(
                    "flt-selfupdate",
                    &state.t("browse-flt-selfupdate"),
                    state.filter_self_updating,
                    Some(IconName::RefreshCw),
                    Some("Show apps that include built-in auto-update support"),
                    cx,
                    move |_, cx| {
                        v_selfupd.update(cx, |app, cx| {
                            app.state.filter_self_updating = !app.state.filter_self_updating;
                            app.state.refresh_browse_results();
                            cx.notify();
                        });
                    },
                ))
                .child(render_install_filter_chip(
                    state,
                    state.browse_install_filter,
                    view.clone(),
                    cx,
                ))
                .child(filter_chip_with_hint(
                    "flt-raw",
                    &state.t("browse-flt-raw"),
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
                .when(state.browse_favorites_only, |this| {
                    let missing_n = state.uninstalled_favorites().len();
                    let v_inst_favs = view.clone();
                    let v_exp_favs = view.clone();
                    this.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .w_full()
                            .pt_2()
                            .border_t_1()
                            .border_color(cx.theme().border.opacity(0.6))
                            .when(missing_n > 0, |bar| {
                                bar.child(
                                    Button::new("browse-fav-install-missing")
                                        .primary()
                                        .xsmall()
                                        .icon(IconName::Download)
                                        .label(format!("Install Missing Favorites ({missing_n})"))
                                        .on_click(move |_, window, cx| {
                                            v_inst_favs.update(cx, |app, cx| {
                                                app.install_missing_favorites(window, cx);
                                            });
                                        }),
                                )
                            })
                            .child(
                                Button::new("browse-fav-export")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::Package)
                                    .label("Export Favorites (.toml)")
                                    .on_click(move |_, window, cx| {
                                        v_exp_favs.update(cx, |app, cx| {
                                            app.export_favorites_bundle(window, cx);
                                        });
                                    }),
                            ),
                    )
                })
                .child(render_source_cycle_chip(
                    state,
                    state.browse_source,
                    view.clone(),
                    cx,
                ))
                .when(has_active_filters, |this| {
                    let v_clr_flt = view.clone();
                    this.child(
                        Button::new("browse-inline-reset")
                            .outline()
                            .xsmall()
                            .icon(IconName::RotateCcw)
                            .label(state.t("browse-reset-filters"))
                            .tooltip("Clear category, search, source, and attribute filters")
                            .on_click(move |_, window, cx| {
                                v_clr_flt.update(cx, |app, cx| {
                                    reset_all_browse_filters(app, window, cx);
                                });
                            }),
                    )
                })
                .when(!state.browse_results.is_empty(), |this| {
                    let v_sel_vis = view.clone();
                    let visible_slugs: Vec<String> =
                        state.browse_results.iter().map(|a| a.slug.clone()).collect();
                    this.child(
                        Button::new("browse-sel-visible")
                            .outline()
                            .xsmall()
                            .icon(IconName::Check)
                            .label(state.t("browse-select-visible"))
                            .tooltip("Select all currently visible apps for batch install or pack export")
                            .on_click(move |_, _, cx| {
                                let slugs = visible_slugs.clone();
                                v_sel_vis.update(cx, |app, cx| {
                                    for s in slugs {
                                        app.state.selected_catalog_slugs.insert(s);
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                }),
        )
        .when(
            matches!(
                state.browse_source,
                Some(
                    PackageSourceKind::Pipx
                        | PackageSourceKind::UvTool
                        | PackageSourceKind::Pip
                )
            ),
            |this| {
                let src = state.browse_source.unwrap_or(PackageSourceKind::Pipx);
                let v_inst_tool = view.clone();
                let cmd_example = match src {
                    PackageSourceKind::Pipx => "pipx install <package> (isolated environment, no Admin UAC)",
                    PackageSourceKind::UvTool => "uv tool install <package> (isolated environment, no Admin UAC)",
                    _ => "pip install <package> (global Python env — PEP 668 warning if externally managed)",
                };
                this.child(
                    h_flex()
                        .gap_3()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .p_3()
                        .rounded(px(10.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(cx.theme().primary.opacity(0.35))
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(format!(
                                            "Install {} package by exact PyPI package name",
                                            src.display_name()
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(cmd_example),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .w(px(260.0))
                                        .child(Input::new(&app_root.dev_tool_exact_input).small()),
                                )
                                .child(
                                    Button::new("browse-dev-exact-install")
                                        .primary()
                                        .small()
                                        .icon(IconName::Download)
                                        .label(format!("Install via {}", src.display_name()))
                                        .on_click(move |_, window, cx| {
                                            v_inst_tool.update(cx, |app, cx| {
                                                let raw = app
                                                    .dev_tool_exact_input
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .to_string();
                                                match altair_pm::validate_python_tool_name(&raw) {
                                                    Ok(clean) => {
                                                        app.dev_tool_exact_input.update(
                                                            cx,
                                                            |inp, cx| {
                                                                inp.set_value("", window, cx)
                                                            },
                                                        );
                                                        app.enqueue_package_op(
                                                            None,
                                                            clean.clone(),
                                                            clean,
                                                            src,
                                                            altair_core::QueueTaskKind::Install,
                                                            false,
                                                            window,
                                                            cx,
                                                        );
                                                    }
                                                    Err(err) => {
                                                        app.push_toast(
                                                            None,
                                                            format!("Invalid package name: {err}"),
                                                            Some(ToastLevel::Warning),
                                                            cx,
                                                        );
                                                    }
                                                }
                                            });
                                        }),
                                ),
                        ),
                )
            },
        )
        .when(!state.selected_catalog_slugs.is_empty(), |this| {
            let count = state.selected_catalog_slugs.len();
            let v_inst = view.clone();
            let v_pack = view.clone();
            let v_clr = view.clone();
            this.child(animate_pop_in(
                "browse-sel-bar-anim",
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
                        Button::new("browse-sel-install")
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
                        Button::new("browse-sel-pack")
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
                        Button::new("browse-sel-clear")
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

    let body = if state.browse_catalog_failed && state.browse_results.is_empty() {
        let retry = view.clone();
        EmptyState::new(
            "browse-catalog-error",
            IconName::TriangleAlert,
            state.t("browse-catalog-error-title"),
            state.t("browse-catalog-error-desc"),
        )
        .variant(EmptyStateVariant::Page)
        .tone(EmptyStateTone::Warning)
        .reduced_motion(state.effective_reduced_motion())
        .action(
            Button::new("browse-retry-catalog")
                .outline()
                .small()
                .icon(IconName::RefreshCw)
                .label(state.t("action-retry"))
                .on_click(move |_, _, cx| {
                    retry.update(cx, |app, cx| {
                        app.state.refresh_browse_results();
                        cx.notify();
                    });
                }),
        )
        .render(cx)
    } else if state.browse_results.is_empty()
        && (state.syncing_index
            || state.searching_winget
            || state.searching_github
            || state.searching_dev_tools)
    {
        let columns = super::discover::compute_discover_grid_cols(content_width, 3);
        let count = usize::from(columns) * 3;
        skeleton_card_grid(
            "browse-skel",
            columns,
            count,
            compact,
            state.effective_reduced_motion(),
            cx,
        )
        .into_any_element()
    } else if state.browse_results.is_empty() {
        let v_live = view.clone();
        let v_reset = view.clone();
        let reduced_motion = state.effective_reduced_motion();
        let provider_error = state
            .live_github_error
            .as_deref()
            .filter(|_| state.browse_source == Some(PackageSourceKind::GitHub))
            .or_else(|| {
                state.live_dev_tool_error.as_deref().filter(|_| {
                    state
                        .browse_source
                        .is_some_and(|s| s.is_dev_tool() || s == PackageSourceKind::MsStore)
                })
            });
        let live_source_offline = !state.is_effective_online()
            && state.browse_source.is_some_and(|s| {
                s == PackageSourceKind::GitHub || s == PackageSourceKind::MsStore || s.is_dev_tool()
            });
        let (icon, tone, empty_title, empty_desc) = if state.syncing_index {
            (
                IconName::Database,
                EmptyStateTone::Primary,
                state.t("loading-catalog-title"),
                state.t("loading-catalog-desc"),
            )
        } else if let Some(desc) = search_message {
            (
                IconName::RefreshCw,
                EmptyStateTone::Primary,
                state.t("loading-sources-title"),
                desc,
            )
        } else if live_source_offline {
            (
                IconName::WifiOff,
                EmptyStateTone::Warning,
                state.t("empty-offline-title"),
                state.t("empty-offline-desc"),
            )
        } else if let Some(err) = provider_error {
            (
                IconName::CloudOff,
                EmptyStateTone::Warning,
                state.t("empty-provider-unavailable-title"),
                err.to_string(),
            )
        } else {
            let is_search_miss = !live_q.is_empty() && !has_non_search_filters;
            let fallback_desc = match state.browse_source {
                Some(PackageSourceKind::MsStore) => {
                    "Type 2+ characters above to search Microsoft Store apps (`winget search --source msstore`)."
                        .to_string()
                }
                Some(PackageSourceKind::Npm) => {
                    "Type 2+ characters above to search the live npm registry (global `npm install -g`)."
                        .to_string()
                }
                Some(PackageSourceKind::DotNet) => {
                    "Type 2+ characters above to search NuGet .NET global tools (`dotnet tool install --global`)."
                        .to_string()
                }
                Some(PackageSourceKind::Cargo) => {
                    "Type 2+ characters above to search crates.io Rust binaries (`cargo install --locked`)."
                        .to_string()
                }
                Some(PackageSourceKind::PowerShellGallery) => {
                    "Type 2+ characters above to search PowerShell Gallery modules (CurrentUser scope)."
                        .to_string()
                }
                Some(PackageSourceKind::Bun) => {
                    "Type 2+ characters above to search npm packages for global Bun (`bun add -g`)."
                        .to_string()
                }
                Some(PackageSourceKind::Vcpkg) => {
                    "Type 2+ characters above to search classic-mode vcpkg ports (`vcpkg search`)."
                        .to_string()
                }
                Some(
                    PackageSourceKind::Pipx | PackageSourceKind::UvTool | PackageSourceKind::Pip,
                ) => {
                    "PyPI does not provide a live search API — enter the exact package name in the panel above to install."
                        .to_string()
                }
                _ if !is_search_miss && has_non_search_filters => {
                    state.t("empty-browse-filtered-desc")
                }
                _ => state.t("empty-browse-desc"),
            };
            (
                if is_search_miss {
                    IconName::SearchX
                } else {
                    IconName::FunnelX
                },
                EmptyStateTone::Neutral,
                if !live_q.is_empty() {
                    state.t("empty-browse-title")
                } else {
                    state.t("empty-filtered-title")
                },
                fallback_desc,
            )
        };

        let primary_action = if busy {
            None
        } else if has_non_search_filters {
            Some(
                Button::new("browse-reset-filters")
                    .outline()
                    .small()
                    .icon(IconName::RotateCcw)
                    .label(state.t("empty-clear-filters-cta"))
                    .tooltip("Clear category, source, and attribute filters (keeps search query)")
                    .on_click(move |_, _, cx| {
                        v_reset.update(cx, |app, cx| {
                            clear_browse_filters_keeping_search(app, cx);
                        });
                    })
                    .into_any_element(),
            )
        } else if !live_q.is_empty() {
            Some(
                Button::new("browse-clear-search")
                    .outline()
                    .small()
                    .label(state.t("empty-clear-search-cta"))
                    .on_click(move |_, window, cx| {
                        v_reset.update(cx, |app, cx| reset_all_browse_filters(app, window, cx));
                    })
                    .into_any_element(),
            )
        } else {
            None
        };

        let mut secondary_actions: Vec<AnyElement> = Vec::new();
        let can_search = live_q.len() >= 2 && !busy && !has_result_filters;
        if can_search && state.settings.enable_winget {
            let q_wg = live_q.clone();
            let v_wg = v_live.clone();
            secondary_actions.push(
                Button::new("browse-live-search")
                    .outline()
                    .small()
                    .icon(IconName::Search)
                    .label(format!("Search WinGet for \"{q_wg}\""))
                    .on_click(move |_, _, cx| {
                        let q = q_wg.clone();
                        v_wg.update(cx, |app, cx| {
                            app.state.browse_source = Some(PackageSourceKind::Winget);
                            app.trigger_live_winget_search(&q, 0, cx);
                            app.state.refresh_browse_results();
                            cx.notify();
                        });
                    })
                    .into_any_element(),
            );
        }
        if can_search && state.settings.enable_github_releases && state.is_effective_online() {
            let q_gh = live_q.clone();
            let v_gh = v_live;
            secondary_actions.push(
                Button::new("browse-live-github")
                    .outline()
                    .small()
                    .icon(IconName::Github)
                    .label(format!("Search GitHub for \"{q_gh}\""))
                    .on_click(move |_, _, cx| {
                        let q = q_gh.clone();
                        v_gh.update(cx, |app, cx| {
                            app.state.browse_source = Some(PackageSourceKind::GitHub);
                            app.trigger_live_github_search(&q, 0, cx);
                            app.state.refresh_browse_results();
                            cx.notify();
                        });
                    })
                    .into_any_element(),
            );
        }

        EmptyState::new("browse-empty-card", icon, empty_title, empty_desc)
            .variant(EmptyStateVariant::Page)
            .tone(tone)
            .reduced_motion(reduced_motion)
            .action_opt(primary_action)
            .secondary_actions(secondary_actions)
            .render(cx)
    } else {
        let base_row_h: f32 = if compact { 156.0 } else { 174.0 };
        let columns = super::discover::compute_discover_grid_cols(content_width, 3);
        let stride = usize::from(columns);
        let row_count = state.browse_results.len().div_ceil(stride);
        let item_sizes: Rc<Vec<Size<Pixels>>> = Rc::new(
            (0..row_count)
                .map(|row_idx| {
                    let range = browse_row(row_idx, stride, state.browse_results.len());
                    let has_active = state.browse_results[range]
                        .iter()
                        .any(|app| state.active_task_for_app(app).is_some());
                    let h = if has_active {
                        base_row_h + 16.0
                    } else {
                        base_row_h
                    };
                    size(px(1.0), px(h))
                })
                .collect(),
        );
        let scroll_handle = app_root.browse_scroll_handle.clone();
        if app_root.last_browse_scroll_seq.get() != state.browse_filter_seq {
            app_root.last_browse_scroll_seq.set(state.browse_filter_seq);
            scroll_handle.scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
        }
        let wheel_handle = scroll_handle.base_handle().clone();
        let reduced_motion = state.effective_reduced_motion();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                v_virtual_list(
                    view.clone(),
                    "browse-vlist",
                    item_sizes,
                    move |app_view, range, window, cx| {
                        let view_ent = cx.entity();
                        let state = &app_view.state;
                        let compact_row = state.settings.card_density == CardDensity::Compact;
                        let results = &state.browse_results;
                        let mut rows = Vec::with_capacity(range.len());

                        for row_idx in range {
                            let range = browse_row(row_idx, stride, results.len());
                            if range.is_empty() {
                                break;
                            }
                            let cards: Vec<AnyElement> = results[range]
                                .iter()
                                .map(|app| {
                                    let installed = state.find_installed_for_app(app);
                                    let active_task = state.active_task_for_app(app);
                                    let is_selected =
                                        state.selected_catalog_slugs.contains(&app.slug);
                                    let is_fav = state.is_catalog_app_favorited(app);
                                    let app_fav = app.clone();
                                    let share_name = app.name.clone();
                                    let share_tip = state.t("share-tooltip-smart");
                                    let slug_sel = app.slug.clone();
                                    let slug_open = app.slug.clone();
                                    let slug_act = app.slug.clone();
                                    let v_sel = view_ent.clone();
                                    let v_fav = view_ent.clone();
                                    let v_share = view_ent.clone();
                                    let v_open = view_ent.clone();
                                    let v_act = view_ent.clone();
                                    render_app_card_with_selection(
                                        "browse",
                                        app,
                                        state.icon_paths.get(&app.slug).map(|p| p.as_path()),
                                        installed,
                                        active_task,
                                        compact_row,
                                        is_selected,
                                        is_fav,
                                        &share_tip,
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
                                        move |_url, _, cx| {
                                            let nm = share_name.clone();
                                            v_share.update(cx, |this, cx| {
                                                let msg = this.state.tf(
                                                    "share-copied-toast",
                                                    &[("app", altair_core::FluentValue::from(nm))],
                                                );
                                                this.push_toast(
                                                    None,
                                                    msg,
                                                    Some(ToastLevel::Success),
                                                    cx,
                                                );
                                            });
                                        },
                                        cx,
                                        move |_, cx| {
                                            let s = slug_open.clone();
                                            v_open.update(cx, |this, cx| {
                                                this.open_app_detail(&s, cx)
                                            });
                                        },
                                        move |action, window, cx| {
                                            let s = slug_act.clone();
                                            v_act.update(cx, |this, cx| match action {
                                                CardAction::OpenDetail => {
                                                    this.open_app_detail(&s, cx)
                                                }
                                                CardAction::Install => this
                                                    .enqueue_install_by_slug(
                                                        &s, false, false, window, cx,
                                                    ),
                                                CardAction::Update => {
                                                    this.enqueue_upgrade_by_slug(&s, window, cx)
                                                }
                                            });
                                        },
                                    )
                                    .into_any_element()
                                })
                                .collect();

                            let row_el = div()
                                .id(SharedString::from(format!("browse-row-{row_idx}")))
                                .w_full()
                                .pb_3()
                                .child(div().grid().grid_cols(columns).gap_3().children(cards));

                            rows.push(attach_smooth_scroll(
                                row_el,
                                "browse-smooth-scroll",
                                wheel_handle.clone(),
                                reduced_motion,
                                window,
                                cx,
                            ));
                        }
                        rows
                    },
                )
                .track_scroll(&scroll_handle),
            )
            .vertical_scrollbar(&scroll_handle)
            .into_any_element()
    };

    sticky_page_viewport(header, body, cx)
}

fn active_search_source(
    selected: Option<PackageSourceKind>,
    winget: bool,
    github: bool,
    tools: bool,
) -> Option<PackageSourceKind> {
    match selected {
        Some(PackageSourceKind::GitHub) if github => selected,
        Some(source) if tools && (source.is_dev_tool() || source == PackageSourceKind::MsStore) => {
            selected
        }
        None | Some(PackageSourceKind::Winget) if winget => Some(PackageSourceKind::Winget),
        _ => None,
    }
}

fn clear_browse_filters_keeping_search(app: &mut AltairApp, cx: &mut Context<AltairApp>) {
    app.state.clear_browse_filters();
    app.state.refresh_browse_results();
    cx.notify();
}

fn reset_all_browse_filters(app: &mut AltairApp, window: &mut Window, cx: &mut Context<AltairApp>) {
    app.state.search_text.clear();
    app.search_input.update(cx, |inp, cx| {
        inp.set_value("", window, cx);
    });
    clear_browse_filters_keeping_search(app, cx);
}

fn render_install_filter_chip(
    state: &crate::state::AltairState,
    current: BrowseInstallFilter,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let label = match current {
        BrowseInstallFilter::All => state.t("browse-status-default"),
        BrowseInstallFilter::NotInstalled => state.t("browse-status-not-installed"),
        BrowseInstallFilter::Installed => state.t("browse-status-installed"),
    };
    filter_chip_with_hint(
        "flt-install-status",
        &label,
        current != BrowseInstallFilter::All,
        None,
        Some("Cycle install status filter: Default setting / Not Installed / Installed"),
        cx,
        move |_, cx| {
            view.update(cx, |app, cx| {
                app.state.browse_install_filter = app.state.browse_install_filter.next();
                app.state.refresh_browse_results();
                cx.notify();
            });
        },
    )
}

fn render_source_cycle_chip(
    state: &crate::state::AltairState,
    current: Option<PackageSourceKind>,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let label = match current {
        None => state.t("browse-src-curated"),
        Some(PackageSourceKind::Unknown) => state.t("browse-src-all"),
        Some(src) => format!("Source: {}", src.display_name()),
    };
    filter_chip_with_hint(
        "flt-src",
        &label,
        current.is_some(),
        None,
        Some("Cycle package source filter (including enabled global developer-tool providers)"),
        cx,
        move |_, cx| {
            view.update(cx, |app, cx| {
                let mut cycle: Vec<Option<PackageSourceKind>> = vec![
                    None,
                    Some(PackageSourceKind::Winget),
                    Some(PackageSourceKind::Scoop),
                    Some(PackageSourceKind::GitHub),
                    Some(PackageSourceKind::Chocolatey),
                ];
                if app.state.settings.enable_msstore {
                    cycle.push(Some(PackageSourceKind::MsStore));
                }
                for dev_src in [
                    PackageSourceKind::Npm,
                    PackageSourceKind::Pipx,
                    PackageSourceKind::UvTool,
                    PackageSourceKind::DotNet,
                    PackageSourceKind::Cargo,
                    PackageSourceKind::PowerShellGallery,
                    PackageSourceKind::Bun,
                    PackageSourceKind::Pip,
                    PackageSourceKind::Vcpkg,
                ] {
                    if app.state.settings.is_source_enabled(dev_src) {
                        cycle.push(Some(dev_src));
                    }
                }
                let next_idx = cycle
                    .iter()
                    .position(|s| *s == app.state.browse_source)
                    .map(|i| (i + 1) % cycle.len())
                    .unwrap_or(0);
                app.state.browse_source = cycle[next_idx];
                let q = app.state.search_text.clone();
                if q.trim().len() >= 2 {
                    match app.state.browse_source {
                        Some(PackageSourceKind::GitHub) => {
                            app.trigger_live_github_search(&q, 0, cx);
                        }
                        Some(
                            src @ (PackageSourceKind::MsStore
                            | PackageSourceKind::Npm
                            | PackageSourceKind::DotNet
                            | PackageSourceKind::Cargo
                            | PackageSourceKind::PowerShellGallery
                            | PackageSourceKind::Bun
                            | PackageSourceKind::Vcpkg),
                        ) => {
                            app.trigger_dev_tool_search(src, &q, 0, cx);
                        }
                        _ => {}
                    }
                }
                app.state.refresh_browse_results();
                cx.notify();
            });
        },
    )
}

#[cfg(test)]
mod search_feedback_tests {
    use super::{PackageSourceKind, active_search_source};

    #[test]
    fn unrelated_background_searches_do_not_hide_empty_state_actions() {
        use PackageSourceKind::{GitHub, Npm, Scoop, Winget};
        assert_eq!(
            active_search_source(Some(GitHub), true, true, false),
            Some(GitHub)
        );
        assert_eq!(
            active_search_source(Some(Npm), true, false, true),
            Some(Npm)
        );
        assert_eq!(active_search_source(Some(Scoop), true, true, true), None);
        assert_eq!(active_search_source(None, true, false, false), Some(Winget));
    }
}

#[cfg(test)]
mod responsive_grid_tests {
    #[test]
    fn responsive_rows_cover_each_card_once_even_after_a_resize() {
        for columns in 1..=3 {
            for count in 0_usize..=250 {
                let rows = count.div_ceil(columns);
                let indices = (0..rows).flat_map(|i| super::browse_row(i, columns, count));
                assert!(indices.eq(0..count));
                assert!(super::browse_row(rows, columns, count).is_empty());
            }
        }
    }
}
