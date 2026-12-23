use super::risk_colors;
use crate::app::AltairApp;
use crate::components::{EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill};
use crate::state::{DebloaterTab, Screen};
use altair_core::load_embedded_presets;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_overview(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let deb = &app_root.state.debloat;
    let Some(scan) = deb.scan.as_ref() else {
        let v_scan = view.clone();
        return v_flex().w_full().child(
            EmptyState::new(
                "deb-empty-scan",
                IconName::Sparkles,
                "Scan your Windows configuration",
                "Altair performs a read-only check of privacy, AI, ads, services, and preinstalled apps before suggesting any changes.",
            )
            .tone(EmptyStateTone::Primary)
            .variant(EmptyStateVariant::Compact)
            .reduced_motion(app_root.state.effective_reduced_motion())
            .action(
                Button::new("deb-empty-scan-btn")
                    .primary()
                    .small()
                    .icon(IconName::RefreshCw)
                    .label("Scan System Now")
                    .on_click(move |_, _, cx| {
                        v_scan.update(cx, |app, cx| app.refresh_debloat_scan(cx));
                    }),
            )
            .render(cx),
        );
    };

    let sum = &scan.summary;
    let score_color: Hsla = if sum.cleanliness_score >= 80 {
        rgb(0x16_A3_4A).into()
    } else if sum.cleanliness_score >= 50 {
        rgb(0xD9_77_06).into()
    } else {
        cx.theme().primary
    };

    let metric_card =
        |id: &'static str, title: &'static str, val: String, sub: String, tint: Hsla| {
            v_flex()
                .id(id)
                .flex_1()
                .min_w(px(160.0))
                .gap_1()
                .p_3p5()
                .rounded(px(12.0))
                .bg(cx.theme().secondary.opacity(0.45))
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(title),
                )
                .child(div().text_2xl().font_bold().text_color(tint).child(val))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(sub),
                )
        };

    let score_row = h_flex()
        .w_full()
        .gap_3()
        .flex_wrap()
        .child(metric_card(
            "deb-m-score",
            "Cleanliness Score",
            format!("{}/100", sum.cleanliness_score),
            format!(
                "{} of {} tweaks applied",
                sum.applied_tweaks, sum.total_tweaks
            ),
            score_color,
        ))
        .child(metric_card(
            "deb-m-privacy",
            "Privacy & Telemetry",
            format!(
                "{}/{}",
                sum.privacy_telemetry_applied, sum.privacy_telemetry_total
            ),
            "Hardened policies".into(),
            cx.theme().primary,
        ))
        .child(metric_card(
            "deb-m-ai",
            "Windows AI & Copilot",
            format!("{}/{}", sum.ai_suppressed, sum.ai_total),
            "Suppressed surfaces".into(),
            rgb(0x8B_5C_F6).into(),
        ))
        .child(metric_card(
            "deb-m-bloat",
            "Bloat Candidates",
            sum.bloat_candidates_installed.to_string(),
            "Removable promo apps".into(),
            if sum.bloat_candidates_installed == 0 {
                rgb(0x16_A3_4A).into()
            } else {
                rgb(0xD9_77_06).into()
            },
        ));

    let drift_banner = (!deb.drift_items.is_empty()).then(|| {
        let v_drift = view.clone();
        let count = deb.drift_items.len();
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .flex_wrap()
            .gap_3()
            .p_3()
            .rounded(px(12.0))
            .bg(Hsla::from(rgb(0xD9_77_06)).opacity(0.12))
            .border_1()
            .border_color(Hsla::from(rgb(0xD9_77_06)).opacity(0.4))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(Icon::new(IconName::TriangleAlert).small().text_color(rgb(0xD9_77_06)))
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("{count} setting(s) drifted after a Windows Update")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Re-apply your previously chosen settings with a single snapshot & diff preview."),
                            ),
                    ),
            )
            .child(
                Button::new("deb-drift-reapply")
                    .primary()
                    .small()
                    .icon(IconName::RotateCcw)
                    .label("Review Drift & Re-apply")
                    .on_click(move |_, _, cx| {
                        v_drift.update(cx, |app, cx| app.stage_debloat_drift_reapply(cx));
                    }),
            )
    });

    let presets = load_embedded_presets().unwrap_or_default();
    let preset_cards = v_flex()
        .w_full()
        .gap_2p5()
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(cx.theme().foreground)
                .child("One-Click Safe Presets"),
        )
        .child(
            h_flex()
                .w_full()
                .gap_3()
                .flex_wrap()
                .children(presets.into_iter().map(|preset| {
                    let (fg, bg) = risk_colors(preset.risk_ceiling, cx);
                    let pid = preset.id.clone();
                    let v_apply = view.clone();
                    let meta = if preset.id == "windows-defaults" {
                        "Reverts managed tweaks".to_string()
                    } else if preset.bloat_app_patterns.is_empty() {
                        format!("{} tweaks · 0 apps removed", preset.tweak_ids.len())
                    } else {
                        format!(
                            "{} tweaks · up to {} promo apps",
                            preset.tweak_ids.len(),
                            preset.bloat_app_patterns.len()
                        )
                    };
                    v_flex()
                        .flex_1()
                        .min_w(px(230.0))
                        .justify_between()
                        .gap_3()
                        .p_3p5()
                        .rounded(px(12.0))
                        .bg(cx.theme().secondary.opacity(0.32))
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(preset.name),
                                        )
                                        .child(badge_pill(preset.risk_ceiling.label(), fg, bg)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(preset.description),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(meta),
                                ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("deb-pr-btn-{}", preset.id)))
                                .map(|b| {
                                    if preset.id == "safe-recommended" {
                                        b.primary()
                                    } else {
                                        b.outline()
                                    }
                                })
                                .small()
                                .label("Stage & Preview Diff")
                                .on_click(move |_, _, cx| {
                                    let id = pid.clone();
                                    v_apply.update(cx, |app, cx| {
                                        app.stage_debloat_preset(&id, cx);
                                    });
                                }),
                        )
                })),
        );

    let v_startup = view.clone();
    let v_recovery = view.clone();
    let v_apps = view.clone();
    let quick_links = h_flex()
        .w_full()
        .gap_2()
        .flex_wrap()
        .child(
            Button::new("deb-ql-apps")
                .outline()
                .small()
                .icon(IconName::Trash)
                .label("Review Bloatware Apps")
                .on_click(move |_, _, cx| {
                    v_apps.update(cx, |app, cx| {
                        app.state.debloat.active_tab = DebloaterTab::Apps;
                        cx.notify();
                    });
                }),
        )
        .child(
            Button::new("deb-ql-startup")
                .outline()
                .small()
                .icon(IconName::Rocket)
                .label("Manage Startup Apps")
                .on_click(move |_, _, cx| {
                    v_startup.update(cx, |app, cx| app.navigate(Screen::Startup, cx));
                }),
        )
        .child(
            Button::new("deb-ql-recovery")
                .outline()
                .small()
                .icon(IconName::ShieldCheck)
                .label("Windows Restore Points")
                .on_click(move |_, _, cx| {
                    v_recovery.update(cx, |app, cx| app.navigate(Screen::Recovery, cx));
                }),
        );

    v_flex()
        .w_full()
        .gap_4()
        .child(score_row)
        .when_some(drift_banner, |this, b| this.child(b))
        .child(preset_cards)
        .child(quick_links)
}
