use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::state::Screen;
use crate::toasts::ToastLevel;
use altair_core::QueueAutoClearScope;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

use super::super::{field_label, settings_section, toggle_row};

pub(in crate::views::settings) fn render_logs_queue_tab(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let state = &app_root.state;
    let s = &state.settings;
    let v_open_logs = view.clone();
    let v_open_logs_dir = view.clone();
    let v_exp_logs = view.clone();
    let v_clr_logs = view.clone();
    let v_clr_q = view.clone();
    let v_diag_cp = view.clone();
    let logs_dir = state.paths.logs_dir();

    v_flex()
        .gap_4()
        .w_full()
        .child(
            div()
                .p_3p5()
                .rounded(px(10.0))
                .bg(cx.theme().primary.opacity(0.08))
                .border_1()
                .border_color(cx.theme().primary.opacity(0.35))
                .child(
                    h_flex()
                        .gap_3()
                        .items_start()
                        .child(
                            Icon::new(IconName::ShieldCheck)
                                .small()
                                .text_color(cx.theme().primary),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(state.t("settings-logs-privacy-title")),
                                        )
                                        .child(badge_pill(
                                            &state.t("settings-logs-privacy-badge"),
                                            cx.theme().success,
                                            cx.theme().success.opacity(0.16),
                                        )),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(state.t("settings-logs-privacy-desc")),
                                ),
                        ),
                ),
        )
        .child(settings_section(
            &state.t("settings-queue-section"),
            v_flex()
                .gap_3()
                .child(toggle_row(
                    "q-always-show-term",
                    &state.t("settings-always-show-terminal"),
                    s.always_show_queue_terminal,
                    Some("On by default. Keeps the bottom Terminal Output drawer open whenever viewing Activity Queue."),
                    cx,
                    {
                        let v = view.clone();
                        move |enabled, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.always_show_queue_terminal = enabled;
                                app.state.terminal_drawer_open = enabled;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Always Show Queue Terminal",
                                    if enabled { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            });
                        }
                    },
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("settings-queue-autoremove-desc")),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-auto-remove-label"), cx))
                        .children(
                            [
                                (0u32, "Off (Manual)"),
                                (5, "5 min"),
                                (15, "15 min"),
                                (30, "30 min"),
                                (60, "1 hour"),
                                (1440, "24 hours"),
                            ]
                            .into_iter()
                            .map(|(mins, lbl)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("q-autoclr-{mins}"),
                                    lbl,
                                    s.queue_auto_clear_minutes == mins,
                                    None,
                                    Some("Prune finished Activity Queue entries once older than this duration"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.queue_auto_clear_minutes = mins;
                                            app.state.save_settings();
                                            app.audit_setting_change("Queue Auto-Remove Interval", lbl);
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-removal-scope-label"), cx))
                        .children(
                            [
                                QueueAutoClearScope::CompletedOnly,
                                QueueAutoClearScope::AllFinished,
                            ]
                            .into_iter()
                            .map(|scope| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("q-clrscope-{scope:?}"),
                                    scope.display_label(),
                                    s.queue_auto_clear_scope == scope,
                                    None,
                                    Some("Choose whether failed/cancelled queue entries are also auto-pruned"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.queue_auto_clear_scope = scope;
                                            app.state.save_settings();
                                            app.audit_setting_change(
                                                "Queue Auto-Remove Scope",
                                                scope.display_label(),
                                            );
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        )
                        .child(
                            Button::new("set-q-clear-now")
                                .outline()
                                .small()
                                .icon(IconName::Trash)
                                .label(state.t("settings-btn-clear-queue-now"))
                                .tooltip("Immediately remove all finished entries from Activity Queue")
                                .on_click(move |_, _, cx| {
                                    v_clr_q.update(cx, |app, cx| {
                                        app.state.queue.retain(|t| t.status.is_active());
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
            cx,
        ))
        .child(settings_section(
            &state.t("settings-audit-section"),
            v_flex()
                .gap_3()
                .child({
                    let audit_path = state.paths.audit_log_path().display().to_string();
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.tf(
                            "settings-audit-summary",
                            &[
                                (
                                    "count",
                                    altair_core::FluentValue::from(state.audit_logs.len() as i64),
                                ),
                                ("path", altair_core::FluentValue::from(audit_path.as_str())),
                            ],
                        ))
                })
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-audit-retention-label"), cx))
                        .children(
                            [
                                (0u16, "Manual (Keep)"),
                                (3, "3 days"),
                                (7, "7 days"),
                                (15, "15 days"),
                                (30, "30 days"),
                            ]
                            .into_iter()
                            .map(|(days, lbl)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("audit-ret-{days}"),
                                    lbl,
                                    s.audit_log_retention_days == days,
                                    None,
                                    Some("Automatically prune persistent Activity Logs older than this many days (default: 15 days)"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.set_audit_log_retention_days(days, cx);
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label("Diagnostic Logs:", cx))
                        .children(
                            [
                                (0u16, "Manual (Keep)"),
                                (7, "7 days"),
                                (14, "14 days (Recommended)"),
                                (30, "30 days"),
                            ]
                            .into_iter()
                            .map(|(days, lbl)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("diag-ret-{days}"),
                                    lbl,
                                    s.diagnostic_log_retention_days == days,
                                    None,
                                    Some("Rotate & auto-prune local altair-diag-YYYY-MM-DD.log files older than this many days (14 days recommended)"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.set_diagnostic_log_retention_days(days, cx);
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("set-open-logs")
                                .primary()
                                .small()
                                .icon(IconName::ScrollText)
                                .label(state.t("settings-btn-open-logs-page"))
                                .tooltip("Browse, filter, and search recorded application & package history")
                                .on_click(move |_, _, cx| {
                                    v_open_logs.update(cx, |app, cx| {
                                        app.navigate(Screen::Logs, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("set-export-logs")
                                .outline()
                                .small()
                                .icon(IconName::Download)
                                .label(state.t("settings-btn-export-audit"))
                                .tooltip("Save audit log history to a .txt or .jsonl file")
                                .on_click(move |_, window, cx| {
                                    v_exp_logs.update(cx, |app, cx| app.export_audit_logs(window, cx));
                                }),
                        )
                        .child(
                            Button::new("set-copy-diag")
                                .outline()
                                .small()
                                .icon(IconName::Copy)
                                .label(state.t("settings-btn-copy-diag"))
                                .tooltip("Copy Altair version, PM status, and recent errors to paste into a GitHub issue")
                                .on_click(move |_, _, cx| {
                                    v_diag_cp.update(cx, |app, cx| {
                                        let diag = app.state.build_diagnostic_summary();
                                        cx.write_to_clipboard(ClipboardItem::new_string(diag));
                                        app.push_toast(
                                            None,
                                            "Copied local diagnostic summary to clipboard",
                                            Some(ToastLevel::Success),
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .child(
                            Button::new("set-open-logs-dir")
                                .outline()
                                .small()
                                .icon(IconName::FolderOpen)
                                .label(state.t("settings-btn-open-logs-folder"))
                                .tooltip("Open local logs directory containing audit.jsonl and altair-diag-*.log files")
                                .on_click(move |_, _, cx| {
                                    if let Err(err) = std::fs::create_dir_all(&logs_dir) {
                                        let msg = format!(
                                            "Could not create logs folder {}: {err}",
                                            logs_dir.display()
                                        );
                                        tracing::warn!("{msg}");
                                        v_open_logs_dir.update(cx, |app, cx| {
                                            app.push_toast(
                                                Some("Folder Error"),
                                                msg,
                                                Some(ToastLevel::Error),
                                                cx,
                                            );
                                        });
                                        return;
                                    }
                                    cx.open_with_system(&logs_dir);
                                }),
                        )
                        .child(
                            Button::new("set-clear-logs")
                                .danger()
                                .outline()
                                .small()
                                .icon(IconName::Trash)
                                .label(state.t("settings-btn-clear-audit"))
                                .tooltip("Erase stored audit history from disk")
                                .on_click(move |_, _, cx| {
                                    v_clr_logs.update(cx, |app, cx| app.clear_audit_logs(cx));
                                }),
                        ),
                ),
            cx,
        ))
}
