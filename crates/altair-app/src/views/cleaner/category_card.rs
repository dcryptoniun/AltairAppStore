use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::AltairState;
use altair_core::{CleanerBadge, CleanerCategoryId, CleanerCategoryScan, format_bytes};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn badge_colors(badge: CleanerBadge, cx: &App) -> (Hsla, Hsla) {
    match badge {
        CleanerBadge::Recommended => (cx.theme().primary, cx.theme().primary.opacity(0.14)),
        CleanerBadge::SafeToClean => (
            rgb(0x16_A3_4A).into(),
            Hsla::from(rgb(0x16_A3_4A)).opacity(0.14),
        ),
        CleanerBadge::ReviewFirst => (
            rgb(0xD9_77_06).into(),
            Hsla::from(rgb(0xD9_77_06)).opacity(0.14),
        ),
        CleanerBadge::OptIn => (cx.theme().accent, cx.theme().accent.opacity(0.14)),
        CleanerBadge::AdminRequired | CleanerBadge::PartialAdmin => {
            (cx.theme().danger, cx.theme().danger.opacity(0.12))
        }
        CleanerBadge::RunningSkipped => (
            rgb(0xD9_77_06).into(),
            Hsla::from(rgb(0xD9_77_06)).opacity(0.16),
        ),
    }
}

fn checkbox_box(checked: bool, partial: bool, disabled: bool, cx: &App) -> Div {
    let border = if disabled {
        cx.theme().border.opacity(0.45)
    } else if checked || partial {
        cx.theme().primary
    } else {
        cx.theme().muted_foreground.opacity(0.55)
    };
    let bg = if checked && !disabled {
        cx.theme().primary
    } else if partial && !disabled {
        cx.theme().primary.opacity(0.28)
    } else {
        cx.theme().secondary
    };
    div()
        .w(px(16.0))
        .h(px(16.0))
        .flex_shrink_0()
        .rounded(px(4.0))
        .border_1()
        .border_color(border)
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .when(checked && !disabled, |b| {
            b.child(
                Icon::new(IconName::Check)
                    .xsmall()
                    .text_color(cx.theme().primary_foreground),
            )
        })
        .when(partial && !checked && !disabled, |b| {
            b.child(
                div()
                    .w(px(8.0))
                    .h(px(2.0))
                    .rounded(px(1.0))
                    .bg(cx.theme().primary),
            )
        })
}

