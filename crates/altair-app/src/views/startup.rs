use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill, filter_chip_with_hint,
    loading_banner, selectable_hover_row, skeleton_row_list, sticky_page,
};
use crate::state::{AltairState, StartupFilter, StartupSortMode};
use altair_core::CardDensity;
use altair_pm::StartupAppEntry;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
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
    let enabled_total = state.startup_apps.iter().filter(|e| e.enabled).count();
    let hidden_count = state.startup_apps.iter().filter(|e| e.is_hidden).count();
    let missing_removable_count = state
        .startup_apps
        .iter()
        .filter(|e| (state.startup_show_hidden || !e.is_hidden) && e.is_removable_missing())
        .count();
    let v_clean_missing = view.clone();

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
                            Button::new("startup-sort-mode")
                                .outline()
                                .small()
                                .icon(IconName::ArrowUpDown)
                                .label(state.startup_sort.label())
                                .tooltip("Cycle startup sort column (Pinned items stay first)")
                                .on_click(move |_, _, cx| {
                                    v_sort.update(cx, |app, cx| {
                                        app.state.startup_sort = app.state.startup_sort.next();
                                        cx.notify();
                                    });
                                }),
                        )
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
                            Button::new("startup-refresh")
                                .outline()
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
                                        "Clean Missing Targets ({missing_removable_count})"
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
                    &format!("Show Hidden & System ({hidden_count})"),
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
                ))
                .when(!entries.is_empty(), |this| {
                    let v_sel_vis = view.clone();
                    let visible_ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
                    this.child(
                        Button::new("st-sel-visible")
                            .outline()
                            .xsmall()
                            .icon(IconName::Check)
                            .label("Select Visible")
                            .tooltip("Select all visible startup entries for batch enable/disable")
                            .on_click(move |_, _, cx| {
                                let ids = visible_ids.clone();
                                v_sel_vis.update(cx, |app, cx| {
                                    for id in ids {
                                        app.state.selected_startup_ids.insert(id);
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                }),
        )
        .child(
            h_flex()
                .gap_2p5()
                .items_start()
                .px_3p5()
                .py_2p5()
                .rounded(px(10.0))
                .bg(cx.theme().warning.opacity(0.08))
                .border_1()
                .border_color(cx.theme().warning.opacity(0.32))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .small()
                        .text_color(cx.theme().warning),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .w_full()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child("Startup Safety & Windows Protection Guide"),
                        )
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("• Protected OS & Store tasks (\\Microsoft\\Windows\\* & MSIX StartupTask) are sandbox-protected or Windows-managed; core OS sign-in tasks remain read-only for stability."),
                        )
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("• All Users (HKLM / System Scheduled Tasks) prompt UAC Administrator permission when toggled or removed."),
                        )
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("• Missing Target marks orphaned autostart entries whose executable was uninstalled or moved — Altair moves deleted entries safely to Recycle Bin / backup history before removal."),
                        ),
                ),
        )
        .when(!state.selected_startup_ids.is_empty(), |this| {
            let count = state.selected_startup_ids.len();
            let removable_sel_count = state
                .startup_apps
                .iter()
                .filter(|e| state.selected_startup_ids.contains(&e.id) && e.can_delete())
                .count();
            let v_en = view.clone();
            let v_dis = view.clone();
            let v_del_sel = view.clone();
            let v_clr = view.clone();
            this.child(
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
                        Button::new("st-sel-enable")
                            .primary()
                            .small()
                            .label("Enable Selected")
                            .on_click(move |_, _, cx| {
                                v_en.update(cx, |app, cx| {
                                    app.set_selected_startup_enabled(true, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("st-sel-disable")
                            .outline()
                            .small()
                            .label("Disable Selected")
                            .on_click(move |_, _, cx| {
                                v_dis.update(cx, |app, cx| {
                                    app.set_selected_startup_enabled(false, cx);
                                });
                            }),
                    )
                    .when(removable_sel_count > 0, |row| {
                        row.child(
                            Button::new("st-sel-delete")
                                .danger()
                                .outline()
                                .small()
                                .icon(IconName::Trash)
                                .label(format!("Delete Selected ({removable_sel_count})"))
                                .tooltip("Safely remove selected non-protected startup registrations (moves shortcuts to Recycle Bin)")
                                .on_click(move |_, _, cx| {
                                    v_del_sel.update(cx, |app, cx| {
                                        app.request_delete_selected_startup(cx);
                                    });
                                }),
                        )
                    })
                    .child(
                        Button::new("st-sel-clr")
                            .outline()
                            .small()
                            .label("Clear")
                            .on_click(move |_, _, cx| {
                                v_clr.update(cx, |app, cx| {
                                    app.state.selected_startup_ids.clear();
                                    cx.notify();
                                });
                            }),
                    ),
            )
        });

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
        v_flex()
            .gap_2()
            .w_full()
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
                    CardDensity::Comfortable => px(12.0),
                    CardDensity::Spacious => px(16.0),
                };
                selectable_hover_row(SharedString::from(format!("st-row-{idx}")), is_selected, cx)
                    .px_4()
                    .py(row_py)
                    .rounded(px(10.0))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_3()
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
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .items_center()
                                            .flex_wrap()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .truncate()
                                                    .child(entry.name.clone()),
                                            )
                                            .child(badge_pill(
                                                if entry.enabled { "Enabled" } else { "Disabled" },
                                                if entry.enabled {
                                                    cx.theme().success
                                                } else {
                                                    cx.theme().muted_foreground
                                                },
                                                if entry.enabled {
                                                    cx.theme().success.opacity(0.16)
                                                } else {
                                                    cx.theme().secondary
                                                },
                                            ))
                                            .child(badge_pill(
                                                entry.location.short_badge(),
                                                cx.theme().primary,
                                                cx.theme().secondary,
                                            ))
                                            .child(badge_pill(
                                                entry.location.scope_label(),
                                                if entry.requires_admin() {
                                                    cx.theme().warning
                                                } else {
                                                    cx.theme().muted_foreground
                                                },
                                                if entry.requires_admin() {
                                                    cx.theme().warning.opacity(0.16)
                                                } else {
                                                    cx.theme().secondary
                                                },
                                            ))
                                            .when(!entry.target_exists, |b| {
                                                b.child(badge_pill(
                                                    "Missing Target",
                                                    cx.theme().danger,
                                                    cx.theme().danger.opacity(0.16),
                                                ))
                                            })
                                            .when(entry.is_hidden, |b| {
                                                b.child(badge_pill(
                                                    "Hidden",
                                                    cx.theme().muted_foreground,
                                                    cx.theme().secondary,
                                                ))
                                            })
                                            .when(!entry.can_delete(), |b| {
                                                b.child(badge_pill(
                                                    "Protected",
                                                    cx.theme().info,
                                                    cx.theme().info.opacity(0.15),
                                                ))
                                            }),
                                    )
                                    .when(!subtitle.is_empty(), |b| {
                                        b.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().accent)
                                                .truncate()
                                                .child(subtitle),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(entry.command.clone()),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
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
