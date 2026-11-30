use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::AltairState;
use altair_core::QueueTaskStatus;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 6: Activity Queue & Power-User Terminal Log Drawer.
pub fn render_queue(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let v_drawer = view.clone();
    let v_clear = view.clone();

    let combined_logs: String = state
        .queue
        .iter()
        .flat_map(|t| {
            std::iter::once(format!(
                "=== [{}] {} ({}) ===",
                t.kind.label(),
                t.app_name,
                t.package_id
            ))
            .chain(t.logs.iter().cloned())
        })
        .collect::<Vec<_>>()
        .join("\n");

    v_flex()
        .gap_4()
        .w_full()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xl()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child("Activity Queue & Logs"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Real-time package operations, progress streams, and audit history."),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("queue-toggle-logs")
                                .outline()
                                .small()
                                .icon(IconName::Terminal)
                                .label(if state.terminal_drawer_open {
                                    "Hide Terminal Drawer"
                                } else {
                                    "Show Terminal Drawer"
                                })
                                .on_click(move |_, _, cx| {
                                    v_drawer.update(cx, |app, cx| {
                                        app.state.terminal_drawer_open = !app.state.terminal_drawer_open;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("queue-clear-done")
                                .ghost()
                                .small()
                                .label("Clear Completed")
                                .on_click(move |_, _, cx| {
                                    v_clear.update(cx, |app, cx| {
                                        app.state.queue.retain(|t| t.status.is_active());
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
        )
        .child(if state.queue.is_empty() {
            div()
                .p_8()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("Queue is idle. Install or update any app to watch live progress and command output here.")
                .into_any_element()
        } else {
            v_flex()
                .gap_2()
                .children(state.queue.iter().map(|task| {
                    let (status_label, status_color) = match task.status {
                        QueueTaskStatus::Queued => ("Queued", cx.theme().muted_foreground),
                        QueueTaskStatus::Downloading => ("Downloading", cx.theme().primary),
                        QueueTaskStatus::Installing => ("Installing", cx.theme().accent),
                        QueueTaskStatus::Completed => ("Completed", cx.theme().success),
                        QueueTaskStatus::Failed => ("Failed", cx.theme().danger),
                        QueueTaskStatus::Cancelled => ("Cancelled", cx.theme().warning),
                    };

                    div()
                        .p_4()
                        .rounded(px(12.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            v_flex()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(badge_pill(
                                                    task.kind.label(),
                                                    cx.theme().foreground,
                                                    cx.theme().secondary,
                                                ))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(task.app_name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(task.package_id.clone()),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .child(badge_pill(
                                                    &format!("{status_label} ({:.0}%)", task.progress),
                                                    status_color,
                                                    status_color.opacity(0.16),
                                                ))
                                                .when(task.status.is_active(), |this| {
                                                    let tid = task.id;
                                                    let v_cancel = view.clone();
                                                    this.child(
                                                        Button::new(SharedString::from(format!(
                                                            "q-cancel-{tid}"
                                                        )))
                                                        .danger()
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Cancel")
                                                        .on_click(move |_, _, cx| {
                                                            v_cancel.update(cx, |app, cx| {
                                                                app.cancel_task(tid, cx);
                                                            });
                                                        }),
                                                    )
                                                })
                                                .when(
                                                    matches!(
                                                        task.status,
                                                        QueueTaskStatus::Failed
                                                            | QueueTaskStatus::Cancelled
                                                    ),
                                                    |this| {
                                                        let tid = task.id;
                                                        let v_retry = view.clone();
                                                        this.child(
                                                            Button::new(SharedString::from(format!(
                                                                "q-retry-{tid}"
                                                            )))
                                                            .outline()
                                                            .xsmall()
                                                            .label("Retry")
                                                            .on_click(move |_, window, cx| {
                                                                v_retry.update(cx, |app, cx| {
                                                                    app.retry_task(tid, window, cx);
                                                                });
                                                            }),
                                                        )
                                                    },
                                                ),
                                        ),
                                )
                                .child(
                                    Progress::new(SharedString::from(format!(
                                        "q-prog-{}",
                                        task.id
                                    )))
                                    .loading(task.status.is_active() && task.progress <= 0.5)
                                    .value(task.progress),
                                )
                                .when_some(task.error.as_ref(), |this, err| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().danger)
                                            .child(err.clone()),
                                    )
                                }),
                        )
                }))
                .into_any_element()
        })
        // Power-User Terminal Drawer
        .when(state.terminal_drawer_open, |this| {
            let logs_for_copy = combined_logs.clone();
            this.child(
                div()
                    .p_4()
                    .rounded(px(12.0))
                    .bg(rgba(0x0909_0DFF))
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().accent)
                                            .child("POWER-USER TERMINAL STREAM"),
                                    )
                                    .child(
                                        Button::new("copy-logs")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Copy)
                                            .label("Copy Log")
                                            .on_click(move |_, window, cx| {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    logs_for_copy.clone(),
                                                ));
                                                window.push_notification("Copied logs to clipboard", cx);
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .max_h(px(260.0))
                                    .overflow_y_scrollbar()
                                    .text_xs()
                                    .text_color(rgba(0xCBD5_E1FF))
                                    .child(if combined_logs.is_empty() {
                                        "No command output recorded yet.".to_string()
                                    } else {
                                        combined_logs
                                    }),
                            ),
                    ),
            )
        })
}
