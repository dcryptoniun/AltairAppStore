use super::risk_colors;
use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::DebloatUiState;
use altair_pm::debloat::{DebloatApplyReport, DebloatExecutionPlan};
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

    let rp_warning = altair_pm::uninstaller::check_restore_point_preflight(
        view.read(cx).state.restore_points_status.as_ref(),
    )
    .warning;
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
                .max_h(px(620.0))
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
                .when(!plan.warnings.is_empty(), |this| {
                    this.child(
                        v_flex()
                            .gap_1()
                            .p_2()
                            .rounded(px(8.0))
                            .bg(Hsla::from(rgb(0xD9_77_06)).opacity(0.10))
                            .border_1()
                            .border_color(Hsla::from(rgb(0xD9_77_06)).opacity(0.32))
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(
                                        Icon::new(IconName::TriangleAlert)
                                            .xsmall()
                                            .text_color(rgb(0xD9_77_06)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(rgb(0xD9_77_06))
                                            .child("Compatibility / Hardware Advisories"),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .children(plan.warnings.iter().map(|w| {
                                        badge_pill(
                                            w.label(),
                                            rgb(0xD9_77_06).into(),
                                            Hsla::from(rgb(0xD9_77_06)).opacity(0.14),
                                        )
                                    })),
                            ),
                    )
                })
                .child(
                    v_flex()
                        .id("deb-prev-scroll")
                        .overflow_y_scroll()
                        .max_h(px(260.0))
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
                .when(!plan.skipped.is_empty(), |this| {
                    this.child(
                        v_flex()
                            .gap_1()
                            .p_2()
                            .rounded(px(8.0))
                            .bg(cx.theme().secondary.opacity(0.35))
                            .border_1()
                            .border_color(cx.theme().border)
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "Skipped {} for safety/compatibility:",
                                        crate::components::pluralize(
                                            plan.skipped.len(),
                                            "item",
                                            "items"
                                        )
                                    )),
                            )
                            .child(
                                v_flex()
                                    .id("deb-prev-skipped")
                                    .max_h(px(72.0))
                                    .overflow_y_scroll()
                                    .gap_0p5()
                                    .children(plan.skipped.iter().map(|(target, reason)| {
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("• {target}: {reason}"))
                                    })),
                            ),
                    )
                })
                .when(plan.reboot_recommended, |this| {
                    this.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .p_2()
                            .rounded(px(8.0))
                            .bg(cx.theme().primary.opacity(0.08))
                            .border_1()
                            .border_color(cx.theme().primary.opacity(0.28))
                            .child(Icon::new(IconName::Info).xsmall().text_color(cx.theme().primary))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child("A Windows restart is recommended after applying these changes."),
                            ),
                    )
                })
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
                    .when(deb.create_restore_point, |inner| {
                        inner.when_some(rp_warning, |c, warn_msg| {
                            c.child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .p_2()
                                    .rounded(px(8.0))
                                    .bg(Hsla::from(rgb(0xD9_77_06)).opacity(0.10))
                                    .border_1()
                                    .border_color(Hsla::from(rgb(0xD9_77_06)).opacity(0.35))
                                    .child(
                                        Icon::new(IconName::TriangleAlert)
                                            .xsmall()
                                            .text_color(Hsla::from(rgb(0xD9_77_06))),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child(warn_msg),
                                    ),
                            )
                        })
                    })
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

