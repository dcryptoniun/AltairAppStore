use crate::app::AltairApp;
use crate::components::{altair_logo, badge_pill, hover_card_div, sticky_page};
use crate::state::{AltairState, Screen};
use crate::toasts::ToastLevel;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

const BUG_REPORT_URL: &str =
    "https://github.com/dcryptoniun/AltairAppStore/issues/new?template=bug_report.yml";
const FEATURE_REQUEST_URL: &str =
    "https://github.com/dcryptoniun/AltairAppStore/issues/new?template=feature_request.yml";
const APP_SUBMISSION_URL: &str =
    "https://github.com/dcryptoniun/AltairAppStore/issues/new?template=app_submission.yml";
const ALL_ISSUES_URL: &str = "https://github.com/dcryptoniun/AltairAppStore/issues";

/// Dedicated Support, Bug Reporting & Feature Request Screen.
pub fn render_support(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let logs_dir = state.paths.logs_dir();
    let data_dir = state.paths.data_dir.clone();
    let diag_text = state.build_diagnostic_summary();

    let header = div()
        .p_6()
        .rounded(px(16.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().accent.opacity(0.35))
        .child(
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .gap_4()
                        .items_center()
                        .child(altair_logo(52.0))
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(badge_pill(
                                    "GITHUB ISSUES • COMMUNITY SUPPORT",
                                    cx.theme().accent,
                                    cx.theme().accent.opacity(0.16),
                                ))
                                .child(
                                    div()
                                        .text_2xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("support-title")),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .max_w(px(720.0))
                        .child(state.t("support-subtitle")),
                ),
        );

    let body = v_flex()
        .gap_5()
        .w_full()
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap_4()
                .child(action_card(
                    "sup-card-bug",
                    "Report a Bug / Issue",
                    "Report crashes, WinGet/Scoop parsing errors, UI glitches, or startup issues using the Bug Report template.",
                    "Open Bug Report Form",
                    IconName::Bug,
                    true,
                    BUG_REPORT_URL,
                    cx,
                ))
                .child(action_card(
                    "sup-card-feat",
                    "Request a Feature",
                    "Propose new storefront features, keyboard workflows, package manager options, or Starter Pack improvements.",
                    "Open Feature Request Form",
                    IconName::Sparkles,
                    true,
                    FEATURE_REQUEST_URL,
                    cx,
                ))
                .child(action_card(
                    "sup-card-app",
                    "Suggest a Curated App",
                    "Recommend an awesome free/open-source Windows app or utility for Altair's curated catalog.",
                    "Submit App Suggestion",
                    IconName::Package,
                    false,
                    APP_SUBMISSION_URL,
                    cx,
                ))
                .child(action_card(
                    "sup-card-all",
                    "Browse Open Issues",
                    "Check existing discussions, known issues, and active roadmap fixes on GitHub before posting.",
                    "View All GitHub Issues",
                    IconName::Github,
                    false,
                    ALL_ISSUES_URL,
                    cx,
                )),
        )
        .child({
            let v_open_logs = view.clone();
            let v_exp_logs = view.clone();
            let v_clr_logs = view.clone();
            let event_count = state.audit_logs.len();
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
                            v_flex()
                                .flex_1()
                                .min_w(px(260.0))
                                .gap_1()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(state.t("support-activity-logs-title")),
                                        )
                                        .child(badge_pill(
                                            &format!("{event_count} events"),
                                            cx.theme().primary,
                                            cx.theme().primary.opacity(0.14),
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("support-activity-logs-desc")),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .child(
                                    Button::new("sup-activity-open")
                                        .primary()
                                        .small()
                                        .icon(IconName::ScrollText)
                                        .label(state.t("support-activity-logs-open"))
                                        .tooltip("Browse, filter, and search persistent Activity Logs")
                                        .on_click(move |_, _, cx| {
                                            v_open_logs.update(cx, |app, cx| {
                                                app.navigate(Screen::Logs, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("sup-activity-export")
                                        .outline()
                                        .small()
                                        .icon(IconName::Download)
                                        .label(state.t("logs-export"))
                                        .tooltip("Export Activity Logs to .txt or .jsonl")
                                        .on_click(move |_, window, cx| {
                                            v_exp_logs.update(cx, |app, cx| {
                                                app.export_audit_logs(window, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("sup-activity-clear")
                                        .danger()
                                        .ghost()
                                        .small()
                                        .icon(IconName::Trash)
                                        .label(state.t("logs-clear"))
                                        .tooltip("Clear persistent Activity Logs history on disk")
                                        .on_click(move |_, _, cx| {
                                            v_clr_logs.update(cx, |app, cx| {
                                                app.clear_audit_logs(cx);
                                            });
                                        }),
                                ),
                        ),
                )
        })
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
                            v_flex()
                                .flex_1()
                                .min_w(px(260.0))
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child("Local Diagnostics & Documentation"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "Altair v{} • App Data: {} (crash & debug runtime logs stored separately from Activity Logs)",
                                            env!("CARGO_PKG_VERSION"),
                                            data_dir.display()
                                        )),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .child(
                                    Button::new("sup-copy-diag")
                                        .outline()
                                        .small()
                                        .icon(IconName::Copy)
                                        .label("Copy Diagnostics")
                                        .tooltip("Copy Altair version, PM status, and recent errors for GitHub issues")
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                diag_text.clone(),
                                            ));
                                            view.update(cx, |app, cx| {
                                                app.push_toast(
                                                    None,
                                                    "Copied diagnostic summary to clipboard",
                                                    Some(ToastLevel::Success),
                                                    cx,
                                                );
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("sup-open-logs")
                                        .outline()
                                        .small()
                                        .icon(IconName::FolderOpen)
                                        .label("Open Logs Folder")
                                        .tooltip("Open local Altair logs directory in File Explorer")
                                        .on_click(move |_, _, cx| {
                                            cx.open_with_system(&logs_dir);
                                        }),
                                )
                                .child(
                                    Button::new("sup-open-website")
                                        .outline()
                                        .small()
                                        .icon(IconName::Globe)
                                        .label("Website (altair.gerstudio.com)")
                                        .tooltip("Open Altair App Store website in your browser")
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://altair.gerstudio.com");
                                        }),
                                )
                                .child(
                                    Button::new("sup-open-docs")
                                        .primary()
                                        .small()
                                        .icon(IconName::BookOpen)
                                        .label("Documentation")
                                        .tooltip("Open online documentation at altair.gerstudio.com/docs")
                                        .on_click(|_, _, cx| {
                                            cx.open_url("https://altair.gerstudio.com/docs");
                                        }),
                                ),
                        ),
                ),
        );

    sticky_page(
        "scroll-support",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn action_card(
    id: &'static str,
    title: &str,
    desc: &str,
    btn_label: &str,
    icon: IconName,
    primary_style: bool,
    target_url: &'static str,
    cx: &App,
) -> Stateful<Div> {
    let btn = Button::new(SharedString::from(format!("{id}-btn")))
        .icon(icon)
        .label(btn_label.to_string());
    let btn = if primary_style {
        btn.primary()
    } else {
        btn.outline()
    };

    hover_card_div(id, cx)
        .p_5()
        .rounded(px(12.0))
        .cursor_pointer()
        .on_click(move |_, _, cx| cx.open_url(target_url))
        .child(
            v_flex()
                .gap_3()
                .justify_between()
                .child(
                    v_flex()
                        .gap_1p5()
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
                .child(
                    h_flex()
                        .justify_start()
                        .child(btn.on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            cx.open_url(target_url);
                        })),
                ),
        )
}
