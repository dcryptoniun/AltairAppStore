use crate::components::{altair_logo, badge_pill};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Screen 9: Ethical Open-Source Support & Donations.
pub fn render_support(cx: &App) -> impl IntoElement {
    v_flex()
        .gap_5()
        .w_full()
        .child(
            div()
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
                                            "100% OPEN SOURCE • ZERO TELEMETRY • ZERO ADS",
                                            cx.theme().success,
                                            cx.theme().success.opacity(0.16),
                                        ))
                                        .child(
                                            div()
                                                .text_2xl()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child("Support Altair App Store"),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .max_w(px(700.0))
                                .child("Altair is independent, open-source software built in pure Rust with GPUI. Every feature is unlocked forever—no paywalls, no nagging popups, and no telemetry."),
                        ),
                ),
        )
        .child(
            div()
                .grid()
                .grid_cols(3)
                .gap_4()
                .child(funding_card(
                    "Windows Code Signing",
                    "Funds OV/Trusted Signing certificates so Windows SmartScreen trusts Altair releases out of the box.",
                    cx,
                ))
                .child(funding_card(
                    "Zero-Cost Catalog Infra",
                    "Covers domain registration, CDN edge mirrors for catalog.sqlite.zst, and automated CI builds.",
                    cx,
                ))
                .child(funding_card(
                    "Maintainer Time",
                    "Supports ongoing WinGet/Scoop compatibility updates, curated app reviews, and new Windows features.",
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
                        .gap_3()
                        .flex_wrap()
                        .items_center()
                        .child(
                            Button::new("sup-gh")
                                .primary()
                                .icon(IconName::Heart)
                                .label("GitHub Sponsors")
                                .on_click(|_, _, cx| cx.open_url("https://github.com/sponsors/dcryptoniun")),
                        )
                        .child(
                            Button::new("sup-kofi")
                                .outline()
                                .icon(IconName::ExternalLink)
                                .label("Ko-fi")
                                .on_click(|_, _, cx| cx.open_url("https://ko-fi.com")),
                        )
                        .child(
                            Button::new("sup-oc")
                                .outline()
                                .icon(IconName::ExternalLink)
                                .label("Open Collective")
                                .on_click(|_, _, cx| cx.open_url("https://opencollective.com")),
                        ),
                ),
        )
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
