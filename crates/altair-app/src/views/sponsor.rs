use crate::components::{altair_logo, badge_pill, sticky_page};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Dedicated Sponsor & Ethical Funding Screen.
pub fn render_sponsor(cx: &App) -> impl IntoElement {
    let header = div()
        .p_6()
        .rounded(px(16.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().primary.opacity(0.35))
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
                                    "MIT / APACHE-2.0 • ZERO TELEMETRY • ZERO ADS",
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
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .max_w(px(720.0))
                        .child("Altair is independent, open-source Windows software built in pure Rust with GPUI by GER Studio. Every feature stays free forever—no paywalls, no sponsored listings, and no telemetry."),
                ),
        );

    let body = v_flex()
        .gap_5()
        .w_full()
        .child(
            div()
                .grid()
                .grid_cols(3)
                .gap_4()
                .child(funding_card(
                    "Windows Code Signing",
                    "Funds Trusted Signing / OV certificates so Windows Defender SmartScreen trusts Altair installers automatically.",
                    cx,
                ))
                .child(funding_card(
                    "Catalog & Mirror Infra",
                    "Supports altair.gerstudio.com hosting, automated release pipelines, and future CDN catalog mirrors.",
                    cx,
                ))
                .child(funding_card(
                    "Maintainer Time",
                    "Supports ongoing WinGet/Scoop compatibility updates, curated app verification, and new Windows features.",
                    cx,
                )),
        )
        .child(
            div()
                .p_5()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Every contribution directly funds Windows signing and ongoing development."),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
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
                                            cx.open_url(
                                                "https://github.com/dcryptoniun/AltairAppStore",
                                            )
                                        }),
                                )
                                .child(
                                    Button::new("spon-bmc")
                                        .outline()
                                        .icon(IconName::Coffee)
                                        .label("Buy Me a Coffee")
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://buymeacoffee.com/mayankmeena")
                                        }),
                                )
                                .child(
                                    Button::new("spon-ger")
                                        .ghost()
                                        .icon(IconName::Globe)
                                        .label("gerstudio.com")
                                        .tooltip("Visit GER Studio")
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://gerstudio.com")
                                        }),
                                ),
                        ),
                ),
        );

    sticky_page(header, body, cx)
}

fn funding_card(title: &str, desc: &str, cx: &App) -> Div {
    div()
        .p_5()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            v_flex()
                .gap_2()
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(desc.to_string()),
                ),
        )
}
