use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::AltairState;
use altair_core::format_bytes;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_confirm_banner(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Option<Div> {
    if !state.cleaner.confirm_modal_open {
        return None;
    }
    let scan = state.cleaner.scan.as_ref()?;
    let sel_bytes = scan.selected_bytes();
    let sel_items = scan.selected_item_count();
    let sel_files = scan.selected_file_count();
    let needs_admin = scan.selected_requires_admin();
    let use_recycle = state.settings.cleaner_use_recycle_bin;

    let v_cancel = view.clone();
    let v_confirm = view;
    Some(
        div()
            .p_4()
            .rounded(px(12.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().primary.opacity(0.65))
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        Icon::new(IconName::TriangleAlert)
                                            .small()
                                            .text_color(Hsla::from(rgb(0xD9_77_06))),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(state.t("cleaner-confirm-title")),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(badge_pill(
                                        &state.t(if use_recycle {
                                            "cleaner-recycle-badge"
                                        } else {
                                            "cleaner-permanent-badge"
                                        }),
                                        if use_recycle {
                                            cx.theme().success
                                        } else {
                                            cx.theme().danger
                                        },
                                        if use_recycle {
                                            cx.theme().success.opacity(0.14)
                                        } else {
                                            cx.theme().danger.opacity(0.12)
                                        },
                                    ))
                                    .child(badge_pill(
                                        &format_bytes(sel_bytes),
                                        cx.theme().primary,
                                        cx.theme().primary.opacity(0.14),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(state.tf(
                                "cleaner-confirm-desc",
                                &[
                                    ("items", altair_core::FluentValue::from(sel_items as i64)),
                                    ("files", altair_core::FluentValue::from(sel_files as i64)),
                                    (
                                        "size",
                                        altair_core::FluentValue::from(format_bytes(sel_bytes)),
                                    ),
                                ],
                            )),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .items_center()
                            .child(
                                Icon::new(if use_recycle {
                                    IconName::ShieldCheck
                                } else {
                                    IconName::TriangleAlert
                                })
                                .xsmall()
                                .text_color(if use_recycle {
                                    cx.theme().success
                                } else {
                                    Hsla::from(rgb(0xD9_77_06))
                                }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if use_recycle {
                                        cx.theme().success
                                    } else {
                                        Hsla::from(rgb(0xD9_77_06))
                                    })
                                    .child(state.t(if use_recycle {
                                        "cleaner-confirm-recycle-note"
                                    } else {
                                        "cleaner-confirm-permanent-note"
                                    })),
                            ),
                    )
                    .when(needs_admin, |col| {
                        col.child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .child(
                                    Icon::new(IconName::ShieldCheck)
                                        .xsmall()
                                        .text_color(cx.theme().danger),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().danger)
                                        .child(state.t("cleaner-confirm-uac-note")),
                                ),
                        )
                    })
                    .child(
                        h_flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("cln-confirm-cancel")
                                    .outline()
                                    .small()
                                    .label(state.t("action-cancel"))
                                    .on_click(move |_, _, cx| {
                                        v_cancel.update(cx, |app, cx| {
                                            app.dismiss_cleaner_modals(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("cln-confirm-go")
                                    .primary()
                                    .small()
                                    .icon(IconName::Trash)
                                    .label(state.tf(
                                        "cleaner-clean-selected",
                                        &[(
                                            "size",
                                            altair_core::FluentValue::from(format_bytes(sel_bytes)),
                                        )],
                                    ))
                                    .on_click(move |_, _, cx| {
                                        v_confirm.update(cx, |app, cx| {
                                            app.confirm_execute_cleaner(cx);
                                        });
                                    }),
                            ),
                    ),
            ),
    )
}

pub(super) fn render_result_banner(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Option<Div> {
    if !state.cleaner.show_result_modal {
        return None;
    }
    let receipt = state.cleaner.last_receipt.as_ref()?;
    let has_partial_or_err = receipt.failed_count > 0
        || receipt.failed_access_denied > 0
        || receipt.failed_io > 0
        || receipt.blocked_safety > 0;
    let has_warning =
        has_partial_or_err || (receipt.deleted_files == 0 && receipt.skipped_locked > 0);
    let accent = if has_warning {
        Hsla::from(rgb(0xD9_77_06))
    } else {
        cx.theme().success
    };
    let v_open = view.clone();
    let v_close = view;
    Some(
        div()
            .p_4()
            .rounded(px(12.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(accent.opacity(0.6))
            .child(
                v_flex()
                    .gap_2p5()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        Icon::new(if has_warning {
                                            IconName::TriangleAlert
                                        } else {
                                            IconName::CircleCheck
                                        })
                                        .small()
                                        .text_color(accent),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(state.t("cleaner-result-title")),
                                    )
                                    .when(has_partial_or_err && receipt.deleted_files > 0, |row| {
                                        row.child(badge_pill(
                                            &state.t("cleaner-status-partial"),
                                            Hsla::from(rgb(0xD9_77_06)),
                                            Hsla::from(rgb(0xD9_77_06)).opacity(0.14),
                                        ))
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(badge_pill(
                                        &state.t(if receipt.used_recycle_bin {
                                            "cleaner-recycle-badge"
                                        } else {
                                            "cleaner-permanent-badge"
                                        }),
                                        cx.theme().muted_foreground,
                                        cx.theme().secondary,
                                    ))
                                    .child(badge_pill(
                                        &format_bytes(receipt.reclaimed_bytes),
                                        accent,
                                        accent.opacity(0.14),
                                    )),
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
                                            receipt.deleted_files as i64,
                                        ),
                                    ),
                                    (
                                        "locked",
                                        altair_core::FluentValue::from(
                                            receipt.skipped_locked as i64,
                                        ),
                                    ),
                                    (
                                        "failed",
                                        altair_core::FluentValue::from(receipt.failed_count as i64),
                                    ),
                                ],
                            )),
                    )
                    .when(
                        receipt.skipped_recent > 0
                            || receipt.skipped_missing > 0
                            || receipt.failed_access_denied > 0
                            || receipt.blocked_safety > 0,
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
                                                    receipt.skipped_recent as i64,
                                                ),
                                            ),
                                            (
                                                "missing",
                                                altair_core::FluentValue::from(
                                                    receipt.skipped_missing as i64,
                                                ),
                                            ),
                                            (
                                                "denied",
                                                altair_core::FluentValue::from(
                                                    receipt.failed_access_denied as i64,
                                                ),
                                            ),
                                            (
                                                "blocked",
                                                altair_core::FluentValue::from(
                                                    receipt.blocked_safety as i64,
                                                ),
                                            ),
                                        ],
                                    )),
                            )
                        },
                    )
                    .when(!receipt.errors.is_empty(), |col| {
                        col.child(
                            v_flex()
                                .gap_0p5()
                                .p_2()
                                .rounded(px(8.0))
                                .bg(cx.theme().danger.opacity(0.08))
                                .children(receipt.errors.iter().take(3).map(|err| {
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().danger)
                                        .child(err.clone())
                                }))
                                .when(receipt.errors.len() > 3, |e_col| {
                                    e_col.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!(
                                                "+{} more error(s) — see receipt log.",
                                                receipt.errors.len() - 3
                                            )),
                                    )
                                }),
                        )
                    })
                    .when_some(state.cleaner.last_receipt_path.as_ref(), |col, p| {
                        col.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("Receipt: {}", p.display())),
                        )
                    })
                    .child(
                        h_flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("cln-res-open-folder")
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
                            .child(
                                Button::new("cln-res-close")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::X)
                                    .label(state.t("donation-banner-dismiss"))
                                    .on_click(move |_, _, cx| {
                                        v_close.update(cx, |app, cx| {
                                            app.dismiss_cleaner_modals(cx);
                                        });
                                    }),
                            ),
                    ),
            ),
    )
}