pub(super) fn render_category_card(
    state: &AltairState,
    id: CleanerCategoryId,
    scan_opt: Option<&CleanerCategoryScan>,
    expanded: bool,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let border = cx.theme().border;
    let primary = cx.theme().primary;
    let has_items = scan_opt.is_some_and(|s| !s.items.is_empty());
    let total_bytes = scan_opt.map(|s| s.total_bytes).unwrap_or(0);
    let total_files = scan_opt.map(|s| s.total_files).unwrap_or(0);
    let sel_bytes = scan_opt.map(|s| s.selected_bytes()).unwrap_or(0);
    let sel_count = scan_opt.map(|s| s.selected_items_count()).unwrap_or(0);
    let all_sel = scan_opt.is_some_and(|s| s.all_selected());
    let partial_sel = scan_opt.is_some_and(|s| s.partially_selected());
    let skipped_recent = scan_opt.map(|s| s.skipped_recent_count).unwrap_or(0);
    let running_apps = scan_opt
        .map(|s| s.running_apps_skipped.as_slice())
        .unwrap_or(&[]);

    let v_toggle_cat = view.clone();
    let v_expand = view.clone();
    let v_sel_all = view.clone();
    let v_sel_none = view.clone();

    div()
        .p_3p5()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(if sel_count > 0 {
            primary.opacity(0.45)
        } else {
            border
        })
        .child(
            v_flex()
                .gap_2p5()
                .child(
                    h_flex()
                        .justify_between()
                        .items_start()
                        .gap_3()
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_start()
                                .gap_2p5()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("cln-chk-{}", id.as_str())))
                                        .pt_0p5()
                                        .when(has_items, |d| {
                                            d.cursor_pointer().on_click(move |_, _, cx| {
                                                v_toggle_cat.update(cx, |app, cx| {
                                                    app.toggle_cleaner_category_selected(id, cx);
                                                });
                                            })
                                        })
                                        .child(checkbox_box(all_sel, partial_sel, !has_items, cx)),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_1()
                                        .child(
                                            h_flex()
                                                .flex_wrap()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(state.t(id.i18n_name_key())),
                                                )
                                                .children(id.badges().iter().map(|b| {
                                                    let (fg, bg) = badge_colors(*b, cx);
                                                    badge_pill(&state.t(b.i18n_key()), fg, bg)
                                                }))
                                                .when(!running_apps.is_empty(), |row| {
                                                    let (fg, bg) = badge_colors(
                                                        CleanerBadge::RunningSkipped,
                                                        cx,
                                                    );
                                                    row.child(badge_pill(
                                                        &state.t(
                                                            CleanerBadge::RunningSkipped.i18n_key(),
                                                        ),
                                                        fg,
                                                        bg,
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state.t(id.i18n_desc_key())),
                                        )
                                        .when(skipped_recent > 0, |col| {
                                            col.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(state.tf(
                                                        "cleaner-skipped-recent",
                                                        &[(
                                                            "count",
                                                            altair_core::FluentValue::from(
                                                                skipped_recent as i64,
                                                            ),
                                                        )],
                                                    )),
                                            )
                                        })
                                        .when_some(
                                            scan_opt.and_then(|s| s.unavailable_reason.as_deref()),
                                            |col, reason| {
                                                col.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(reason.to_string()),
                                                )
                                            },
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap_2()
                                .child(if let Some(s) = scan_opt {
                                    v_flex()
                                        .items_end()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(if total_bytes > 0 {
                                                    cx.theme().foreground
                                                } else {
                                                    cx.theme().muted_foreground
                                                })
                                                .child(format_bytes(total_bytes)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(if sel_count > 0 {
                                                    format!(
                                                        "{} / {} • {}",
                                                        format_bytes(sel_bytes),
                                                        s.items.len(),
                                                        state.tf(
                                                            "cleaner-files-count",
                                                            &[(
                                                                "count",
                                                                altair_core::FluentValue::from(
                                                                    total_files as i64,
                                                                ),
                                                            )],
                                                        )
                                                    )
                                                } else {
                                                    state.tf(
                                                        "cleaner-files-count",
                                                        &[(
                                                            "count",
                                                            altair_core::FluentValue::from(
                                                                total_files as i64,
                                                            ),
                                                        )],
                                                    )
                                                }),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("cleaner-not-scanned"))
                                        .into_any_element()
                                })
                                .when(has_items, |row| {
                                    row.child(
                                        Button::new(SharedString::from(format!(
                                            "cln-exp-{}",
                                            id.as_str()
                                        )))
                                        .outline()
                                        .xsmall()
                                        .icon(if expanded {
                                            IconName::ChevronUp
                                        } else {
                                            IconName::ChevronDown
                                        })
                                        .label(if expanded {
                                            state.t("about-collapse")
                                        } else {
                                            state.t("cleaner-preview")
                                        })
                                        .on_click(move |_, _, cx| {
                                            v_expand.update(cx, |app, cx| {
                                                app.toggle_cleaner_category_expanded(id, cx);
                                            });
                                        }),
                                    )
                                }),
                        ),
                )
                .when(expanded && has_items, |card| {
                    let s = scan_opt.expect("has_items checked");
                    card.child(
                        v_flex()
                            .gap_1p5()
                            .pt_2()
                            .border_t_1()
                            .border_color(border.opacity(0.6))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(state.tf(
                                                "cleaner-preview-header",
                                                &[(
                                                    "count",
                                                    altair_core::FluentValue::from(
                                                        s.items.len() as i64,
                                                    ),
                                                )],
                                            )),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "cln-cat-all-{}",
                                                    id.as_str()
                                                )))
                                                .outline()
                                                .xsmall()
                                                .label(state.t("action-select-all"))
                                                .on_click(move |_, _, cx| {
                                                    v_sel_all.update(cx, |app, cx| {
                                                        app.set_cleaner_category_selected(
                                                            id, true, cx,
                                                        );
                                                    });
                                                }),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "cln-cat-none-{}",
                                                    id.as_str()
                                                )))
                                                .outline()
                                                .xsmall()
                                                .label(state.t("action-clear"))
                                                .on_click(move |_, _, cx| {
                                                    v_sel_none.update(cx, |app, cx| {
                                                        app.set_cleaner_category_selected(
                                                            id, false, cx,
                                                        );
                                                    });
                                                }),
                                            ),
                                    ),
                            )
                            .children(s.items.iter().enumerate().map(|(idx, item)| {
                                let v_item = view.clone();
                                let item_id = item.id.clone();
                                let path_text = item
                                    .path
                                    .as_ref()
                                    .map(|p| p.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                h_flex()
                                    .id(SharedString::from(format!(
                                        "cln-item-{}-{idx}",
                                        id.as_str()
                                    )))
                                    .justify_between()
                                    .items_center()
                                    .gap_2p5()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded(px(8.0))
                                    .bg(cx.theme().secondary.opacity(if item.is_running_skipped {
                                        0.45
                                    } else {
                                        0.85
                                    }))
                                    .when(!item.is_running_skipped, |row| {
                                        row.cursor_pointer().on_click(move |_, _, cx| {
                                            v_item.update(cx, |app, cx| {
                                                app.toggle_cleaner_item_selected(
                                                    id,
                                                    item_id.clone(),
                                                    cx,
                                                );
                                            });
                                        })
                                    })
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .items_center()
                                            .gap_2()
                                            .child(checkbox_box(
                                                item.selected,
                                                false,
                                                item.is_running_skipped,
                                                cx,
                                            ))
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
                                                                    .text_xs()
                                                                    .font_semibold()
                                                                    .text_color(
                                                                        cx.theme().foreground,
                                                                    )
                                                                    .child(item.label.clone()),
                                                            )
                                                            .when(item.requires_admin, |r| {
                                                                let (fg, bg) = badge_colors(
                                                                    CleanerBadge::AdminRequired,
                                                                    cx,
                                                                );
                                                                r.child(badge_pill(
                                                                    &state.t(
                                                                        CleanerBadge::AdminRequired
                                                                            .i18n_key(),
                                                                    ),
                                                                    fg,
                                                                    bg,
                                                                ))
                                                            })
                                                            .when_some(
                                                                item.running_app.as_deref(),
                                                                |r, app_name| {
                                                                    let (fg, bg) = badge_colors(
                                                                        CleanerBadge::RunningSkipped,
                                                                        cx,
                                                                    );
                                                                    r.child(badge_pill(
                                                                        &format!(
                                                                            "{app_name} running"
                                                                        ),
                                                                        fg,
                                                                        bg,
                                                                    ))
                                                                },
                                                            ),
                                                    )
                                                    .when(!path_text.is_empty(), |col| {
                                                        col.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .child(path_text),
                                                        )
                                                    }),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .flex_shrink_0()
                                            .items_end()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(format_bytes(item.size_bytes)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(state.tf(
                                                        "cleaner-files-count",
                                                        &[(
                                                            "count",
                                                            altair_core::FluentValue::from(
                                                                item.file_count as i64,
                                                            ),
                                                        )],
                                                    )),
                                            ),
                                    )
                            }))
                            .when(s.truncated_items > 0, |col| {
                                col.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .pt_1()
                                        .child(state.tf(
                                            "cleaner-truncated-note",
                                            &[(
                                                "count",
                                                altair_core::FluentValue::from(
                                                    s.truncated_items as i64,
                                                ),
                                            )],
                                        )),
                                )
                            }),
                    )
                }),
        )
}
