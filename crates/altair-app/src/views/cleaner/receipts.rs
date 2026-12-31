use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::AltairState;
use altair_core::format_bytes;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_receipts_tab(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> Div {
    let border = cx.theme().border;
    let receipts = &state.cleaner.receipts;
    let v_open = view.clone();
    let v_clear = view.clone();

    v_flex()
        .gap_3()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("cleaner-receipts-desc")),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("cln-rec-open")
                                .outline()
                                .xsmall()
                                .icon(IconName::FolderOpen)
                                .label(state.t("cleaner-open-receipts"))
                                .on_click(move |_, _, cx| {
                                    v_open.update(cx, |app, cx| {
                                        app.open_cleaner_receipts_folder(cx);
                                    });
                                }),
                        )
                        .when(!receipts.is_empty(), |row| {
                            row.child(
                                Button::new("cln-rec-clear")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::Trash)
                                    .label(state.t("logs-clear"))
                                    .on_click(move |_, _, cx| {
                                        v_clear.update(cx, |app, cx| {
                                            app.clear_all_cleaner_receipts(cx);
                                        });
                                    }),
                            )
                        }),
                ),
        )
        .child(if receipts.is_empty() {
            div()
                .p_5()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(border)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(state.t("cleaner-receipts-empty"))
        } else {
            v_flex()
                .gap_2()
                .children(receipts.iter().enumerate().map(|(idx, r)| {
                    let expanded = state.cleaner.expanded_receipt_ids.contains(&r.id);
                    let rid = r.id.clone();
                    let v_tog = view.clone();
                    let ts = r.timestamp.format("%Y-%m-%d %H:%M UTC").to_string();
                    div()
                        .p_3p5()
                        .rounded(px(12.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(border)
                        .child(
                            v_flex()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .flex_wrap()
                                                .child(
                                                    Icon::new(IconName::ScrollText)
                                                        .xsmall()
                                                        .text_color(cx.theme().primary),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(ts),
                                                )
                                                .child({
                                                    let has_issue = r.failed_count > 0
                                                        || r.failed_access_denied > 0
                                                        || r.failed_io > 0
                                                        || r.blocked_safety > 0;
                                                    let badge_col = if has_issue {
                                                        Hsla::from(rgb(0xD9_77_06))
                                                    } else {
                                                        cx.theme().success
                                                    };
                                                    badge_pill(
                                                        &format_bytes(r.reclaimed_bytes),
                                                        badge_col,
                                                        badge_col.opacity(0.14),
                                                    )
                                                })
                                                .when(r.used_recycle_bin, |row| {
                                                    row.child(badge_pill(
                                                        &state.t("cleaner-recycle-badge"),
                                                        cx.theme().success,
                                                        cx.theme().success.opacity(0.12),
                                                    ))
                                                })
                                                .when(
                                                    (r.failed_count > 0
                                                        || r.failed_access_denied > 0
                                                        || r.failed_io > 0
                                                        || r.blocked_safety > 0)
                                                        && r.deleted_files > 0,
                                                    |row| {
                                                        row.child(badge_pill(
                                                            &state.t("cleaner-status-partial"),
                                                            Hsla::from(rgb(0xD9_77_06)),
                                                            Hsla::from(rgb(0xD9_77_06))
                                                                .opacity(0.14),
                                                        ))
                                                    },
                                                )
                                                .when(r.used_elevation, |row| {
                                                    row.child(badge_pill(
                                                        &state.t("cleaner-badge-admin"),
                                                        cx.theme().danger,
                                                        cx.theme().danger.opacity(0.12),
                                                    ))
                                                }),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "cln-rec-exp-{idx}"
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
                                                state.t("about-expand")
                                            })
                                            .on_click(move |_, _, cx| {
                                                v_tog.update(cx, |app, cx| {
                                                    app.toggle_cleaner_receipt_expanded(
                                                        rid.clone(),
                                                        cx,
                                                    );
                                                });
                                            }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.tf(
                                            "cleaner-result-summary",
                                            &[
                                                (
                                                    "files",
                                                    altair_core::FluentValue::from(
                                                        r.deleted_files as i64,
                                                    ),
                                                ),
                                                (
                                                    "locked",
                                                    altair_core::FluentValue::from(
                                                        r.skipped_locked as i64,
                                                    ),
                                                ),
                                                (
                                                    "failed",
                                                    altair_core::FluentValue::from(
                                                        r.failed_count as i64,
                                                    ),
                                                ),
                                            ],
                                        )),
                                )
                                .when(
                                    r.skipped_recent > 0
                                        || r.skipped_missing > 0
                                        || r.failed_access_denied > 0
                                        || r.blocked_safety > 0,
                                    |col| {
                                        col.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state.tf(
                                                    "cleaner-receipt-breakdown",
                                                    &[
                                                        (
                                                            "recent",
                                                            altair_core::FluentValue::from(
                                                                r.skipped_recent as i64,
                                                            ),
                                                        ),
                                                        (
                                                            "missing",
                                                            altair_core::FluentValue::from(
                                                                r.skipped_missing as i64,
                                                            ),
                                                        ),
                                                        (
                                                            "denied",
                                                            altair_core::FluentValue::from(
                                                                r.failed_access_denied as i64,
                                                            ),
                                                        ),
                                                        (
                                                            "blocked",
                                                            altair_core::FluentValue::from(
                                                                r.blocked_safety as i64,
                                                            ),
                                                        ),
                                                    ],
                                                )),
                                        )
                                    },
                                )
                                .when(expanded, |col| {
                                    col.child(
                                        v_flex()
                                            .gap_1()
                                            .pt_2()
                                            .border_t_1()
                                            .border_color(border.opacity(0.6))
                                            .children(r.entries.iter().map(|e| {
                                                h_flex()
                                                    .justify_between()
                                                    .gap_2()
                                                    .text_xs()
                                                    .child(
                                                        div()
                                                            .text_color(cx.theme().foreground)
                                                            .child(format!(
                                                                "[{}] {}",
                                                                e.status, e.label
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(format!(
                                                                "{} ({} files, {} locked)",
                                                                format_bytes(e.reclaimed_bytes),
                                                                e.deleted_files,
                                                                e.skipped_locked
                                                            )),
                                                    )
                                            }))
                                            .when(!r.errors.is_empty(), |e_col| {
                                                e_col.child(v_flex().gap_0p5().pt_1p5().children(
                                                    r.errors.iter().take(5).map(|err| {
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().danger)
                                                            .child(format!("! {err}"))
                                                    }),
                                                ))
                                            }),
                                    )
                                }),
                        )
                }))
        })
}
