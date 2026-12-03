use crate::app::AltairApp;
use crate::components::{badge_pill, format_task_status_label, installed_app_icon_with_cache};
use crate::state::AltairState;
use crate::toasts::ToastLevel;
use altair_core::{QueueTaskKind, QueueTaskStatus};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 6: Activity Queue & Power-User Terminal Log Drawer.
pub fn render_queue(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let v_drawer = view.clone();
    let v_clear = view.clone();
    let v_pause = view.clone();
    let v_admin_all = view.clone();
    let failed_count = state.failed_tasks().len();
    let can_elevate = !altair_pm::is_running_elevated();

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
                        .when(can_elevate && failed_count > 0, |this| {
                            this.child(
                                Button::new("queue-retry-admin-all")
                                    .primary()
                                    .small()
                                    .icon(IconName::ShieldCheck)
                                    .label(format!("Retry Failed as Admin ({failed_count})"))
                                    .on_click(move |_, window, cx| {
                                        v_admin_all.update(cx, |app, cx| {
                                            app.retry_all_failed_as_admin(window, cx);
                                        });
                                    }),
                            )
                        })
                        .child({
                            let is_paused = state.queue_paused;
                            Button::new("queue-pause-resume")
                                .outline()
                                .small()
                                .label(if is_paused {
                                    "Resume Queue"
                                } else {
                                    "Pause Queue"
                                })
                                .on_click(move |_, _, cx| {
                                    v_pause.update(cx, |app, cx| {
                                        app.set_queue_paused(!is_paused, cx);
                                    });
                                })
                        })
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
                    let status_color = match task.status {
                        QueueTaskStatus::Queued => cx.theme().muted_foreground,
                        QueueTaskStatus::Downloading | QueueTaskStatus::Installing => {
                            if task.kind == QueueTaskKind::Uninstall {
                                cx.theme().warning
                            } else if task.status == QueueTaskStatus::Downloading {
                                cx.theme().primary
                            } else {
                                cx.theme().accent
                            }
                        }
                        QueueTaskStatus::Completed => cx.theme().success,
                        QueueTaskStatus::Failed => cx.theme().danger,
                        QueueTaskStatus::Cancelled => cx.theme().warning,
                    };
                    let status_text = format_task_status_label(task);
                    let installed_match = state.find_installed_by_package_id(&task.package_id);
                    let icon_path = task
                        .app_slug
                        .as_deref()
                        .or_else(|| installed_match.and_then(|i| i.catalog_slug.as_deref()))
                        .and_then(|slug| state.icon_paths.get(slug))
                        .map(|p| p.as_path());
                    let launch_loc = installed_match.and_then(|i| i.install_location.clone());
                    let tid = task.id;
                    let can_launch = task.status == QueueTaskStatus::Completed
                        && task.kind != QueueTaskKind::Uninstall;
                    let can_open_detail = task.kind != QueueTaskKind::Uninstall
                        || task.status != QueueTaskStatus::Completed;
                    let has_logs = !task.logs.is_empty();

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
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_2p5()
                                                .items_center()
                                                .child(installed_app_icon_with_cache(
                                                    &task.app_name,
                                                    icon_path,
                                                    32.0,
                                                ))
                                                .child(badge_pill(
                                                    task.kind.label(),
                                                    cx.theme().foreground,
                                                    cx.theme().secondary,
                                                ))
                                                .child({
                                                    let v_name = view.clone();
                                                    let slug = task.app_slug.clone();
                                                    let pkg = task.package_id.clone();
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "q-title-{tid}"
                                                        )))
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .cursor_pointer()
                                                        .on_click(move |_, _, cx| {
                                                            let s = slug.clone();
                                                            let p = pkg.clone();
                                                            v_name.update(cx, |app, cx| {
                                                                app.open_queue_task_detail(
                                                                    s.as_deref(),
                                                                    &p,
                                                                    cx,
                                                                );
                                                            });
                                                        })
                                                        .child(task.app_name.clone())
                                                })
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .truncate()
                                                        .child(task.package_id.clone()),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .items_center()
                                                .child(badge_pill(
                                                    &match task.speed_mbps {
                                                        Some(spd) if task.status.is_active() => {
                                                            format!("{status_text} • {spd:.1} MB/s")
                                                        }
                                                        _ if !task.status.is_active() => status_text,
                                                        _ if task.progress >= 1.0 => status_text,
                                                        _ => format!("{status_text} ({:.0}%)", task.progress),
                                                    },
                                                    status_color,
                                                    status_color.opacity(0.16),
                                                ))
                                                .when(can_launch, |this| {
                                                    let v_launch = view.clone();
                                                    let app_nm = task.app_name.clone();
                                                    let loc = launch_loc.clone();
                                                    this.child(
                                                        Button::new(SharedString::from(format!(
                                                            "q-launch-{tid}"
                                                        )))
                                                        .primary()
                                                        .xsmall()
                                                        .icon(IconName::ExternalLink)
                                                        .label("Launch")
                                                        .on_click(move |_, window, cx| {
                                                            let nm = app_nm.clone();
                                                            let l = loc.clone();
                                                            v_launch.update(cx, |app, cx| {
                                                                app.launch_app_from_library(
                                                                    l, nm, window, cx,
                                                                );
                                                            });
                                                        }),
                                                    )
                                                })
                                                .when(can_open_detail, |this| {
                                                    let v_det = view.clone();
                                                    let slug = task.app_slug.clone();
                                                    let pkg = task.package_id.clone();
                                                    this.child(
                                                        Button::new(SharedString::from(format!(
                                                            "q-det-{tid}"
                                                        )))
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Details")
                                                        .on_click(move |_, _, cx| {
                                                            let s = slug.clone();
                                                            let p = pkg.clone();
                                                            v_det.update(cx, |app, cx| {
                                                                app.open_queue_task_detail(
                                                                    s.as_deref(),
                                                                    &p,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                    )
                                                })
                                                .when(
                                                    task.status == QueueTaskStatus::Completed
                                                        && task.kind == QueueTaskKind::Update
                                                        && task.previous_version.is_some(),
                                                    |this| {
                                                        let prev_v = task
                                                            .previous_version
                                                            .clone()
                                                            .unwrap_or_default();
                                                        let v_rb = view.clone();
                                                        this.child(
                                                            Button::new(SharedString::from(
                                                                format!("q-rb-{tid}"),
                                                            ))
                                                            .outline()
                                                            .xsmall()
                                                            .label(format!("Rollback v{prev_v}"))
                                                            .on_click(move |_, window, cx| {
                                                                v_rb.update(cx, |app, cx| {
                                                                    app.rollback_task(
                                                                        tid, window, cx,
                                                                    );
                                                                });
                                                            }),
                                                        )
                                                    },
                                                )
                                                .when(task.status.is_active(), |this| {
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
                                                        let v_retry = view.clone();
                                                        let v_admin = view.clone();
                                                        let show_admin = can_elevate
                                                            && task.status == QueueTaskStatus::Failed;
                                                        let is_tech_mismatch = is_tech_mismatch_error(
                                                            task.error.as_deref(),
                                                        );
                                                        this.child(
                                                            Button::new(SharedString::from(format!(
                                                                "q-retry-{tid}"
                                                            )))
                                                            .outline()
                                                            .xsmall()
                                                            .label(if is_tech_mismatch {
                                                                "Clean Upgrade (Preserves Settings)"
                                                            } else {
                                                                "Retry"
                                                            })
                                                            .on_click(move |_, window, cx| {
                                                                v_retry.update(cx, |app, cx| {
                                                                    app.retry_task(tid, window, cx);
                                                                });
                                                            }),
                                                        )
                                                        .when(show_admin, |b| {
                                                            b.child(
                                                                Button::new(SharedString::from(
                                                                    format!("q-admin-{tid}"),
                                                                ))
                                                                .primary()
                                                                .xsmall()
                                                                .icon(IconName::ShieldCheck)
                                                                .label(if is_tech_mismatch {
                                                                    "Clean Upgrade (Admin)"
                                                                } else {
                                                                    "Retry as Admin"
                                                                })
                                                                .on_click(move |_, window, cx| {
                                                                    v_admin.update(cx, |app, cx| {
                                                                        app.retry_task_as_admin(
                                                                            tid, window, cx,
                                                                        );
                                                                    });
                                                                }),
                                                            )
                                                        })
                                                    },
                                                )
                                                .when(!task.status.is_active() && has_logs, |this| {
                                                    let v_clr = view.clone();
                                                    this.child(
                                                        Button::new(SharedString::from(format!(
                                                            "q-clrlog-{tid}"
                                                        )))
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Clear Log")
                                                        .on_click(move |_, _, cx| {
                                                            v_clr.update(cx, |app, cx| {
                                                                app.clear_task_logs(tid, cx);
                                                            });
                                                        }),
                                                    )
                                                })
                                                .when(!task.status.is_active(), |this| {
                                                    let v_rm = view.clone();
                                                    this.child(
                                                        Button::new(SharedString::from(format!(
                                                            "q-rm-{tid}"
                                                        )))
                                                        .ghost()
                                                        .xsmall()
                                                        .icon(IconName::X)
                                                        .on_click(move |_, _, cx| {
                                                            v_rm.update(cx, |app, cx| {
                                                                app.remove_queue_task(tid, cx);
                                                            });
                                                        }),
                                                    )
                                                }),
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
                                    let is_tech_mismatch =
                                        is_tech_mismatch_error(Some(err.as_str()));
                                    this.child(
                                        v_flex()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().danger)
                                                    .child(err.clone()),
                                            )
                                            .when(is_tech_mismatch, |b| {
                                                b.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("Clean Upgrade removes the previous installer first and installs the new release cleanly. Your app settings & %AppData% files are preserved (leftover cleanup is skipped)."),
                                                )
                                            }),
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
                                    .child({
                                        let v_copy = view.clone();
                                        let v_clr = view.clone();
                                        h_flex()
                                            .gap_1p5()
                                            .child(
                                                Button::new("clear-logs")
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(IconName::Trash)
                                                    .label("Clear Logs")
                                                    .on_click(move |_, _, cx| {
                                                        v_clr.update(cx, |app, cx| {
                                                            app.clear_all_queue_logs(cx);
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new("copy-logs")
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(IconName::Copy)
                                                    .label("Copy Log")
                                                    .on_click(move |_, _, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(
                                                                logs_for_copy.clone(),
                                                            ),
                                                        );
                                                        v_copy.update(cx, |app, cx| {
                                                            app.push_toast(
                                                                None,
                                                                "Copied logs to clipboard",
                                                                Some(ToastLevel::Success),
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                    }),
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

fn is_tech_mismatch_error(err: Option<&str>) -> bool {
    err.is_some_and(|e| {
        e.to_ascii_lowercase()
            .contains("install technology is different")
    })
}
