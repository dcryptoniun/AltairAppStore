use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill, filter_chip_with_hint,
    hover_card_div, sticky_page,
};
use crate::state::{AuditLogFilter, Screen};
use altair_core::{AuditCategory, AuditLevel};
use chrono::Local;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen: Persistent Audit Logs recording installs, settings edits, ignores, and errors.
pub fn render_logs(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let state = &app_root.state;
    let query = state.audit_search.trim().to_ascii_lowercase();
    let all_filtered: Vec<_> = state
        .audit_logs
        .iter()
        .filter(|e| state.audit_filter.matches(e.category, e.level))
        .filter(|e| {
            query.is_empty()
                || e.action.to_ascii_lowercase().contains(&query)
                || e.details.to_ascii_lowercase().contains(&query)
                || e.target
                    .as_deref()
                    .is_some_and(|t| t.to_ascii_lowercase().contains(&query))
        })
        .collect();
    let total_filtered = all_filtered.len();
    let show_all = state.logs_show_all;
    let visible_count = if show_all {
        total_filtered
    } else {
        total_filtered.min(300)
    };
    let filtered: Vec<_> = all_filtered.into_iter().take(visible_count).collect();
    let v_show_all = view.clone();

    let v_export = view.clone();
    let v_clear = view.clone();
    let v_sup = view.clone();

    let header = v_flex()
        .gap_3()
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
                                .child(
                                    Button::new("logs-back-support")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::ArrowLeft)
                                        .label(state.t("nav-support"))
                                        .tooltip("Return to Help & Support")
                                        .on_click(move |_, _, cx| {
                                            v_sup.update(cx, |app, cx| {
                                                app.navigate(Screen::Support, cx);
                                            });
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("logs-title")),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.tf(
                                            "logs-subtitle",
                                            &[(
                                                "count",
                                                altair_core::FluentValue::from(
                                                    state.audit_logs.len() as i64,
                                                ),
                                            )],
                                        )),
                                )
                                .child(badge_pill(
                                    &match state.settings.audit_log_retention_days {
                                        0 => "Retention: Manual".to_string(),
                                        d => format!("Auto-prune: {d}d"),
                                    },
                                    cx.theme().primary,
                                    cx.theme().primary.opacity(0.14),
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("logs-export")
                                .outline()
                                .small()
                                .icon(IconName::Download)
                                .label(state.t("logs-export"))
                                .tooltip("Save Activity Logs history to a .txt or .jsonl file")
                                .on_click(move |_, window, cx| {
                                    v_export
                                        .update(cx, |app, cx| app.export_audit_logs(window, cx));
                                }),
                        )
                        .child(
                            Button::new("logs-clear")
                                .danger()
                                .outline()
                                .small()
                                .icon(IconName::Trash)
                                .label(state.t("logs-clear"))
                                .tooltip("Clear persistent Activity Logs history on disk")
                                .on_click(move |_, _, cx| {
                                    v_clear.update(cx, |app, cx| app.clear_audit_logs(cx));
                                }),
                        ),
                ),
        )
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .child(audit_filter_chip(
                            "All",
                            "Show all recorded events",
                            AuditLogFilter::All,
                            state.audit_filter,
                            view.clone(),
                            cx,
                        ))
                        .child(audit_filter_chip(
                            "Packages",
                            "Show installs, updates, uninstalls, pins, and ignores",
                            AuditLogFilter::Packages,
                            state.audit_filter,
                            view.clone(),
                            cx,
                        ))
                        .child(audit_filter_chip(
                            "Settings",
                            "Show theme, notification, scheduler, and policy changes",
                            AuditLogFilter::Settings,
                            state.audit_filter,
                            view.clone(),
                            cx,
                        ))
                        .child(audit_filter_chip(
                            "Errors",
                            "Show failures and error events",
                            AuditLogFilter::Errors,
                            state.audit_filter,
                            view.clone(),
                            cx,
                        ))
                        .child(audit_filter_chip(
                            "System",
                            "Show startup, sync, cleanup, and dependency setup events",
                            AuditLogFilter::System,
                            state.audit_filter,
                            view.clone(),
                            cx,
                        )),
                )
                .child(
                    div()
                        .w(px(280.0))
                        .max_w_full()
                        .child(Input::new(&app_root.audit_search_input).cleanable(true)),
                ),
        );

    let reduced_motion = state.effective_reduced_motion();
    let body = if filtered.is_empty() {
        if state.audit_logs.is_empty() {
            EmptyState::new(
                "logs-empty-card",
                IconName::ScrollText,
                state.t("empty-logs-title"),
                state.t("empty-logs-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Neutral)
            .reduced_motion(reduced_motion)
            .render(cx)
        } else {
            let has_filter_chip = state.audit_filter != AuditLogFilter::All;
            let has_query = !query.is_empty();
            let v_clr_logs = view.clone();
            let cta = if has_filter_chip {
                Some(
                    Button::new("logs-empty-clear-flt")
                        .outline()
                        .small()
                        .label(state.t("empty-clear-filters-cta"))
                        .on_click(move |_, _, cx| {
                            v_clr_logs.update(cx, |app, cx| {
                                app.state.audit_filter = AuditLogFilter::All;
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                )
            } else if has_query {
                Some(
                    Button::new("logs-empty-clear-q")
                        .outline()
                        .small()
                        .label(state.t("empty-clear-search-cta"))
                        .on_click(move |_, window, cx| {
                            v_clr_logs.update(cx, |app, cx| {
                                app.state.audit_search.clear();
                                app.audit_search_input
                                    .update(cx, |inp, cx| inp.set_value("", window, cx));
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                )
            } else {
                None
            };
            EmptyState::new(
                "logs-empty-filtered",
                IconName::FunnelX,
                state.t("empty-filtered-title"),
                state.t("empty-logs-filtered-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Neutral)
            .reduced_motion(reduced_motion)
            .action_opt(cta)
            .render(cx)
        }
    } else {
        v_flex()
            .gap_1p5()
            .w_full()
            .children(filtered.into_iter().map(|entry| {
                let lvl_color = match entry.level {
                    AuditLevel::Info => cx.theme().primary,
                    AuditLevel::Success => cx.theme().success,
                    AuditLevel::Warning => cx.theme().warning,
                    AuditLevel::Error => cx.theme().danger,
                };
                let cat_label = match entry.category {
                    AuditCategory::Packages => "Packages",
                    AuditCategory::Settings => "Settings",
                    AuditCategory::Errors => "Errors",
                    AuditCategory::System => "System",
                };
                let ts_local = entry
                    .timestamp
                    .with_timezone(&Local)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string();

                hover_card_div(
                    SharedString::from(format!("log-row-{ts_local}-{}", entry.action)),
                    cx,
                )
                .px_4()
                .py_2p5()
                .rounded(px(10.0))
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .items_center()
                                        .flex_wrap()
                                        .child(badge_pill(
                                            cat_label,
                                            cx.theme().foreground,
                                            cx.theme().secondary,
                                        ))
                                        .child(badge_pill(
                                            entry.level.label(),
                                            lvl_color,
                                            lvl_color.opacity(0.16),
                                        ))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(entry.action.clone()),
                                        )
                                        .when_some(entry.target.as_ref(), |this, tgt| {
                                            this.child(badge_pill(
                                                tgt,
                                                cx.theme().accent,
                                                cx.theme().accent.opacity(0.14),
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(entry.details.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .flex_shrink_0()
                                .text_color(cx.theme().muted_foreground)
                                .child(ts_local),
                        ),
                )
            }))
            .when(total_filtered > 300, |this| {
                this.child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .px_4()
                        .py_2p5()
                        .mt_1()
                        .rounded(px(10.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "Showing {visible_count} of {total_filtered} matching audit events"
                                )),
                        )
                        .child(
                            Button::new("logs-toggle-show-all")
                                .outline()
                                .xsmall()
                                .label(if show_all {
                                    "Collapse to Latest 300".to_string()
                                } else {
                                    format!("Show All ({total_filtered})")
                                })
                                .tooltip("Toggle showing all matching audit log entries")
                                .on_click(move |_, _, cx| {
                                    v_show_all.update(cx, |app, cx| {
                                        app.state.logs_show_all = !app.state.logs_show_all;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
            })
            .into_any_element()
    };

    sticky_page(
        "scroll-logs",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}

fn audit_filter_chip(
    label: &str,
    hint: &str,
    filter: AuditLogFilter,
    active_filter: AuditLogFilter,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    filter_chip_with_hint(
        &format!("log-flt-{filter:?}"),
        label,
        active_filter == filter,
        None,
        Some(hint),
        cx,
        move |_, cx| {
            view.update(cx, |app, cx| {
                app.state.audit_filter = filter;
                cx.notify();
            });
        },
    )
}
