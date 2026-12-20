use crate::app::AltairApp;
use crate::components::badge_pill;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputContentType};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_github_pat_card(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let configured = state.github_token_configured;
    let show_guide = state.show_pat_setup_guide;
    let v_save_pat = view.clone();
    let v_clear_pat = view.clone();
    let v_toggle_guide = view.clone();
    let v_test_quota = view.clone();

    div()
        .p_3()
        .rounded(px(10.0))
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            v_flex()
                .gap_2()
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
                                .flex_wrap()
                                .child(Icon::new(IconName::Github).small())
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("settings-github-pat-heading")),
                                )
                                .child(badge_pill(
                                    if configured {
                                        "PAT Saved (5,000 req/hr)"
                                    } else {
                                        "Unauthenticated (60 req/hr)"
                                    },
                                    if configured {
                                        cx.theme().success
                                    } else {
                                        cx.theme().muted_foreground
                                    },
                                    if configured {
                                        cx.theme().success.opacity(0.16)
                                    } else {
                                        cx.theme().popover
                                    },
                                ))
                                .when(!configured, |row| {
                                    row.child(badge_pill(
                                        "Recommended",
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.15),
                                    ))
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .when_some(state.github_rate_limit_info.as_ref(), |row, info| {
                                    row.child(badge_pill(
                                        info,
                                        cx.theme().primary,
                                        cx.theme().primary.opacity(0.14),
                                    ))
                                })
                                .child(
                                    Button::new("gh-pat-guide-toggle")
                                        .ghost()
                                        .xsmall()
                                        .icon(if show_guide {
                                            IconName::ChevronUp
                                        } else {
                                            IconName::ChevronDown
                                        })
                                        .label("Token setup guide")
                                        .on_click(move |_, _, cx| {
                                            v_toggle_guide.update(cx, |app, cx| {
                                                app.state.show_pat_setup_guide =
                                                    !app.state.show_pat_setup_guide;
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("settings-github-pat-info")),
                )
                .when(show_guide, |this| {
                    this.child(
                        div()
                            .p_2p5()
                            .rounded(px(8.0))
                            .bg(cx.theme().popover)
                            .border_1()
                            .border_color(cx.theme().border)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("How to create a safe token: 1) Click \"Create Read-Only Token\" below -> name it (e.g. Altair) & pick an expiration -> 2) Under Repository access, select \"Public Repositories (read-only)\" (leave all account/write permissions off) -> 3) Generate token, paste it here, and click Save Token."),
                    )
                })
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(240.0))
                                .child(
                                    Input::new(&app_root.github_pat_input)
                                        .small()
                                        .content_type(InputContentType::Password)
                                        .mask_toggle(),
                                ),
                        )
                        .child(
                            Button::new("gh-pat-create-link")
                                .outline()
                                .small()
                                .icon(IconName::ExternalLink)
                                .label("Create Read-Only Token")
                                .tooltip("Open GitHub Fine-Grained Personal Access Token generator in your browser")
                                .on_click(|_, _, cx| {
                                    cx.open_url(
                                        "https://github.com/settings/personal-access-tokens/new",
                                    );
                                }),
                        )
                        .child(
                            Button::new("gh-pat-test-quota")
                                .outline()
                                .small()
                                .icon(IconName::RefreshCw)
                                .label("Refresh Quota")
                                .tooltip("Verify GitHub API rate limit and refresh remaining quota")
                                .on_click(move |_, _, cx| {
                                    v_test_quota.update(cx, |app, cx| {
                                        app.probe_github_rate_limit(true, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("gh-pat-save")
                                .primary()
                                .small()
                                .icon(IconName::ShieldCheck)
                                .label(if configured {
                                    "Update Token"
                                } else {
                                    "Save Token"
                                })
                                .tooltip("Store read-only GitHub PAT encrypted in Windows Credential Manager")
                                .on_click(move |_, window, cx| {
                                    v_save_pat.update(cx, |app, cx| {
                                        app.save_github_pat(window, cx);
                                    });
                                }),
                        )
                        .when(configured, |row| {
                            row.child(
                                Button::new("gh-pat-clear")
                                    .danger()
                                    .outline()
                                    .small()
                                    .icon(IconName::Trash)
                                    .label("Remove Token")
                                    .tooltip("Delete saved GitHub token from Windows Credential Manager")
                                    .on_click(move |_, window, cx| {
                                        v_clear_pat.update(cx, |app, cx| {
                                            app.clear_github_pat(window, cx);
                                        });
                                    }),
                            )
                        }),
                ),
        )
        .into_any_element()
}