/// Post-apply verification summary modal showing outcomes, mismatches, backup access, and restart actions.
pub(super) fn render_result_modal(
    report: &DebloatApplyReport,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let v_bg = view.clone();
    let v_close = view.clone();
    let v_done = view.clone();
    let v_exp = view.clone();
    let reg_path = report.reg_backup_path.clone();
    let all_ok = report.failed.is_empty() && report.verification_mismatches.is_empty();

    let (status_fg, status_bg, status_icon, status_title) = if all_ok {
        (
            Hsla::from(rgb(0x16_A3_4A)),
            Hsla::from(rgb(0x16_A3_4A)).opacity(0.14),
            IconName::CircleCheck,
            "Debloat Session Complete",
        )
    } else {
        (
            Hsla::from(rgb(0xD9_77_06)),
            Hsla::from(rgb(0xD9_77_06)).opacity(0.14),
            IconName::TriangleAlert,
            "Debloat Session Completed with Warnings",
        )
    };

    div()
        .id("deb-result-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x0000_0099))
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .on_click(move |_, _, cx| {
            v_bg.update(cx, |app, cx| {
                app.state.debloat.show_result_modal = false;
                cx.notify();
            });
        })
        .child(
            v_flex()
                .id("deb-result-card")
                .w(px(620.0))
                .max_h(px(560.0))
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(status_fg.opacity(0.45))
                .shadow_lg()
                .p_4()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(Icon::new(status_icon).small().text_color(status_fg))
                                .child(
                                    div()
                                        .text_base()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(status_title),
                                ),
                        )
                        .child(
                            Button::new("deb-res-x")
                                .ghost()
                                .xsmall()
                                .icon(IconName::X)
                                .on_click(move |_, _, cx| {
                                    v_close.update(cx, |app, cx| {
                                        app.state.debloat.show_result_modal = false;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .child(badge_pill(
                            &format!("{} succeeded", report.succeeded),
                            rgb(0x16_A3_4A).into(),
                            Hsla::from(rgb(0x16_A3_4A)).opacity(0.14),
                        ))
                        .when(!report.failed.is_empty(), |this| {
                            this.child(badge_pill(
                                &format!("{} failed", report.failed.len()),
                                cx.theme().danger,
                                cx.theme().danger.opacity(0.14),
                            ))
                        })
                        .when(!report.verification_mismatches.is_empty(), |this| {
                            this.child(badge_pill(
                                &format!("{} verification mismatch(es)", report.verification_mismatches.len()),
                                rgb(0xD9_77_06).into(),
                                Hsla::from(rgb(0xD9_77_06)).opacity(0.14),
                            ))
                        })
                        .when(report.reboot_recommended, |this| {
                            this.child(badge_pill("Reboot recommended", status_fg, status_bg))
                        }),
                )
                .when_some(report.snapshot_id.as_ref(), |this, sid| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("Snapshot ID: {sid}")),
                    )
                })
                .when_some(report.restore_point_message.as_ref(), |this, msg| {
                    this.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .p_2()
                            .rounded(px(8.0))
                            .bg(cx.theme().secondary.opacity(0.35))
                            .child(Icon::new(IconName::ShieldCheck).xsmall().text_color(rgb(0x16_A3_4A)))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(msg.clone()),
                            ),
                    )
                })
                .when(!report.failed.is_empty(), |this| {
                    this.child(
                        v_flex()
                            .gap_1()
                            .p_2()
                            .rounded(px(8.0))
                            .bg(cx.theme().danger.opacity(0.10))
                            .border_1()
                            .border_color(cx.theme().danger.opacity(0.30))
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().danger)
                                    .child("Failed Operations"),
                            )
                            .child(
                                v_flex()
                                    .id("deb-res-failed")
                                    .max_h(px(120.0))
                                    .overflow_y_scroll()
                                    .gap_0p5()
                                    .children(report.failed.iter().map(|(target, err)| {
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child(format!("• {target}: {err}"))
                                    })),
                            ),
                    )
                })
                .when(!report.verification_mismatches.is_empty(), |this| {
                    this.child(
                        v_flex()
                            .gap_1()
                            .p_2()
                            .rounded(px(8.0))
                            .bg(Hsla::from(rgb(0xD9_77_06)).opacity(0.10))
                            .border_1()
                            .border_color(Hsla::from(rgb(0xD9_77_06)).opacity(0.30))
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(rgb(0xD9_77_06))
                                    .child("Post-Apply Verification Mismatches"),
                            )
                            .child(
                                v_flex()
                                    .id("deb-res-verify")
                                    .max_h(px(120.0))
                                    .overflow_y_scroll()
                                    .gap_0p5()
                                    .children(report.verification_mismatches.iter().map(|m| {
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child(format!("• {m}"))
                                    })),
                            ),
                    )
                })
                .when(report.reboot_recommended, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("Some system-level tweaks or optional features require a Windows restart to take full effect."),
                    )
                })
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
                                .when_some(reg_path, |this, p| {
                                    let v_reg = view.clone();
                                    this.child(
                                        Button::new("deb-res-open-reg")
                                            .outline()
                                            .small()
                                            .icon(IconName::FolderOpen)
                                            .label("Open .reg Backup")
                                            .on_click(move |_, _, cx| {
                                                if let Some(parent) = p.parent() {
                                                    #[cfg(windows)]
                                                    {
                                                        if let Err(err) = std::process::Command::new("explorer.exe")
                                                            .arg(parent)
                                                            .spawn()
                                                        {
                                                            let msg = format!(
                                                                "Could not open backup folder {}: {err}",
                                                                parent.display()
                                                            );
                                                            tracing::warn!("{msg}");
                                                            v_reg.update(cx, |app, cx| {
                                                                app.push_toast(
                                                                    Some("Folder Error"),
                                                                    msg,
                                                                    Some(crate::toasts::ToastLevel::Error),
                                                                    cx,
                                                                );
                                                            });
                                                        }
                                                    }
                                                    #[cfg(not(windows))]
                                                    let _ = (parent, &v_reg, cx);
                                                }
                                            }),
                                    )
                                })
                                .when(report.restart_explorer, |this| {
                                    this.child(
                                        Button::new("deb-res-restart-exp")
                                            .outline()
                                            .small()
                                            .icon(IconName::RotateCcw)
                                            .label("Restart Explorer Now")
                                            .on_click(move |_, _, cx| {
                                                v_exp.update(cx, |app, cx| {
                                                    app.restart_explorer_now(cx);
                                                });
                                            }),
                                    )
                                }),
                        )
                        .child(
                            Button::new("deb-res-done")
                                .primary()
                                .small()
                                .label("Done")
                                .on_click(move |_, _, cx| {
                                    v_done.update(cx, |app, cx| {
                                        app.state.debloat.show_result_modal = false;
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
        )
}
