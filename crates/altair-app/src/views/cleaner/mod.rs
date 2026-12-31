mod category_card;
mod modals;
mod receipts;

use crate::app::AltairApp;
use crate::components::{badge_pill, sticky_page};
use crate::state::CleanerTab;
use altair_core::{CleanerCategoryId, CleanerTier, format_bytes};
use category_card::render_category_card;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use modals::{render_confirm_banner, render_result_banner};
use receipts::render_receipts_tab;

/// Manual, preview-first Storage & Maintenance Cleaner across Tiers 1, 2, and 3.
pub fn render_cleaner(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let cln = &state.cleaner;
    let use_recycle = state.settings.cleaner_use_recycle_bin;
    let border = cx.theme().border;
    let primary = cx.theme().primary;

    let scan = cln.scan.as_ref();
    let total_reclaim = scan.map(|s| s.total_reclaimable_bytes()).unwrap_or(0);
    let sel_bytes = scan.map(|s| s.selected_bytes()).unwrap_or(0);
    let sel_items = scan.map(|s| s.selected_item_count()).unwrap_or(0);
    let sel_admin = scan.is_some_and(|s| s.selected_requires_admin());

    let v_scan = view.clone();
    let v_safe = view.clone();
    let v_all = view.clone();
    let v_none = view.clone();
    let v_clean = view.clone();
    let v_recycle = view.clone();

    let header = v_flex()
        .gap_2p5()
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
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("cleaner-title")),
                                )
                                .child(badge_pill(
                                    &state.tf(
                                        "cleaner-age-badge",
                                        &[(
                                            "hours",
                                            altair_core::FluentValue::from(
                                                cln.effective_age_hours() as i64,
                                            ),
                                        )],
                                    ),
                                    cx.theme().muted_foreground,
                                    cx.theme().secondary,
                                ))
                                .child(badge_pill(
                                    &state.t("cleaner-manual-badge"),
                                    primary,
                                    primary.opacity(0.14),
                                ))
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
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(state.t("cleaner-subtitle")),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .px_2p5()
                                .py_1()
                                .rounded(px(8.0))
                                .bg(cx.theme().secondary.opacity(0.7))
                                .border_1()
                                .border_color(border.opacity(0.7))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("cleaner-recycle-toggle")),
                                )
                                .child(
                                    Switch::new("cln-recycle-toggle")
                                        .checked(use_recycle)
                                        .on_click(move |checked, _, cx| {
                                            let enabled = *checked;
                                            v_recycle.update(cx, |app, cx| {
                                                app.state.settings.cleaner_use_recycle_bin =
                                                    enabled;
                                                app.state.save_settings();
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                        .child(
                            Button::new("cln-scan-btn")
                                .outline()
                                .small()
                                .icon(IconName::ScanSearch)
                                .loading(cln.scanning)
                                .disabled(cln.cleaning)
                                .label(if cln.scanning {
                                    state.t("cleaner-scanning")
                                } else {
                                    state.t("cleaner-scan-now")
                                })
                                .on_click(move |_, _, cx| {
                                    v_scan.update(cx, |app, cx| app.scan_cleaner_targets(cx));
                                }),
                        )
                        .child(
                            Button::new("cln-clean-btn")
                                .primary()
                                .small()
                                .icon(IconName::Trash)
                                .loading(cln.cleaning)
                                .disabled(sel_items == 0 || cln.scanning || cln.cleaning)
                                .label(state.tf(
                                    "cleaner-clean-selected",
                                    &[(
                                        "size",
                                        altair_core::FluentValue::from(format_bytes(sel_bytes)),
                                    )],
                                ))
                                .on_click(move |_, _, cx| {
                                    v_clean
                                        .update(cx, |app, cx| app.open_cleaner_confirm_modal(cx));
                                }),
                        ),
                ),
        )
        .when(scan.is_some(), |col| {
            col.child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(px(10.0))
                    .bg(cx.theme().secondary)
                    .border_1()
                    .border_color(border.opacity(0.8))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(badge_pill(
                                &state.tf(
                                    "cleaner-total-reclaim",
                                    &[(
                                        "size",
                                        altair_core::FluentValue::from(format_bytes(total_reclaim)),
                                    )],
                                ),
                                cx.theme().success,
                                cx.theme().success.opacity(0.14),
                            ))
                            .child(badge_pill(
                                &state.tf(
                                    "cleaner-selected-summary",
                                    &[
                                        ("count", altair_core::FluentValue::from(sel_items as i64)),
                                        (
                                            "size",
                                            altair_core::FluentValue::from(format_bytes(sel_bytes)),
                                        ),
                                    ],
                                ),
                                primary,
                                primary.opacity(0.14),
                            ))
                            .when(sel_admin, |r| {
                                r.child(badge_pill(
                                    &state.t("cleaner-uac-will-prompt"),
                                    cx.theme().danger,
                                    cx.theme().danger.opacity(0.12),
                                ))
                            }),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .flex_wrap()
                            .child(
                                Button::new("cln-sel-safe")
                                    .outline()
                                    .xsmall()
                                    .label(state.t("cleaner-select-safe"))
                                    .on_click(move |_, _, cx| {
                                        v_safe.update(cx, |app, cx| {
                                            app.select_cleaner_safe_defaults(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("cln-sel-all")
                                    .outline()
                                    .xsmall()
                                    .label(state.t("action-select-all"))
                                    .on_click(move |_, _, cx| {
                                        v_all.update(cx, |app, cx| {
                                            app.select_all_cleaner_items(true, cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("cln-sel-none")
                                    .outline()
                                    .xsmall()
                                    .label(state.t("action-clear"))
                                    .on_click(move |_, _, cx| {
                                        v_none.update(cx, |app, cx| {
                                            app.select_all_cleaner_items(false, cx);
                                        });
                                    }),
                            ),
                    ),
            )
        })
        .child(
            h_flex().gap_2().flex_wrap().children(
                [
                    (
                        CleanerTab::Tier1PackageStore,
                        "cln-tab-t1",
                        state.t("cleaner-tab-tier1"),
                    ),
                    (
                        CleanerTab::Tier2WindowsJunk,
                        "cln-tab-t2",
                        state.t("cleaner-tab-tier2"),
                    ),
                    (
                        CleanerTab::Tier3PowerUser,
                        "cln-tab-t3",
                        state.t("cleaner-tab-tier3"),
                    ),
                    (
                        CleanerTab::Receipts,
                        "cln-tab-rec",
                        if cln.receipts.is_empty() {
                            state.t("cleaner-tab-receipts")
                        } else {
                            format!(
                                "{} ({})",
                                state.t("cleaner-tab-receipts"),
                                cln.receipts.len()
                            )
                        },
                    ),
                ]
                .into_iter()
                .map(|(tab, id, label)| {
                    let active = cln.active_tab == tab;
                    let v_tab = view.clone();
                    let btn = Button::new(id)
                        .small()
                        .label(label)
                        .on_click(move |_, _, cx| {
                            v_tab.update(cx, |app, cx| app.set_cleaner_tab(tab, cx));
                        });
                    if active { btn.primary() } else { btn.outline() }
                }),
            ),
        );

    let mut body = v_flex().gap_3().w_full().pb_8();

    if let Some(confirm) = render_confirm_banner(state, view.clone(), cx) {
        body = body.child(confirm);
    }
    if let Some(result) = render_result_banner(state, view.clone(), cx) {
        body = body.child(result);
    }

    match cln.active_tab {
        CleanerTab::Receipts => {
            body = body.child(render_receipts_tab(state, view.clone(), cx));
        }
        tab => {
            let tier = match tab {
                CleanerTab::Tier1PackageStore => CleanerTier::PackageStore,
                CleanerTab::Tier2WindowsJunk => CleanerTier::WindowsJunk,
                CleanerTab::Tier3PowerUser => CleanerTier::PowerUser,
                CleanerTab::Receipts => unreachable!(),
            };
            let v_tier_all = view.clone();
            let v_tier_none = view.clone();

            if scan.is_none() && !cln.scanning {
                body = body.child(
                    div()
                        .p_4()
                        .rounded(px(12.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(primary.opacity(0.35))
                        .child(
                            h_flex()
                                .gap_3()
                                .items_center()
                                .child(Icon::new(IconName::ShieldCheck).small().text_color(primary))
                                .child(
                                    v_flex()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(state.t("cleaner-empty-title")),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state.t("cleaner-empty-desc")),
                                        ),
                                ),
                        ),
                );
            }

            body = body.child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(state.t(tier.i18n_title_key())),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(state.t(tier.i18n_desc_key())),
                            ),
                    )
                    .when(scan.is_some(), |row| {
                        row.child(
                            h_flex()
                                .gap_1p5()
                                .child(
                                    Button::new("cln-tier-all")
                                        .outline()
                                        .xsmall()
                                        .label(state.t("action-select-all"))
                                        .on_click(move |_, _, cx| {
                                            v_tier_all.update(cx, |app, cx| {
                                                app.select_cleaner_tier(tier, true, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("cln-tier-none")
                                        .outline()
                                        .xsmall()
                                        .label(state.t("action-clear"))
                                        .on_click(move |_, _, cx| {
                                            v_tier_none.update(cx, |app, cx| {
                                                app.select_cleaner_tier(tier, false, cx);
                                            });
                                        }),
                                ),
                        )
                    }),
            );

            for cat_id in CleanerCategoryId::categories_in_tier(tier) {
                let cat_scan = scan.and_then(|s| s.category(cat_id));
                let expanded = cln.expanded_categories.contains(&cat_id);
                body = body.child(render_category_card(
                    state,
                    cat_id,
                    cat_scan,
                    expanded,
                    view.clone(),
                    cx,
                ));
            }

            // Explicit exclusions note — transparency builds trust.
            body = body.child(
                div()
                    .p_3p5()
                    .rounded(px(12.0))
                    .bg(cx.theme().secondary.opacity(0.65))
                    .border_1()
                    .border_color(border.opacity(0.75))
                    .child(
                        h_flex()
                            .gap_2p5()
                            .items_start()
                            .child(
                                Icon::new(IconName::Info)
                                    .xsmall()
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(state.t("cleaner-exclusions-note")),
                            ),
                    ),
            );
        }
    }

    sticky_page(
        "scroll-cleaner",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}
