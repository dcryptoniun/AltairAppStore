use super::risk_colors;
use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::DebloatUiState;
use altair_pm::debloat::DebloatExecutionPlan;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Pre-apply Before → After Diff Preview & safety confirmation overlay.
pub(super) fn render_preview_modal(
    plan: &DebloatExecutionPlan,
    deb: &DebloatUiState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let v_bg = view.clone();
    let v_close = view.clone();
    let v_rp = view.clone();
    let v_ack = view.clone();
    let v_apply = view.clone();

    let can_confirm = !plan.is_empty() && (!plan.requires_advanced_confirm || deb.advanced_ack);

    div()
        .id("deb-preview-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x0000_0099))
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .on_click(move |_, _, cx| {
            v_bg.update(cx, |app, cx| {
                app.state.debloat.preview_plan = None;
                cx.notify();
            });
        })
        .child(
            v_flex()
                .id("deb-preview-card")
                .w(px(720.0))
                .max_h(px(580.0))
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().primary.opacity(0.45))
                .shadow_lg()
                .p_4()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_base()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(format!("Preview Changes — {}", plan.label)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "{} User-scope (no UAC)  •  {} System-scope ({})",
                                            plan.user_ops.len(),
                                            plan.admin_ops.len(),
                                            if plan.requires_admin() {
                                                "single UAC prompt"
                                            } else {
                                                "zero UAC"
                                            }
                                        )),
                                ),
                        )
                        .child(
                            Button::new("deb-prev-x")
                                .ghost()
                                .xsmall()
                                .icon(IconName::X)
                                .on_click(move |_, _, cx| {
                                    v_close.update(cx, |app, cx| {
                                        app.state.debloat.preview_plan = None;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .child(
                    v_flex()
                        .id("deb-prev-scroll")
                        .overflow_y_scroll()
                        .max_h(px(300.0))
                        .gap_1p5()
                        .children(plan.diffs.iter().map(|d| {
                            let (rfg, rbg) = risk_colors(d.risk, cx);
                            v_flex()
                                .gap_0p5()
                                .p_2()
                                .rounded(px(8.0))
                                .bg(cx.theme().secondary.opacity(0.35))
                                .border_1()
                                .border_color(cx.theme().border)
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(d.label.clone()),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1()
                                                .child(badge_pill(d.risk.label(), rfg, rbg))
                                                .when(d.requires_admin, |this| {
                                                    this.child(badge_pill(
                                                        "Admin",
                                                        rgb(0xD9_77_06).into(),
                                                        Hsla::from(rgb(0xD9_77_06)).opacity(0.14),
                                                    ))
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("{}  |  {}  →  {}", d.target, d.before, d.after)),
                                )
                        }))
                        .when(plan.diffs.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .p_4()
                                    .child("All selected tweaks already match your system state."),
                            )
                        }),
                )
                .when(plan.requires_admin(), |this| {
                    this.child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .p_2p5()
                            .rounded(px(8.0))
                            .bg(cx.theme().secondary.opacity(0.4))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(Icon::new(IconName::ShieldCheck).small().text_color(rgb(0x16_A3_4A)))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child("Create Windows System Restore Point before applying (recommended)"),
                                    ),
                            )
                            .child(
                                Switch::new("deb-prev-rp")
                                    .checked(deb.create_restore_point)
                                    .on_click(move |checked, _, cx| {
                                        let v = *checked;
                                        v_rp.update(cx, |app, cx| {
                                            app.state.debloat.create_restore_point = v;
                                            app.state.settings.debloat_create_restore_point = v;
                                            app.state.save_settings();
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                })
                .when(plan.requires_advanced_confirm, |this| {
                    this.child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .p_2p5()
                            .rounded(px(8.0))
                            .bg(cx.theme().danger.opacity(0.10))
                            .border_1()
                            .border_color(cx.theme().danger.opacity(0.35))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(Icon::new(IconName::TriangleAlert).small().text_color(cx.theme().danger))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child("Includes Advanced / All-Users changes. I reviewed the impact and snapshot rollback plan."),
                                    ),
                            )
                            .child(
                                Switch::new("deb-prev-ack")
                                    .checked(deb.advanced_ack)
                                    .on_click(move |checked, _, cx| {
                                        let v = *checked;
                                        v_ack.update(cx, |app, cx| {
                                            app.state.debloat.advanced_ack = v;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                })
                .child(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("deb-prev-cancel")
                                .outline()
                                .small()
                                .label("Cancel")
                                .on_click({
                                    let v = view.clone();
                                    move |_, _, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.debloat.preview_plan = None;
                                            cx.notify();
                                        });
                                    }
                                }),
                        )
                        .child(
                            Button::new("deb-prev-apply")
                                .primary()
                                .small()
                                .icon(IconName::Check)
                                .disabled(!can_confirm)
                                .label(format!("Apply {} Change(s)", plan.total_ops()))
                                .on_click(move |_, _, cx| {
                                    v_apply.update(cx, |app, cx| {
                                        app.confirm_apply_debloat_plan(cx);
                                    });
                                }),
                        ),
                ),
        )
}
