use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill, filter_chip_with_hint,
    kpi_stat_card, loading_banner, segmented_bar, skeleton_row_list, sticky_page, table_col_header,
    table_data_row, table_header_row, table_shell,
};
use crate::state::{AltairState, StartupFilter, StartupSortMode};
use altair_core::CardDensity;
use altair_pm::StartupAppEntry;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 5: Argus-inspired Windows Startup Apps Manager (Registry, Startup Folders, Tasks & MSIX).
pub fn render_startup_section(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> impl IntoElement {
    let q = state.search_text.trim().to_ascii_lowercase();
    let pinned = &state.settings.pinned_startup_ids;
    let is_pinned = |id: &str| pinned.iter().any(|p| p == id);

    let mut entries: Vec<&StartupAppEntry> = state
        .startup_apps
        .iter()
        .filter(|e| {
            if !state.startup_show_hidden && e.is_hidden {
                return false;
            }
            if !q.is_empty() {
                let hit = e.name.to_ascii_lowercase().contains(&q)
                    || e.command.to_ascii_lowercase().contains(&q)
                    || e.location.display_label().to_ascii_lowercase().contains(&q)
                    || e.publisher
                        .as_deref()
                        .is_some_and(|p| p.to_ascii_lowercase().contains(&q));
                if !hit {
                    return false;
                }
            }
            match state.startup_filter {
                StartupFilter::All => true,
                StartupFilter::Enabled => e.enabled,
                StartupFilter::Disabled => !e.enabled,
                StartupFilter::Admin => e.requires_admin(),
                StartupFilter::Missing => !e.target_exists,
            }
        })
        .collect();

    entries.sort_by(|a, b| {
        let pin_ord = is_pinned(&b.id).cmp(&is_pinned(&a.id));
        if pin_ord != std::cmp::Ordering::Equal {
            return pin_ord;
        }
        let primary = match state.startup_sort {
            StartupSortMode::Name => a
                .name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase()),
            StartupSortMode::Status => b.enabled.cmp(&a.enabled),
            StartupSortMode::Scope => a.location.scope_label().cmp(b.location.scope_label()),
            StartupSortMode::Location => a.location.short_badge().cmp(b.location.short_badge()),
        };
        let ordered = if state.startup_sort_desc {
            primary.reverse()
        } else {
            primary
        };
        ordered.then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });

    let v_refresh = view.clone();
    let v_hidden = view.clone();
    let v_sort = view.clone();
    let v_dir = view.clone();
    let total_entries = state.startup_apps.len();
    let enabled_total = state.startup_apps.iter().filter(|e| e.enabled).count();
    let disabled_total = total_entries.saturating_sub(enabled_total);
    let admin_total = state
        .startup_apps
        .iter()
        .filter(|e| e.requires_admin())
        .count();
    let hidden_count = state.startup_apps.iter().filter(|e| e.is_hidden).count();
    let missing_removable_count = state
        .startup_apps
        .iter()
        .filter(|e| (state.startup_show_hidden || !e.is_hidden) && e.is_removable_missing())
        .count();
    let v_clean_missing = view.clone();
    let v_clean_kpi = view.clone();
    let v_en_bulk = view.clone();
    let v_dis_bulk = view.clone();
    let v_del_bulk = view.clone();
    let v_clr_bulk = view.clone();
    let sel_count = state.selected_startup_ids.len();
    let removable_sel_count = state
        .startup_apps
        .iter()
        .filter(|e| state.selected_startup_ids.contains(&e.id) && e.can_delete())
        .count();

    let st_kpi_strip = h_flex()
        .w_full()
        .gap_3()
        .flex_wrap()
        .child(kpi_stat_card(
            "Total Entries",
            &if total_entries == 1 {
                "1 Entry".to_string()
            } else {
                format!("{total_entries} Entries")
            },
            Some(&format!(
                "{} shown • {hidden_count} hidden/system",
                entries.len()
            )),
            None,
            None,
            None,
            cx,
        ))
        .child(kpi_stat_card(
            "Enabled at Sign-In",
            &format!("{enabled_total} Active"),
            Some(&format!("{disabled_total} paused")),
            (enabled_total > 0).then_some(cx.theme().success),
            None,
            Some(
                segmented_bar(
                    &[
                        (enabled_total as f32, cx.theme().success),
                        (
                            disabled_total as f32,
                            cx.theme().muted_foreground.opacity(0.5),
                        ),
                        (missing_removable_count as f32, cx.theme().danger),
                    ],
                    6.0,
                    cx,
                )
                .into_any_element(),
            ),
            cx,
        ))
        .child(kpi_stat_card(
            "Admin Scope",
            &format!("{admin_total} System"),
            Some("HKLM / Common / Machine tasks"),
            (admin_total > 0).then_some(cx.theme().warning),
            None,
            None,
            cx,
        ))
        .child(kpi_stat_card(
            "Missing Targets",
            &format!("{missing_removable_count} Broken"),
            Some(if missing_removable_count == 0 {
                "No orphaned entries"
            } else {
                "Executables no longer on disk"
            }),
            (missing_removable_count > 0).then_some(cx.theme().danger),
            (missing_removable_count > 0).then(|| {
                Button::new("st-kpi-clean")
                    .outline()
                    .xsmall()
                    .label("Clean")
                    .on_click(move |_, _, cx| {
                        v_clean_kpi.update(cx, |app, cx| {
                            app.request_cleanup_missing_startup(cx);
                        });
                    })
                    .into_any_element()
            }),
            None,
            cx,
        ));

    let header = v_flex()
        .gap_3()
        .w_full()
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
                                .child(state.t("startup-title")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} shown • {enabled_total} active at sign-in (Registry, Folders, Scheduled Tasks & MSIX)",
                                    entries.len()
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("startup-refresh")
                                .primary()
                                .small()
                                .icon(IconName::RefreshCw)
                                .loading(state.loading_startup_apps)
                                .label(state.t("startup-rescan"))
                                .tooltip("Re-scan Registry Run keys, Startup folders, Scheduled Tasks, and MSIX apps")
                                .on_click(move |_, _, cx| {
                                    v_refresh.update(cx, |app, cx| app.refresh_startup_apps(cx));
                                }),
                        )
                        .when(missing_removable_count > 0, |row| {
                            row.child(
                                Button::new("startup-clean-missing")
                                    .danger()
                                    .outline()
                                    .small()
                                    .icon(IconName::Trash)
                                    .label(format!(
                                        "Clean Missing ({missing_removable_count})"
                                    ))
                                    .tooltip("Safely review and remove orphaned startup registrations whose target executable no longer exists on disk")
                                    .on_click(move |_, _, cx| {
                                        v_clean_missing.update(cx, |app, cx| {
                                            app.request_cleanup_missing_startup(cx);
                                        });
                                    }),
                            )
                        }),
                ),
        )
        // 4-card KPI Summary Strip
        .child(st_kpi_strip)
        // Filter Tabs & Toolbar
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .children(
                            [
                                ("All", StartupFilter::All, "Show discovered Windows startup items"),
                                ("Enabled", StartupFilter::Enabled, "Entries currently allowed at sign-in"),
                                ("Disabled", StartupFilter::Disabled, "Entries disabled via StartupApproved / Task Scheduler"),
                                ("Admin Scope", StartupFilter::Admin, "All-users HKLM, Common Folder, or Machine Tasks (auto-elevates via UAC)"),
                            ]
                            .into_iter()
                            .map(|(lbl, filt, hint)| (lbl.to_string(), filt, hint))
                            .chain(std::iter::once((
                                if missing_removable_count > 0 {
                                    format!("Missing Target ({missing_removable_count})")
                                } else {
                                    "Missing Target".to_string()
                                },
                                StartupFilter::Missing,
                                "Orphan entries whose target executable no longer exists on disk",
                            )))
                            .map(|(lbl, filt, hint)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("st-filt-{filt:?}"),
                                    &lbl,
                                    state.startup_filter == filt,
                                    None,
                                    Some(hint),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.startup_filter = filt;
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        )
                        .child(filter_chip_with_hint(
                            "st-show-hidden",
                            &format!("Hidden & System ({hidden_count})"),
                            state.startup_show_hidden,
                            Some(IconName::EyeOff),
                            Some("Include hidden Windows scheduled tasks, system components, and broken target entries"),
                            cx,
                            move |_, cx| {
                                v_hidden.update(cx, |app, cx| {
                                    app.state.startup_show_hidden = !app.state.startup_show_hidden;
                                    cx.notify();
                                });
                            },
                        )),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child({
                            let current_sort = state.startup_sort;
                            let sort_options = [
                                (StartupSortMode::Name, "Name"),
                                (StartupSortMode::Status, "Status"),
                                (StartupSortMode::Scope, "Scope"),
                                (StartupSortMode::Location, "Source"),
                            ];
                            Button::new("startup-sort-mode")
                                .outline()
                                .small()
                                .icon(IconName::ArrowUpDown)
                                .label(format!("{}  ▾", current_sort.label()))
                                .tooltip("Choose startup sort column (Pinned items stay first)")
                                .dropdown_menu(move |menu, _, _| {
                                    let mut m = menu;
                                    for (mode, lbl) in sort_options {
                                        let v_pick = v_sort.clone();
                                        m = m.item(
                                            PopupMenuItem::new(lbl)
                                                .checked(current_sort == mode)
                                                .on_click(move |_, _, cx| {
                                                    v_pick.update(cx, |app, cx| {
                                                        app.state.startup_sort = mode;
                                                        cx.notify();
                                                    });
                                                }),
                                        );
                                    }
                                    m
                                })
                        })
                        .child(
                            Button::new("startup-sort-dir")
                                .outline()
                                .small()
                                .icon(if state.startup_sort_desc {
                                    IconName::ArrowDown
                                } else {
                                    IconName::ArrowUp
                                })
                                .tooltip("Toggle ascending / descending order")
                                .on_click(move |_, _, cx| {
                                    v_dir.update(cx, |app, cx| {
                                        app.state.startup_sort_desc = !app.state.startup_sort_desc;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("st-bulk-actions")
                                .when(sel_count > 0, |b| b.primary())
                                .when(sel_count == 0, |b| b.outline())
                                .small()
                                .disabled(sel_count == 0)
                                .label(format!("Bulk Actions ({sel_count})  ▾"))
                                .tooltip("Enable, disable, or delete selected startup entries")
                                .dropdown_menu(move |menu, _, _| {
                                    let v1 = v_en_bulk.clone();
                                    let v2 = v_dis_bulk.clone();
                                    let v3 = v_del_bulk.clone();
                                    let v4 = v_clr_bulk.clone();
                                    let mut m = menu
                                        .min_w(px(200.0))
                                        .item(
                                            PopupMenuItem::new("Enable Selected")
                                                .icon(IconName::Check)
                                                .on_click(move |_, _, cx| {
                                                    v1.update(cx, |app, cx| {
                                                        app.set_selected_startup_enabled(true, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Disable Selected")
                                                .icon(IconName::Pause)
                                                .on_click(move |_, _, cx| {
                                                    v2.update(cx, |app, cx| {
                                                        app.set_selected_startup_enabled(false, cx);
                                                    });
                                                }),
                                        );
                                    if removable_sel_count > 0 {
                                        m = m.separator().item(
                                            PopupMenuItem::new(format!(
                                                "Delete Selected ({removable_sel_count})"
                                            ))
                                            .icon(IconName::Trash)
                                            .on_click(move |_, _, cx| {
                                                v3.update(cx, |app, cx| {
                                                    app.request_delete_selected_startup(cx);
                                                });
                                            }),
                                        );
                                    }
                                    m.separator().item(
                                        PopupMenuItem::new("Clear Selection")
                                            .icon(IconName::X)
                                            .on_click(move |_, _, cx| {
                                                v4.update(cx, |app, cx| {
                                                    app.state.selected_startup_ids.clear();
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                }),
                        ),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .px_3()
                .py_1p5()
                .rounded(px(9.0))
                .bg(cx.theme().warning.opacity(0.08))
                .border_1()
                .border_color(cx.theme().warning.opacity(0.28))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .xsmall()
                        .text_color(cx.theme().warning),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .child("Protected OS & MSIX tasks stay read-only • All-Users entries prompt UAC • Deleted shortcuts move safely to Recycle Bin / backup."),
                ),
        );

    let reduced_motion = state.effective_reduced_motion();
    let body = if state.loading_startup_apps && state.startup_apps.is_empty() {
        let row_h = match state.settings.card_density {
            CardDensity::Compact => 54.0,
            CardDensity::Comfortable => 64.0,
            CardDensity::Spacious => 74.0,
        };
        v_flex()
            .gap_3()
            .w_full()
            .child(loading_banner(&state.t("loading-startup-desc"), cx))
            .child(skeleton_row_list("st-skel", 6, row_h, reduced_motion, cx))
            .into_any_element()
    } else if entries.is_empty() {
        if state.startup_apps.is_empty() {
            let v_rescan_empty = view.clone();
            EmptyState::new(
                "st-empty-none",
                IconName::CalendarCheck,
                state.t("empty-startup-title"),
                state.t("empty-startup-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Primary)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("st-empty-rescan")
                    .outline()
                    .small()
                    .icon(IconName::RefreshCw)
                    .disabled(state.loading_startup_apps)
                    .label(state.t("empty-startup-cta"))
                    .on_click(move |_, _, cx| {
                        v_rescan_empty.update(cx, |app, cx| app.refresh_startup_apps(cx));
                    }),
            )
            .render(cx)
        } else {
            let has_filter_chip =
                state.startup_filter != StartupFilter::All || !state.startup_show_hidden;
            let has_search = !q.is_empty();
            let v_clr = view.clone();
            let cta = if has_filter_chip {
                Some(
                    Button::new("st-empty-clear-flt")
                        .outline()
                        .small()
                        .label(state.t("empty-clear-filters-cta"))
                        .on_click(move |_, _, cx| {
                            v_clr.update(cx, |app, cx| {
                                app.state.startup_filter = StartupFilter::All;
                                app.state.startup_show_hidden = true;
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                )
            } else if has_search {
                Some(
                    Button::new("st-empty-clear-q")
                        .outline()
                        .small()
                        .label(state.t("empty-clear-search-cta"))
                        .on_click(move |_, window, cx| {
                            v_clr.update(cx, |app, cx| {
                                app.state.search_text.clear();
                                app.search_input
                                    .update(cx, |inp, cx| inp.set_value("", window, cx));
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                )
            } else {
                None
            };
            EmptyState::new(
                "st-empty-filtered",
                IconName::FunnelX,
                state.t("empty-filtered-title"),
                state.t("empty-startup-filtered-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Neutral)
            .reduced_motion(reduced_motion)
            .action_opt(cta)
            .render(cx)
        }
    } else {
        const ST_COL_CHK: f32 = 28.0;
        const ST_COL_SRC: f32 = 148.0;
        const ST_COL_STATUS: f32 = 112.0;
        const ST_COL_TOGGLE: f32 = 56.0;
        const ST_COL_ACTION: f32 = 96.0;

        let visible_ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
        let all_selected = !visible_ids.is_empty()
            && visible_ids
                .iter()
                .all(|id| state.selected_startup_ids.contains(id));
        let v_sel_all = view.clone();
        let v_hdr_name = view.clone();

        let table_hdr = table_header_row(cx)
            .child(
                h_flex()
                    .w(px(ST_COL_CHK))
                    .flex_shrink_0()
                    .justify_center()
                    .child(
                        Button::new("st-hdr-sel-all")
                            .ghost()
                            .xsmall()
                            .icon(if all_selected {
                                IconName::Check
                            } else {
                                IconName::Square
                            })
                            .tooltip(if all_selected {
                                "Clear selection"
                            } else {
                                "Select all visible entries"
                            })
                            .on_click(move |_, _, cx| {
                                let ids = visible_ids.clone();
                                v_sel_all.update(cx, |app, cx| {
                                    if all_selected {
                                        app.state.selected_startup_ids.clear();
                                    } else {
                                        for id in ids {
                                            app.state.selected_startup_ids.insert(id);
                                        }
                                    }
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div()
                    .id("st-hdr-sort-name")
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .hover(|s| s.text_color(cx.theme().foreground))
                    .on_click(move |_, _, cx| {
                        v_hdr_name.update(cx, |app, cx| {
                            if app.state.startup_sort == StartupSortMode::Name {
                                app.state.startup_sort_desc = !app.state.startup_sort_desc;
                            } else {
                                app.state.startup_sort = StartupSortMode::Name;
                                app.state.startup_sort_desc = false;
                            }
                            cx.notify();
                        });
                    })
                    .child(table_col_header("Entry & Command", None, false)),
            )
            .child(table_col_header("Source & Scope", Some(ST_COL_SRC), false))
            .child(table_col_header("Status", Some(ST_COL_STATUS), false))
            .child(table_col_header("On", Some(ST_COL_TOGGLE), false))
            .child(table_col_header("Action", Some(ST_COL_ACTION), true));

        table_shell(cx)
            .child(table_hdr)
            .children(entries.into_iter().enumerate().map(|(idx, entry)| {
                let cloned_toggle = entry.clone();
                let cloned_del = entry.clone();
                let cloned_open = entry.clone();
                let is_selected = state.selected_startup_ids.contains(&entry.id);
                let pinned_item = is_pinned(&entry.id);
                let id_sel = entry.id.clone();
                let id_pin = entry.id.clone();
                let v_sel = view.clone();
                let v_pin = view.clone();
                let v_open = view.clone();
                let v_toggle = view.clone();
                let v_del = view.clone();
                let subtitle = match (&entry.publisher, &entry.description) {
                    (Some(pub_name), Some(desc)) => format!("{pub_name} — {desc}"),
                    (Some(pub_name), None) => pub_name.clone(),
                    (None, Some(desc)) => desc.clone(),
                    (None, None) => String::new(),
                };

                let row_py = match state.settings.card_density {
                    CardDensity::Compact => px(6.0),
                    CardDensity::Comfortable => px(10.0),
                    CardDensity::Spacious => px(14.0),
                };
                table_data_row(
                    SharedString::from(format!("st-row-{idx}")),
                    is_selected,
                    idx % 2 == 1,
                    cx,
                )
                .px_4()
                .py(row_py)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_3()
                        // Col 1: Checkbox
                        .child(
                            h_flex()
                                .w(px(ST_COL_CHK))
                                .flex_shrink_0()
                                .justify_center()
                                .child(
                                    Button::new(SharedString::from(format!("st-chk-{idx}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(if is_selected {
                                            IconName::Check
                                        } else {
                                            IconName::Square
                                        })
                                        .on_click(move |_, _, cx| {
                                            let id = id_sel.clone();
                                            v_sel.update(cx, |app, cx| {
                                                if !app.state.selected_startup_ids.remove(&id) {
                                                    app.state.selected_startup_ids.insert(id);
                                                }
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                        // Col 2: Entry & Command
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .items_center()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(entry.name.clone()),
                                        )
                                        .when(pinned_item, |row| {
                                            row.child(
                                                div()
                                                    .text_xs()
                                                    .font_bold()
                                                    .text_color(cx.theme().warning)
                                                    .child("★"),
                                            )
                                        })
                                        .when(!subtitle.is_empty(), |row| {
                                            row.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().accent)
                                                    .truncate()
                                                    .child(format!("• {subtitle}")),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(entry.command.clone()),
                                ),
                        )
                        // Col 3: Source & Scope
                        .child(
                            h_flex()
                                .w(px(ST_COL_SRC))
                                .flex_shrink_0()
                                .items_center()
                                .gap_1()
                                .flex_wrap()
                                .child(badge_pill(
                                    entry.location.short_badge(),
                                    cx.theme().primary,
                                    cx.theme().primary.opacity(0.14),
                                ))
                                .child(badge_pill(
                                    entry.location.scope_label(),
                                    if entry.requires_admin() {
                                        cx.theme().warning
                                    } else {
                                        cx.theme().muted_foreground
                                    },
                                    if entry.requires_admin() {
                                        cx.theme().warning.opacity(0.15)
                                    } else {
                                        cx.theme().secondary
                                    },
                                )),
                        )
                        // Col 4: Status
                        .child(
                            h_flex()
                                .w(px(ST_COL_STATUS))
                                .flex_shrink_0()
                                .items_center()
                                .gap_1()
                                .flex_wrap()
                                .child(if !entry.target_exists {
                                    badge_pill(
                                        "Missing",
                                        cx.theme().danger,
                                        cx.theme().danger.opacity(0.16),
                                    )
                                } else if !entry.can_delete() {
                                    badge_pill(
                                        "Protected",
                                        cx.theme().info,
                                        cx.theme().info.opacity(0.15),
                                    )
                                } else if entry.is_hidden {
                                    badge_pill(
                                        "Hidden",
                                        cx.theme().muted_foreground,
                                        cx.theme().secondary,
                                    )
                                } else if entry.enabled {
                                    badge_pill(
                                        "Enabled",
                                        cx.theme().success,
                                        cx.theme().success.opacity(0.15),
                                    )
                                } else {
                                    badge_pill(
                                        "Disabled",
                                        cx.theme().muted_foreground,
                                        cx.theme().secondary,
                                    )
                                }),
                        )
                        // Col 5: Toggle Switch
                        .child(
                            h_flex()
                                .w(px(ST_COL_TOGGLE))
                                .flex_shrink_0()
                                .items_center()
                                .child(
                                    Switch::new(SharedString::from(format!("st-toggle-{idx}")))
                                        .checked(entry.enabled)
                                        .tooltip(if entry.requires_admin() {
                                            "Toggle machine startup entry (prompts Administrator UAC automatically)"
                                        } else if entry.enabled {
                                            "Disable auto-start at sign-in"
                                        } else {
                                            "Re-enable auto-start at sign-in"
                                        })
                                        .on_click(move |checked, _, cx| {
                                            let target = cloned_toggle.clone();
                                            let desired = *checked;
                                            v_toggle.update(cx, |app, cx| {
                                                app.toggle_startup_entry(target, desired, cx);
                                            });
                                        }),
                                ),
                        )
                        // Col 6: Actions
                        .child(
                            h_flex()
                                .w(px(ST_COL_ACTION))
                                .flex_shrink_0()
                                .justify_end()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new(SharedString::from(format!("st-pin-{idx}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Star)
                                        .tooltip(if pinned_item {
                                            "Unpin from top of Startup list"
                                        } else {
                                            "Pin entry to top of Startup list"
                                        })
                                        .when(pinned_item, |b| b.primary())
                                        .on_click(move |_, _, cx| {
                                            let id = id_pin.clone();
                                            v_pin.update(cx, |app, cx| {
                                                app.toggle_pin_startup_entry(id, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("st-open-{idx}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::FolderOpen)
                                        .tooltip("Open target executable folder in Explorer")
                                        .on_click(move |_, _, cx| {
                                            let target = cloned_open.clone();
                                            v_open.update(cx, |app, cx| {
                                                app.open_startup_target_location(&target, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("st-del-{idx}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Trash)
                                        .disabled(!entry.can_delete())
                                        .tooltip(if entry.can_delete() {
                                            "Remove startup registration (with confirmation)"
                                        } else {
                                            "Protected system/MSIX startup entries cannot be deleted"
                                        })
                                        .on_click(move |_, _, cx| {
                                            let target = cloned_del.clone();
                                            v_del.update(cx, |app, cx| {
                                                app.request_delete_startup_entry(target, cx);
                                            });
                                        }),
                                ),
                        ),
                )
            }))
            .into_any_element()
    };

    sticky_page(
        "scroll-startup",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}
