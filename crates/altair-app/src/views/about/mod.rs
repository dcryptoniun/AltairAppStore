use crate::app::AltairApp;
use crate::components::{altair_logo, badge_pill, dev_build_badge, hover_card_div, sticky_page};
use crate::state::{AltairState, Screen, SelfUpdateStatus};
use crate::views::changelog::{
    BUNDLED_CHANGELOG, parse_changelog_sections, render_self_update_actions,
};
use altair_core::is_debug_build;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

mod sections;
use sections::{
    info_tile, related_repo_card, render_contributors_section, render_third_party_libraries_section,
};

pub fn render_about(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> AnyElement {
    let primary = cx.theme().primary;
    let border = cx.theme().border;
    let channel = altair_pm::current_altair_install_channel(state.paths.is_portable);

    let v_sup = view.clone();
    let v_toggle_chg = view.clone();

    let source_md = state
        .remote_changelog
        .as_deref()
        .unwrap_or(BUNDLED_CHANGELOG);
    let sections = parse_changelog_sections(source_md);

    let header = div()
        .p_6()
        .rounded(px(16.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(primary.opacity(0.35))
        .child(
            v_flex()
                .gap_4()
                .w_full()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_4()
                        .child(
                            h_flex()
                                .gap_4()
                                .items_center()
                                .child(altair_logo(58.0))
                                .child(
                                    v_flex()
                                        .gap_1()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .flex_wrap()
                                                .child(
                                                    div()
                                                        .text_2xl()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child("Altair App Store"),
                                                )
                                                .child(badge_pill(
                                                    concat!("v", env!("CARGO_PKG_VERSION")),
                                                    primary,
                                                    primary.opacity(0.16),
                                                ))
                                                .child(badge_pill(
                                                    channel.display_label(),
                                                    cx.theme().accent,
                                                    cx.theme().accent.opacity(0.14),
                                                ))
                                                .when(is_debug_build(), |b| {
                                                    b.child(dev_build_badge("about-dev-badge", cx))
                                                }),
                                        )
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(state.t("about-subtitle")),
                                                )
                                                .child(
                                                    Button::new("about-author-github")
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::Github)
                                                        .label("Mayank Meena (@dcryptoniun)")
                                                        .tooltip(
                                                            "Open Mayank Meena (@dcryptoniun) on GitHub",
                                                        )
                                                        .on_click(|_, _, cx| {
                                                            cx.open_url(
                                                                "https://github.com/dcryptoniun",
                                                            )
                                                        }),
                                                ),
                                        ),
                                ),
                        )
                        .child(render_self_update_actions(
                            &state.self_update,
                            channel,
                            state.pending_self_update_after_queue,
                            state.active_queue_count(),
                            &view,
                            cx,
                        )),
                )
                .when_some(
                    match &state.self_update {
                        SelfUpdateStatus::Downloading { percent, .. } => Some(*percent),
                        _ => None,
                    },
                    |this, pct| {
                        this.child(
                            Progress::new("about-self-update-prog")
                                .loading(pct <= 0.5)
                                .value(pct),
                        )
                    },
                )
                .when_some(
                    match &state.self_update {
                        SelfUpdateStatus::Available(rel)
                        | SelfUpdateStatus::ReadyToInstall { release: rel, .. }
                            if !rel.notes.trim().is_empty() =>
                        {
                            Some((rel.tag_name.clone(), rel.notes.clone()))
                        }
                        _ => None,
                    },
                    |this, (tag, notes)| {
                        this.child(
                            div()
                                .p_3()
                                .rounded(px(10.0))
                                .bg(cx.theme().secondary)
                                .child(
                                    v_flex()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().accent)
                                                .child(format!("Release Notes for {tag}")),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .child(notes),
                                        ),
                                ),
                        )
                    },
                )
                .when_some(
                    match &state.self_update {
                        SelfUpdateStatus::Failed(err) => Some(err.clone()),
                        _ => None,
                    },
                    |this, err| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(format!("Self-update error: {err}")),
                        )
                    },
                ),
        );

    let bmc_bg = rgb(0xFFDD00);
    let bmc_hover = rgb(0xFFE84D);
    let bmc_border = rgb(0xEAB308);
    let bmc_ink = rgb(0x111827);

    let body = v_flex()
        .gap_4()
        .w_full()
        // Sponsor & Community Support Strip
        .child(
            div()
                .p_5()
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(border)
                .child(
                    v_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .justify_center()
                                .child(badge_pill(
                                    "MIT / APACHE-2.0 • ZERO TELEMETRY",
                                    cx.theme().success,
                                    cx.theme().success.opacity(0.16),
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("about-free-forever")),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .justify_center()
                                .items_center()
                                .flex_wrap()
                                .gap_3()
                                .child(
                                    Button::new("about-spon-gh")
                                        .primary()
                                        .icon(IconName::Heart)
                                        .label("Sponsor on GitHub (@dcryptoniun)")
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://github.com/sponsors/dcryptoniun")
                                        }),
                                )
                                .child(
                                    Button::new("about-star-gh")
                                        .outline()
                                        .icon(IconName::Star)
                                        .label(state.t("tb-star-github"))
                                        .tooltip(
                                            "Open dcryptoniun/AltairAppStore on GitHub to star the repo",
                                        )
                                        .on_click(|_, _, cx| {
                                            cx.open_url(
                                                "https://github.com/dcryptoniun/AltairAppStore",
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .id("about-spon-bmc")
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
                                            Tooltip::new("Buy Mayank Meena a Coffee")
                                                .build(window, cx)
                                        })
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://buymeacoffee.com/mayankmeena")
                                        })
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(
                                                    Icon::new(IconName::Coffee)
                                                        .small()
                                                        .text_color(bmc_ink),
                                                )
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
                                    Button::new("about-spon-ger")
                                        .outline()
                                        .small()
                                        .icon(IconName::Globe)
                                        .label("gerstudio.com")
                                        .tooltip("Visit gerstudio.com")
                                        .on_click(|_, _, cx| cx.open_url("https://gerstudio.com")),
                                ),
                        ),
                ),
        )
        // Quick Info Cards Grid
        .child(
            div()
                .grid()
                .grid_cols(4)
                .gap_3()
                .child(info_tile(
                    &state.t("about-tile-build"),
                    concat!("Rust Edition 2024 • v", env!("CARGO_PKG_VERSION")),
                    channel.display_label(),
                    cx,
                ))
                .child(info_tile(
                    &state.t("about-tile-license"),
                    "MIT OR Apache-2.0",
                    "Zero Telemetry • Open Source",
                    cx,
                ))
                .child(
                    hover_card_div("about-open-website", cx)
                        .p_3()
                        .rounded(px(12.0))
                        .cursor_pointer()
                        .tooltip(|window, cx| {
                            Tooltip::new("Open https://altair.gerstudio.com in your browser")
                                .build(window, cx)
                        })
                        .on_click(|_, _, cx| cx.open_url("https://altair.gerstudio.com"))
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state.t("about-tile-catalog")),
                                        )
                                        .child(
                                            Icon::new(IconName::ExternalLink)
                                                .xsmall()
                                                .text_color(cx.theme().muted_foreground),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(primary)
                                        .child("altair.gerstudio.com"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("SHA-256 Verified Releases"),
                                ),
                        ),
                )
                .child(
                    hover_card_div("about-open-support", cx)
                        .p_3()
                        .rounded(px(12.0))
                        .cursor_pointer()
                        .tooltip(|window, cx| {
                            Tooltip::new(
                                "Open Support, GitHub Issues, Activity Logs & Local Diagnostics",
                            )
                            .build(window, cx)
                        })
                        .on_click(move |_, _, cx| {
                            v_sup.update(cx, |app, cx| {
                                app.navigate(Screen::Support, cx);
                            });
                        })
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state.t("about-tile-help")),
                                        )
                                        .child(
                                            Icon::new(IconName::ChevronRight)
                                                .xsmall()
                                                .text_color(cx.theme().muted_foreground),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("nav-support")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(primary)
                                        .child(state.t("about-tile-help-sub")),
                                ),
                        ),
                ),
        )
        // Related Repositories Section (above collapsible panels)
        .child(
            div()
                .p_4()
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(border)
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            Icon::new(IconName::Github)
                                                .small()
                                                .text_color(primary),
                                        )
                                        .child(
                                            div()
                                                .text_base()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(state.t("about-repos-heading")),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("about-repos-subtitle")),
                                ),
                        )
                        .child(
                            div()
                                .grid()
                                .grid_cols(2)
                                .gap_3()
                                .child(related_repo_card(
                                    "about-repo-website",
                                    IconName::Globe,
                                    &state.t("about-repo-website-title"),
                                    "dcryptoniun/altair-website",
                                    &state.t("about-repo-website-desc"),
                                    &state.t("about-repo-open-btn"),
                                    "https://github.com/dcryptoniun/altair-website",
                                    cx,
                                ))
                                .child(related_repo_card(
                                    "about-repo-catalog",
                                    IconName::Package,
                                    &state.t("about-repo-catalog-title"),
                                    "dcryptoniun/altair-catalog",
                                    &state.t("about-repo-catalog-desc"),
                                    &state.t("about-repo-open-btn"),
                                    "https://github.com/dcryptoniun/altair-catalog",
                                    cx,
                                )),
                        ),
                ),
        )
        // Expandable Release Changelog Section
        .child({
            let unread_changelog = state.has_unread_changelog();
            div()
                .p_4()
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(if unread_changelog {
                    primary.opacity(0.65)
                } else {
                    border
                })
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            div()
                                .id("about-changelog-trigger")
                                .w_full()
                                .p_1p5()
                                .rounded(px(10.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(cx.theme().secondary.opacity(0.65)))
                                .on_click(move |_, _, cx| {
                                    v_toggle_chg.update(cx, |app, cx| {
                                        app.state.about_changelog_expanded =
                                            !app.state.about_changelog_expanded;
                                        if app.state.about_changelog_expanded {
                                            app.mark_current_changelog_read(cx);
                                            if app.state.remote_changelog.is_none() {
                                                app.refresh_remote_changelog(cx);
                                            }
                                        }
                                        cx.notify();
                                    });
                                })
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
                                                    Icon::new(IconName::Sparkles)
                                                        .small()
                                                        .text_color(primary),
                                                )
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(state.t("about-changelog-heading")),
                                                )
                                                .when(unread_changelog, |b| {
                                                    b.child(
                                                        div()
                                                            .px_1p5()
                                                            .py(px(2.0))
                                                            .rounded_full()
                                                            .bg(primary)
                                                            .text_color(Hsla::from(rgb(0xFF_FF_FF)))
                                                            .text_xs()
                                                            .font_bold()
                                                            .line_height(relative(1.0))
                                                            .child(concat!(
                                                                "NEW • v",
                                                                env!("CARGO_PKG_VERSION")
                                                            )),
                                                    )
                                                })
                                                .child(badge_pill(
                                                    &format!("{} releases", sections.len()),
                                                    primary,
                                                    primary.opacity(0.14),
                                                )),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1()
                                                .items_center()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(if state.about_changelog_expanded {
                                                    state.t("about-collapse")
                                                } else {
                                                    state.t("about-expand")
                                                })
                                                .child(
                                                    Icon::new(if state.about_changelog_expanded {
                                                        IconName::ChevronUp
                                                    } else {
                                                        IconName::ChevronDown
                                                    })
                                                    .xsmall(),
                                                ),
                                        ),
                                ),
                        )
                        .when(state.about_changelog_expanded, |this| {
                            let release_list = v_flex()
                                .gap_3()
                                .children(sections.into_iter().map(|sec| {
                                    let badge_text = sec
                                        .date
                                        .as_deref()
                                        .map(|d| format!("v{} • {d}", sec.version))
                                        .unwrap_or_else(|| format!("v{}", sec.version));
                                    let is_current = sec.version == env!("CARGO_PKG_VERSION");

                                    let card = if is_current {
                                        div()
                                            .id(SharedString::from(format!(
                                                "chg-sec-{}",
                                                sec.version
                                            )))
                                            .bg(cx.theme().secondary)
                                            .border_1()
                                            .border_color(primary.opacity(0.45))
                                            .hover(move |s| {
                                                s.border_color(primary.opacity(0.75)).shadow_sm()
                                            })
                                    } else {
                                        hover_card_div(
                                            SharedString::from(format!(
                                                "chg-sec-{}",
                                                sec.version
                                            )),
                                            cx,
                                        )
                                    };
                                    card.p_4().rounded(px(12.0)).child(
                                        v_flex()
                                            .gap_2p5()
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .items_center()
                                                    .child(
                                                        h_flex()
                                                            .gap_2()
                                                            .items_center()
                                                            .child(badge_pill(
                                                                &badge_text,
                                                                primary,
                                                                primary.opacity(0.16),
                                                            ))
                                                            .when(is_current, |b| {
                                                                b.child(badge_pill(
                                                                    "Installed",
                                                                    cx.theme().success,
                                                                    cx.theme()
                                                                        .success
                                                                        .opacity(0.16),
                                                                ))
                                                            }),
                                                    )
                                                    .child(
                                                        Button::new(SharedString::from(format!(
                                                            "chg-gh-{}",
                                                            sec.version
                                                        )))
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::ExternalLink)
                                                        .label("GitHub Release")
                                                        .on_click({
                                                            let ver = sec.version.clone();
                                                            move |_, _, cx| {
                                                                cx.open_url(&format!(
                                                                    "https://github.com/dcryptoniun/AltairAppStore/releases/tag/v{ver}"
                                                                ));
                                                            }
                                                        }),
                                                    ),
                                            )
                                            .children(sec.groups.into_iter().map(|grp| {
                                                let grp_color = match grp.title.as_str() {
                                                    "Added" => cx.theme().success,
                                                    "Fixed" => cx.theme().accent,
                                                    "Removed" => cx.theme().warning,
                                                    _ => primary,
                                                };
                                                v_flex()
                                                    .gap_1()
                                                    .child(badge_pill(
                                                        &grp.title,
                                                        grp_color,
                                                        grp_color.opacity(0.14),
                                                    ))
                                                    .children(grp.items.into_iter().map(|item| {
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .pl_2()
                                                            .child(format!("• {item}"))
                                                    }))
                                            })),
                                    )
                                }));

                            this.child(release_list)
                        }),
                )
        })
        // Community Contributors Panel
        .child(render_contributors_section(state, border, cx))
        // Expandable Third-Party Libraries & SDKs Panel
        .child(render_third_party_libraries_section(state, view.clone(), border, cx));

    sticky_page(
        "scroll-about",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
    .into_any_element()
}
