use crate::components::{altair_logo, badge_pill, sticky_page};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Dedicated Sponsor & Community Support Screen.
pub fn render_sponsor(cx: &App) -> impl IntoElement {
    let primary = cx.theme().primary;
    let border = cx.theme().border;
    let elevated = cx.theme().secondary;

    let header = div()
        .id("spon-header-card")
        .p_6()
        .rounded(px(16.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(primary.opacity(0.35))
        .hover(move |s| s.border_color(primary.opacity(0.55)).shadow_sm())
        .child(
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .gap_4()
                        .items_center()
                        .child(altair_logo(56.0))
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(badge_pill(
                                    "MIT / APACHE-2.0 • ZERO TELEMETRY",
                                    cx.theme().success,
                                    cx.theme().success.opacity(0.16),
                                ))
                                .child(
                                    div()
                                        .text_2xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child("Sponsor Altair App Store"),
                                ),
                        ),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            h_flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Altair is independent, open-source Windows software built in pure Rust with GPUI by"),
                                )
                                .child(
                                    Button::new("spon-author-github")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::Github)
                                        .label("Mayank Meena (@dcryptoniun)")
                                        .tooltip("Open Mayank Meena (@dcryptoniun) on GitHub")
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://github.com/dcryptoniun")
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Every core feature stays free forever—no paywalls and zero telemetry."),
                        ),
                ),
        );

    let bmc_bg = rgb(0xFFDD00);
    let bmc_hover = rgb(0xFFE84D);
    let bmc_border = rgb(0xEAB308);
    let bmc_ink = rgb(0x111827);

    let body = v_flex().gap_5().w_full().child(
        div()
            .id("spon-cta-card")
            .p_6()
            .rounded(px(14.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(border)
            .hover(move |s| {
                s.bg(elevated.opacity(0.65))
                    .border_color(primary.opacity(0.45))
                    .shadow_sm()
            })
            .child(
                h_flex()
                    .w_full()
                    .justify_center()
                    .items_center()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        Button::new("spon-gh")
                            .primary()
                            .icon(IconName::Heart)
                            .label("Sponsor on GitHub (@dcryptoniun)")
                            .on_click(|_, _, cx| {
                                cx.open_url("https://github.com/sponsors/dcryptoniun")
                            }),
                    )
                    .child(
                        Button::new("spon-star")
                            .outline()
                            .icon(IconName::Star)
                            .label("Star on GitHub")
                            .tooltip("Open dcryptoniun/AltairAppStore on GitHub to star the repo")
                            .on_click(|_, _, cx| {
                                cx.open_url("https://github.com/dcryptoniun/AltairAppStore")
                            }),
                    )
                    .child(
                        div()
                            .id("spon-bmc")
                            .h(px(34.0))
                            .px_4()
                            .rounded(px(8.0))
                            .bg(bmc_bg)
                            .border_1()
                            .border_color(bmc_border)
                            .text_color(bmc_ink)
                            .shadow_sm()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(move |s| s.bg(bmc_hover).shadow_md())
                            .tooltip(|window, cx| {
                                Tooltip::new("Buy Mayank Meena a Coffee").build(window, cx)
                            })
                            .on_click(|_, _, cx| {
                                cx.open_url("https://buymeacoffee.com/mayankmeena")
                            })
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(Icon::new(IconName::Coffee).small().text_color(bmc_ink))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(bmc_ink)
                                            .child("Buy Me a Coffee"),
                                    ),
                            ),
                    )
                    .child(
                        Button::new("spon-ger")
                            .ghost()
                            .icon(IconName::Globe)
                            .label("gerstudio.com")
                            .tooltip("Visit gerstudio.com")
                            .on_click(|_, _, cx| cx.open_url("https://gerstudio.com")),
                    ),
            ),
    );

    sticky_page(header, body, cx)
}
