use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, animate_pop_in, badge_pill,
    filter_chip_with_hint, format_task_status_label, hover_card_div, installed_app_icon_with_cache,
    sticky_page_with_footer,
};
use crate::state::{AltairState, QueueFilter, Screen};
use crate::toasts::ToastLevel;
use altair_core::{PackageSourceKind, QueueTask, QueueTaskKind, QueueTaskStatus};
use chrono::Utc;
use gpui_kit::assets::IconName;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 6: Activity Queue & Sticky Power-User Terminal Log Drawer.
pub fn render_queue(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    window: &mut Window,
    cx: &App,
) -> impl IntoElement {
    let state = &app_root.state;
    let v_drawer = view.clone();
    let v_clear = view.clone();
    let v_pause = view.clone();
    let v_admin_all = view.clone();
    let v_retry_all = view.clone();
    let v_diag = view.clone();
    let failed_count = state.failed_tasks().len();
    let active_count = state.queue.iter().filter(|t| t.status.is_active()).count();
    let can_elevate = !altair_pm::is_running_elevated();

    let (terminal_lines, terminal_total_lines, terminal_char_len) = if state.terminal_drawer_open {
        build_queue_terminal_display_lines(
            &state.queue,
            state.terminal_task_filter,
            state.terminal_active_only,
            250,
        )
    } else {
        (Vec::new(), 0, 0)
    };

    let filtered_tasks: Vec<_> = state
        .queue
        .iter()
        .filter(|t| match state.queue_filter {
            QueueFilter::All => true,
            QueueFilter::Active => t.status.is_active(),
            QueueFilter::Failed => t.status == QueueTaskStatus::Failed,
        })
        .collect();

    let header = v_flex()
        .gap_2p5()
        .w_full()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xl()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child(state.t("queue-title")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(state.t("queue-subtitle")),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .when(failed_count > 0, |this| {
                            this.child(
                                Button::new("queue-retry-all")
                                    .outline()
                                    .small()
                                    .icon(IconName::RotateCcw)
                                    .label(format!("Retry Failed ({failed_count})"))
                                    .tooltip("Re-queue all failed operations normally")
                                    .on_click(move |_, window, cx| {
                                        v_retry_all.update(cx, |app, cx| {
                                            app.retry_all_failed(window, cx);
                                        });
                                    }),
                            )
                        })
                        .when(!state.interactive_fallback_queue.is_empty(), |this| {
                            let fb_count = state.interactive_fallback_queue.len();
                            let v_fb = view.clone();
                            let v_fb_dis = view.clone();
                            this.child(
                                Button::new("queue-run-interactive-fb")
                                    .primary()
                                    .small()
                                    .icon(IconName::TriangleAlert)
                                    .label(format!("Run {fb_count} Interactively"))
                                    .tooltip("Run failed silent uninstallers visibly using their raw UninstallString")
                                    .on_click(move |_, window, cx| {
                                        v_fb.update(cx, |app, cx| {
                                            app.run_interactive_fallback_batch(window, cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("queue-dismiss-interactive-fb")
                                    .ghost()
                                    .small()
                                    .icon(IconName::X)
                                    .tooltip("Dismiss interactive fallback list")
                                    .on_click(move |_, _, cx| {
                                        v_fb_dis.update(cx, |app, cx| {
                                            app.dismiss_interactive_fallback(cx);
                                        });
                                    }),
                            )
                        })
                        .when(can_elevate && failed_count > 0, |this| {
                            this.child(
                                Button::new("queue-retry-admin-all")
                                    .primary()
                                    .small()
                                    .icon(IconName::ShieldCheck)
                                    .label(format!("Retry Failed as Admin ({failed_count})"))
                                    .tooltip("Execute all failed operations sequentially under one UAC prompt")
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
                                .tooltip("Pause or resume dispatching newly queued package tasks")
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
                                .tooltip("Toggle sticky bottom WinGet / Scoop / Chocolatey output stream")
                                .on_click(move |_, _, cx| {
                                    v_drawer.update(cx, |app, cx| {
                                        app.state.terminal_drawer_open = !app.state.terminal_drawer_open;
                                        cx.notify();
                                    });
                                }),
                        )
                        .when(active_count > 0, |this| {
                            let v_cancel_all = view.clone();
                            this.child(
                                Button::new("queue-cancel-all")
                                    .danger()
                                    .outline()
                                    .small()
                                    .icon(IconName::X)
                                    .label(format!("Cancel All ({active_count})"))
                                    .tooltip("Cancel all queued tasks and stop running operations")
                                    .on_click(move |_, _, cx| {
                                        v_cancel_all.update(cx, |app, cx| {
                                            app.cancel_all_active_tasks(cx);
                                        });
                                    }),
                            )
                        })
                        .child(
                            Button::new("queue-copy-diag")
                                .outline()
                                .small()
                                .icon(IconName::Copy)
                                .label(state.t("queue-copy-diag"))
                                .tooltip("Copy Altair version, PM status, and recent queue errors for GitHub issues")
                                .on_click(move |_, _, cx| {
                                    v_diag.update(cx, |app, cx| {
                                        let diag = app.state.build_diagnostic_summary();
                                        cx.write_to_clipboard(ClipboardItem::new_string(diag));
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
                            Button::new("queue-clear-done")
                                .outline()
                                .small()
                                .label(state.t("queue-clear-completed"))
                                .tooltip("Remove all finished/failed/cancelled cards from the Activity Queue")
                                .on_click(move |_, _, cx| {
                                    v_clear.update(cx, |app, cx| {
                                        app.state.queue.retain(|t| t.status.is_active());
                                        if let Some(tid) = app.state.terminal_task_filter
                                            && !app.state.queue.iter().any(|t| t.id == tid)
                                        {
                                            app.state.terminal_task_filter = None;
                                        }
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
        )
        .when(!state.queue.is_empty(), |this| {
            let v_all = view.clone();
            let v_act = view.clone();
            let v_fail = view.clone();
            this.child(
                h_flex()
                    .gap_1p5()
                    .items_center()
                    .child(filter_chip_with_hint(
                        "qf-all",
                        &format!("All ({})", state.queue.len()),
                        state.queue_filter == QueueFilter::All,
                        None,
                        None,
                        cx,
                        move |_, cx| {
                            v_all.update(cx, |app, cx| {
                                app.state.queue_filter = QueueFilter::All;
                                cx.notify();
                            });
                        },
                    ))
                    .child(filter_chip_with_hint(
                        "qf-active",
                        &format!("Active ({active_count})"),
                        state.queue_filter == QueueFilter::Active,
                        None,
                        None,
                        cx,
                        move |_, cx| {
                            v_act.update(cx, |app, cx| {
                                app.state.queue_filter = QueueFilter::Active;
                                cx.notify();
                            });
                        },
                    ))
                    .child(filter_chip_with_hint(
                        "qf-failed",
                        &format!("Failed ({failed_count})"),
                        state.queue_filter == QueueFilter::Failed,
                        None,
                        None,
                        cx,
                        move |_, cx| {
                            v_fail.update(cx, |app, cx| {
                                app.state.queue_filter = QueueFilter::Failed;
                                cx.notify();
                            });
                        },
                    )),
            )
        });

    let reduced_motion = state.effective_reduced_motion();
    let body = v_flex()
        .gap_4()
        .flex_1()
        .w_full()
        .child(if filtered_tasks.is_empty() {
            if state.queue.is_empty() {
                let v_explore = view.clone();
                EmptyState::new(
                    "queue-empty-card",
                    IconName::ListChecks,
                    state.t("empty-queue-idle-title"),
                    state.t("empty-queue-idle-desc"),
                )
                .variant(EmptyStateVariant::Page)
                .tone(EmptyStateTone::Primary)
                .status_label(state.t("empty-queue-status"))
                .reduced_motion(reduced_motion)
                .action(
                    Button::new("queue-empty-explore")
                        .primary()
                        .small()
                        .icon(IconName::Rocket)
                        .label(state.t("empty-queue-idle-cta"))
                        .on_click(move |_, _, cx| {
                            v_explore.update(cx, |app, cx| {
                                app.navigate(Screen::Browse, cx);
                            });
                        }),
                )
                .render(cx)
            } else {
                let v_all_tasks = view.clone();
                EmptyState::new(
                    "queue-empty-filtered",
                    IconName::ListFilter,
                    state.t("empty-queue-filtered-title"),
                    state.t("empty-queue-filtered-desc"),
                )
                .variant(EmptyStateVariant::Page)
                .tone(EmptyStateTone::Neutral)
                .reduced_motion(reduced_motion)
                .action(
                    Button::new("queue-empty-show-all")
                        .outline()
                        .small()
                        .label(state.t("empty-queue-filtered-cta"))
                        .on_click(move |_, _, cx| {
                            v_all_tasks.update(cx, |app, cx| {
                                app.state.queue_filter = QueueFilter::All;
                                cx.notify();
                            });
                        }),
                )
                .render(cx)
            }
        } else if state.queue_filter == QueueFilter::All {
            let active_tasks: Vec<&QueueTask> = filtered_tasks
                .iter()
                .copied()
                .filter(|t| t.status.is_active())
                .collect();
            let attention_tasks: Vec<&QueueTask> = filtered_tasks
                .iter()
                .copied()
                .filter(|t| {
                    matches!(
                        t.status,
                        QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
                    )
                })
                .collect();
            let completed_tasks: Vec<&QueueTask> = filtered_tasks
                .iter()
                .copied()
                .filter(|t| t.status == QueueTaskStatus::Completed)
                .collect();

            v_flex()
                .gap_4()
                .when(!active_tasks.is_empty(), |this| {
                    this.child(render_queue_group(
                        "Active & Queued",
                        cx.theme().primary,
                        &active_tasks,
                        state,
                        can_elevate,
                        &view,
                        cx,
                    ))
                })
                .when(!attention_tasks.is_empty(), |this| {
                    this.child(render_queue_group(
                        "Needs Attention",
                        cx.theme().danger,
                        &attention_tasks,
                        state,
                        can_elevate,
                        &view,
                        cx,
                    ))
                })
                .when(!completed_tasks.is_empty(), |this| {
                    this.child(render_queue_group(
                        "Completed",
                        cx.theme().success,
                        &completed_tasks,
                        state,
                        can_elevate,
                        &view,
                        cx,
                    ))
                })
                .into_any_element()
        } else {
            v_flex()
                .gap_2()
                .children(
                    filtered_tasks
                        .into_iter()
                        .map(|task| render_queue_task_card(task, state, can_elevate, &view, cx)),
                )
                .into_any_element()
        });

    let footer = if state.terminal_drawer_open {
        let drawer_max_h = if state.terminal_drawer_expanded {
            px(360.0)
        } else {
            px(200.0)
        };
        let term_handle = app_root.queue_terminal_scroll_handle.clone();
        let cur_sig = (
            terminal_char_len,
            state.terminal_task_filter,
            state.terminal_drawer_expanded,
            state.terminal_active_only,
        );
        let just_opened = !app_root.terminal_was_open.get();
        app_root.terminal_was_open.set(true);

        let cur_y = term_handle.offset().y.as_f32();
        let max_y = term_handle.max_offset().y.as_f32().max(0.0);
        let prev_observed_y = app_root.terminal_last_observed_y.get();
        app_root.terminal_last_observed_y.set(cur_y);

        // Detect manual scrollbar thumb drag away from bottom (pause) or back to bottom (resume).
        if state.terminal_auto_scroll {
            app_root.terminal_paused_base_lines.set(None);
            if !just_opened
                && max_y > 4.0
                && let Some(prev_set_y) = app_root.terminal_last_set_y.get()
                && (cur_y - prev_set_y).abs() > 8.0
                && cur_y > -(max_y - 16.0)
            {
                app_root
                    .terminal_paused_base_lines
                    .set(Some(terminal_total_lines));
                let v_pause = view.clone();
                window.on_next_frame(move |_, cx| {
                    v_pause.update(cx, |app, cx| {
                        if app.state.terminal_auto_scroll {
                            app.state.terminal_auto_scroll = false;
                            app.terminal_last_set_y.set(None);
                            cx.notify();
                        }
                    });
                });
            } else if just_opened || app_root.terminal_last_log_sig.get() != cur_sig {
                app_root.terminal_last_log_sig.set(cur_sig);
                let h_auto = term_handle.clone();
                let v_auto = view.clone();
                window.on_next_frame(move |window, cx| {
                    v_auto.update(cx, |app, _cx| {
                        if !app.state.terminal_auto_scroll || !app.state.terminal_drawer_open {
                            return;
                        }
                        let new_max = h_auto.max_offset().y.as_f32().max(0.0);
                        let target_y = -new_max;
                        h_auto.set_offset(point(px(0.0), px(target_y)));
                        app.terminal_last_set_y.set(Some(target_y));
                        app.terminal_last_observed_y.set(target_y);
                        window.refresh();
                    });
                });
            }
        } else if max_y > 4.0 && cur_y < prev_observed_y - 2.0 && cur_y <= -(max_y - 16.0) {
            app_root.terminal_paused_base_lines.set(None);
            let v_resume = view.clone();
            window.on_next_frame(move |_, cx| {
                v_resume.update(cx, |app, cx| {
                    if !app.state.terminal_auto_scroll {
                        app.state.terminal_auto_scroll = true;
                        let target_y = -app
                            .queue_terminal_scroll_handle
                            .max_offset()
                            .y
                            .as_f32()
                            .max(0.0);
                        app.terminal_last_set_y.set(Some(target_y));
                        cx.notify();
                    }
                });
            });
        }

        let unseen_new_lines = if !state.terminal_auto_scroll {
            app_root
                .terminal_paused_base_lines
                .get()
                .map(|base| terminal_total_lines.saturating_sub(base))
                .unwrap_or(0)
        } else {
            0
        };

        let v_copy = view.clone();
        let v_clr = view.clone();
        let v_exp = view.clone();
        let v_follow = view.clone();
        let v_top = view.clone();
        let v_act = view.clone();
        let v_wheel = view.clone();
        let v_unfilt = view.clone();
        let v_close = view;
        let auto_scroll_on = state.terminal_auto_scroll;
        let active_only_on = state.terminal_active_only;
        let term_handle_btn = term_handle.clone();
        let term_handle_top = term_handle.clone();
        let term_handle_wheel = term_handle.clone();
        Some(animate_pop_in(
            "q-term-drawer-anim",
            state.effective_reduced_motion(),
            div()
                .p_3()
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
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().accent)
                                                .child(state.t("queue-terminal-title")),
                                        )
                                        .child(badge_pill(
                                            &if auto_scroll_on {
                                                format!("Following • {terminal_total_lines} lines")
                                            } else if unseen_new_lines > 0 {
                                                format!(
                                                    "Paused • {terminal_total_lines} lines (+{unseen_new_lines} new)"
                                                )
                                            } else {
                                                format!("Paused • {terminal_total_lines} lines")
                                            },
                                            if auto_scroll_on {
                                                cx.theme().success
                                            } else {
                                                cx.theme().warning
                                            },
                                            if auto_scroll_on {
                                                cx.theme().success.opacity(0.14)
                                            } else {
                                                cx.theme().warning.opacity(0.16)
                                            },
                                        ))
                                        .when(active_count > 0 || active_only_on, |this| {
                                            let btn = Button::new("drawer-active-only")
                                                .xsmall()
                                                .label("Active Only")
                                                .tooltip("Show logs only for currently active queue tasks")
                                                .on_click(move |_, _, cx| {
                                                    v_act.update(cx, |app, cx| {
                                                        app.state.terminal_active_only =
                                                            !app.state.terminal_active_only;
                                                        app.state.terminal_auto_scroll = true;
                                                        app.terminal_paused_base_lines.set(None);
                                                        app.terminal_last_set_y.set(None);
                                                        cx.notify();
                                                    });
                                                });
                                            this.child(if active_only_on {
                                                btn.primary()
                                            } else {
                                                btn.outline()
                                            })
                                        })
                                        .when_some(state.terminal_task_filter, |this, tid| {
                                            let label = state
                                                .queue
                                                .iter()
                                                .find(|t| t.id == tid)
                                                .map(|t| format!("Filtered: {}", t.app_name))
                                                .unwrap_or_else(|| "Filtered Task".to_string());
                                            this.child(
                                                Button::new("drawer-clear-task-filter")
                                                    .outline()
                                                    .xsmall()
                                                    .icon(IconName::X)
                                                    .label(label)
                                                    .tooltip("Show logs across all queue tasks")
                                                    .on_click(move |_, _, cx| {
                                                        v_unfilt.update(cx, |app, cx| {
                                                            app.state.terminal_task_filter = None;
                                                            app.state.terminal_auto_scroll = true;
                                                            app.terminal_paused_base_lines.set(None);
                                                            app.terminal_last_set_y.set(None);
                                                            cx.notify();
                                                        });
                                                    }),
                                            )
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .child(
                                            Button::new("terminal-jump-top")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::ArrowUp)
                                                .label("Top")
                                                .tooltip("Jump to top of log stream (pauses auto-scroll)")
                                                .on_click(move |_, window, cx| {
                                                    let h = term_handle_top.clone();
                                                    v_top.update(cx, |app, cx| {
                                                        app.state.terminal_auto_scroll = false;
                                                        app.terminal_paused_base_lines
                                                            .set(Some(terminal_total_lines));
                                                        app.terminal_last_set_y.set(None);
                                                        h.set_offset(point(px(0.0), px(0.0)));
                                                        app.terminal_last_observed_y.set(0.0);
                                                        window.refresh();
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child({
                                            let follow_label = if auto_scroll_on {
                                                "Auto-Scroll".to_string()
                                            } else if unseen_new_lines > 0 {
                                                format!("Resume (+{unseen_new_lines} new)")
                                            } else {
                                                "Jump to Bottom".to_string()
                                            };
                                            let btn = Button::new("toggle-terminal-auto-scroll")
                                                .xsmall()
                                                .icon(IconName::ArrowDown)
                                                .label(follow_label)
                                                .tooltip(if auto_scroll_on {
                                                    "Following live logs at bottom — scroll up or click to pause"
                                                } else {
                                                    "Auto-scroll paused while reading — click to jump to bottom and resume"
                                                })
                                                .on_click(move |_, window, cx| {
                                                    let h = term_handle_btn.clone();
                                                    v_follow.update(cx, |app, cx| {
                                                        let next = !app.state.terminal_auto_scroll;
                                                        app.state.terminal_auto_scroll = next;
                                                        if next {
                                                            app.terminal_paused_base_lines.set(None);
                                                            let target_y =
                                                                -h.max_offset().y.as_f32().max(0.0);
                                                            h.set_offset(point(px(0.0), px(target_y)));
                                                            app.terminal_last_set_y
                                                                .set(Some(target_y));
                                                            app.terminal_last_observed_y
                                                                .set(target_y);
                                                            window.refresh();
                                                        } else {
                                                            app.terminal_paused_base_lines
                                                                .set(Some(terminal_total_lines));
                                                            app.terminal_last_set_y.set(None);
                                                        }
                                                        cx.notify();
                                                    });
                                                });
                                            if auto_scroll_on {
                                                btn.outline()
                                            } else {
                                                btn.primary()
                                            }
                                        })
                                        .child(
                                            Button::new("toggle-drawer-height")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::ArrowUpDown)
                                                .label(if state.terminal_drawer_expanded {
                                                    "Compact"
                                                } else {
                                                    "Expand"
                                                })
                                                .on_click(move |_, _, cx| {
                                                    v_exp.update(cx, |app, cx| {
                                                        app.state.terminal_drawer_expanded =
                                                            !app.state.terminal_drawer_expanded;
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("clear-logs")
                                                .danger()
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Trash)
                                                .label("Clear Logs")
                                                .on_click(move |_, _, cx| {
                                                    v_clr.update(cx, |app, cx| {
                                                        app.clear_all_queue_logs(cx);
                                                        app.state.terminal_auto_scroll = true;
                                                        app.terminal_paused_base_lines.set(None);
                                                        app.terminal_last_set_y.set(None);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("copy-logs")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Copy)
                                                .label("Copy Log")
                                                .on_click(move |_, _, cx| {
                                                    v_copy.update(cx, |app, cx| {
                                                        let full = build_queue_terminal_full_logs(
                                                            &app.state.queue,
                                                            app.state.terminal_task_filter,
                                                            app.state.terminal_active_only,
                                                        );
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(full),
                                                        );
                                                        app.push_toast(
                                                            None,
                                                            "Copied logs to clipboard",
                                                            Some(ToastLevel::Success),
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("close-drawer")
                                                .ghost()
                                                .xsmall()
                                                .icon(IconName::X)
                                                .tooltip("Hide Terminal Drawer")
                                                .on_click(move |_, _, cx| {
                                                    v_close.update(cx, |app, cx| {
                                                        app.state.terminal_drawer_open = false;
                                                        app.terminal_was_open.set(false);
                                                        app.terminal_paused_base_lines.set(None);
                                                        cx.notify();
                                                    });
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .max_h(drawer_max_h)
                                .child(
                                    div()
                                        .id("queue-terminal-scroll")
                                        .w_full()
                                        .max_h(drawer_max_h)
                                        .overflow_y_scroll()
                                        .lock_scroll_axis()
                                        .track_scroll(&term_handle)
                                        .pr_3()
                                        .child(
                                            v_flex()
                                                .id("queue-terminal-content")
                                                .w_full()
                                                .gap_0p5()
                                                .font_family("Consolas")
                                                .text_xs()
                                                .on_scroll(move |event: &ScrollEvent, window, cx| {
                                                    let delta_y =
                                                        event.delta.pixel_delta(px(36.0)).y.as_f32();
                                                    if delta_y > 0.5 {
                                                        v_wheel.update(cx, |app, cx| {
                                                            if app.state.terminal_auto_scroll {
                                                                app.state.terminal_auto_scroll =
                                                                    false;
                                                                app.terminal_paused_base_lines
                                                                    .set(Some(terminal_total_lines));
                                                                app.terminal_last_set_y.set(None);
                                                                cx.notify();
                                                            }
                                                        });
                                                    } else if delta_y < -0.5 {
                                                        let h_chk = term_handle_wheel.clone();
                                                        let v_chk = v_wheel.clone();
                                                        window.on_next_frame(move |_, cx| {
                                                            let cur = h_chk.offset().y.as_f32();
                                                            let max = h_chk
                                                                .max_offset()
                                                                .y
                                                                .as_f32()
                                                                .max(0.0);
                                                            if max <= 1.0 || cur <= -(max - 16.0) {
                                                                v_chk.update(cx, |app, cx| {
                                                                        if !app
                                                                            .state
                                                                            .terminal_auto_scroll
                                                                        {
                                                                            app.state
                                                                                .terminal_auto_scroll =
                                                                                true;
                                                                            app.terminal_paused_base_lines
                                                                                .set(None);
                                                                            app.terminal_last_set_y
                                                                                .set(Some(-max));
                                                                            cx.notify();
                                                                        }
                                                                    });
                                                            }
                                                        });
                                                    }
                                                })
                                                .when(terminal_lines.is_empty(), |this| {
                                                    this.child(
                                                        div()
                                                            .text_color(rgba(0xCBD5_E1FF))
                                                            .child("No command output recorded yet."),
                                                    )
                                                })
                                                .when(!terminal_lines.is_empty(), |this| {
                                                    this.children(
                                                        terminal_lines.into_iter().map(|line| {
                                                            render_terminal_line(&line, cx)
                                                        }),
                                                    )
                                                }),
                                        ),
                                )
                                .vertical_scrollbar(&term_handle),
                        ),
                ),
        ))
    } else {
        app_root.terminal_was_open.set(false);
        app_root.terminal_paused_base_lines.set(None);
        None
    };

    sticky_page_with_footer(
        "scroll-queue",
        state.effective_reduced_motion(),
        header,
        body,
        footer,
        cx,
    )
}

fn collect_filtered_queue_lines(
    queue: &[QueueTask],
    task_filter: Option<u64>,
    active_only: bool,
) -> Vec<String> {
    // Sort chronologically with inactive/completed tasks above active tasks so newly started
    // tasks always append at the bottom where Smart Auto-Scroll keeps the viewport anchored.
    let mut ordered: Vec<&QueueTask> = queue
        .iter()
        .filter(|t| task_filter.is_none_or(|target_id| t.id == target_id))
        .filter(|t| !active_only || t.status.is_active())
        .collect();
    ordered.sort_by_key(|t| (t.status.is_active(), t.id));

    let mut out = Vec::new();
    for t in ordered {
        out.push(format!(
            "=== [{}] {} ({}) ===",
            t.kind.label(),
            t.app_name,
            t.package_id
        ));
        for line in &t.logs {
            out.push(line.clone());
        }
    }
    out
}

fn build_queue_terminal_full_logs(
    queue: &[QueueTask],
    task_filter: Option<u64>,
    active_only: bool,
) -> String {
    collect_filtered_queue_lines(queue, task_filter, active_only).join("\n")
}

fn build_queue_terminal_display_lines(
    queue: &[QueueTask],
    task_filter: Option<u64>,
    active_only: bool,
    max_lines: usize,
) -> (Vec<String>, usize, usize) {
    let lines = collect_filtered_queue_lines(queue, task_filter, active_only);
    let total = lines.len();
    let char_len: usize = lines.iter().map(|s| s.len() + 1).sum();
    if total <= max_lines {
        return (lines, total, char_len);
    }
    let omitted = total - max_lines;
    let mut displayed = Vec::with_capacity(max_lines + 1);
    displayed.push(format!(
        "... ({omitted} earlier lines omitted in view — click Copy Log for full output) ..."
    ));
    displayed.extend(lines.into_iter().skip(omitted));
    (displayed, total, char_len)
}

fn render_terminal_line(line: &str, cx: &App) -> Div {
    let is_section = line.starts_with("=== [");
    let lower = line.to_ascii_lowercase();
    let color = if is_section {
        cx.theme().accent
    } else if line.starts_with("... (") {
        cx.theme().muted_foreground
    } else if lower.contains("error")
        || lower.contains("failed")
        || lower.contains("timed out")
        || lower.contains("0x8a15")
    {
        cx.theme().danger
    } else if lower.contains("warning")
        || lower.contains("retry")
        || lower.contains("fallback")
        || lower.contains("paused")
        || lower.contains("skip")
    {
        cx.theme().warning
    } else if lower.contains("completed")
        || lower.contains("succeeded")
        || lower.contains("successfully installed")
        || lower.contains("verified")
    {
        cx.theme().success
    } else {
        rgba(0xCBD5_E1FF).into()
    };

    div()
        .w_full()
        .when(is_section, |d| d.pt_1().font_semibold())
        .text_color(color)
        .child(line.to_string())
}

fn summarize_queue_error(err: &str) -> (String, bool) {
    let first_line = err
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(err.trim());
    let mut chars = first_line.chars();
    let truncated: String = chars.by_ref().take(150).collect();
    let is_long =
        err.lines().filter(|l| !l.trim().is_empty()).count() > 1 || chars.next().is_some();
    if is_long && first_line.chars().count() > 150 {
        (format!("{truncated}..."), true)
    } else {
        (first_line.to_string(), is_long)
    }
}

fn render_queue_group(
    title: &str,
    accent: Hsla,
    tasks: &[&QueueTask],
    state: &AltairState,
    can_elevate: bool,
    view: &Entity<AltairApp>,
    cx: &App,
) -> Div {
    v_flex()
        .gap_2()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(accent))
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().muted_foreground)
                        .child(title.to_uppercase()),
                )
                .child(badge_pill(
                    &format!("{}", tasks.len()),
                    accent,
                    accent.opacity(0.14),
                )),
        )
        .children(
            tasks
                .iter()
                .map(|task| render_queue_task_card(task, state, can_elevate, view, cx)),
        )
}

fn render_queue_task_card(
    task: &QueueTask,
    state: &AltairState,
    can_elevate: bool,
    view: &Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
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
    let elapsed_text = format_task_elapsed(task);
    let installed_match = state.find_installed_by_package_id(&task.package_id);
    let icon_path = task
        .app_slug
        .as_deref()
        .or_else(|| installed_match.and_then(|i| i.catalog_slug.as_deref()))
        .and_then(|slug| state.icon_paths.get(slug))
        .map(|p| p.as_path());
    let launch_loc = installed_match.and_then(|i| i.install_location.clone());
    let tid = task.id;
    let can_launch =
        task.status == QueueTaskStatus::Completed && task.kind != QueueTaskKind::Uninstall;
    let can_open_detail =
        task.kind != QueueTaskKind::Uninstall || task.status != QueueTaskStatus::Completed;
    let has_logs = !task.logs.is_empty();
    let is_compact_done = task.status == QueueTaskStatus::Completed;

    hover_card_div(SharedString::from(format!("q-row-{tid}")), cx)
        .px_4()
        .py(if is_compact_done { px(10.0) } else { px(14.0) })
        .rounded(px(12.0))
        .child(
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap_3()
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
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_0p5()
                                        .child(
                                            h_flex()
                                                .gap_1p5()
                                                .items_center()
                                                .min_w_0()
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
                                                .child(badge_pill(
                                                    task.kind.label(),
                                                    cx.theme().muted_foreground,
                                                    cx.theme().secondary,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .truncate()
                                                .child(format!(
                                                    "{} • {}",
                                                    task.source.display_name(),
                                                    task.package_id
                                                )),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .flex_shrink_0()
                                .child(badge_pill(
                                    &match task.speed_mbps {
                                        Some(spd) if task.status.is_active() => {
                                            format!("{status_text} • {spd:.1} MB/s • {elapsed_text}")
                                        }
                                        _ => format!("{status_text} • {elapsed_text}"),
                                    },
                                    status_color,
                                    status_color.opacity(0.16),
                                ))
                                .when(can_launch, |this| {
                                    let v_launch = view.clone();
                                    let app_nm = task.app_name.clone();
                                    let loc = launch_loc.clone();
                                    this.child(
                                        Button::new(SharedString::from(format!("q-launch-{tid}")))
                                            .primary()
                                            .xsmall()
                                            .icon(IconName::ExternalLink)
                                            .label("Launch")
                                            .tooltip("Launch installed app")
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
                                .when(
                                    task.status == QueueTaskStatus::Completed
                                        && task.kind == QueueTaskKind::Update
                                        && task.previous_version.is_some(),
                                    |this| {
                                        let prev_v =
                                            task.previous_version.clone().unwrap_or_default();
                                        let v_rb = view.clone();
                                        this.child(
                                            Button::new(SharedString::from(format!("q-rb-{tid}")))
                                                .outline()
                                                .xsmall()
                                                .label(format!("Rollback v{prev_v}"))
                                                .on_click(move |_, window, cx| {
                                                    v_rb.update(cx, |app, cx| {
                                                        app.rollback_task(tid, window, cx);
                                                    });
                                                }),
                                        )
                                    },
                                )
                                .when(task.status.is_active(), |this| {
                                    let v_cancel = view.clone();
                                    this.child(
                                        Button::new(SharedString::from(format!("q-cancel-{tid}")))
                                            .danger()
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .disabled(task.cancelling)
                                            .label(if task.cancelling {
                                                "Cancelling..."
                                            } else {
                                                "Cancel"
                                            })
                                            .tooltip("Cancel this queued or running task")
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
                                        QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
                                    ),
                                    |this| {
                                        let is_choco_conflict =
                                            altair_pm::is_chocolatey_winget_conflict(
                                                task.error.as_deref(),
                                                &task.package_id,
                                            );
                                        if is_choco_conflict {
                                            let v_choco = view.clone();
                                            let v_ign = view.clone();
                                            let pkg_for_ign = task.package_id.clone();
                                            return this
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "q-choco-{tid}"
                                                    )))
                                                    .primary()
                                                    .xsmall()
                                                    .icon(IconName::Terminal)
                                                    .label("Upgrade via Choco")
                                                    .tooltip("Upgrade Chocolatey natively via `choco upgrade chocolatey` instead of WinGet")
                                                    .on_click(move |_, window, cx| {
                                                        v_choco.update(cx, |app, cx| {
                                                            app.upgrade_chocolatey_via_choco(
                                                                tid, window, cx,
                                                            );
                                                        });
                                                    }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "q-ign-{tid}"
                                                    )))
                                                    .outline()
                                                    .xsmall()
                                                    .icon(IconName::EyeOff)
                                                    .label("Ignore in WinGet")
                                                    .tooltip("Hide future Chocolatey.Chocolatey WinGet update prompts")
                                                    .on_click(move |_, _, cx| {
                                                        let pid = pkg_for_ign.clone();
                                                        v_ign.update(cx, |app, cx| {
                                                            app.ignore_package(&pid, cx);
                                                            app.remove_queue_task(tid, cx);
                                                        });
                                                    }),
                                                );
                                        }

                                        let v_retry = view.clone();
                                        let v_admin = view.clone();
                                        let v_alt = view.clone();
                                        let fallback_source = (task.status
                                            == QueueTaskStatus::Failed
                                            && matches!(
                                                task.kind,
                                                QueueTaskKind::Install
                                                    | QueueTaskKind::Update
                                                    | QueueTaskKind::Adopt
                                            ))
                                        .then(|| {
                                            task.app_slug
                                                .as_deref()
                                                .and_then(|slug| {
                                                    state
                                                        .curated_apps
                                                        .iter()
                                                        .find(|a| a.slug == slug)
                                                })
                                                .and_then(|cat_app| {
                                                    state.fallback_install_source_for_app(
                                                        cat_app,
                                                        task.source,
                                                    )
                                                })
                                        })
                                        .flatten();
                                        let show_admin = can_elevate
                                            && task.status == QueueTaskStatus::Failed
                                            && matches!(
                                                task.source,
                                                PackageSourceKind::Winget
                                                    | PackageSourceKind::Chocolatey
                                            );
                                        let is_tech_mismatch = altair_pm::is_clean_upgrade_error(
                                            task.error.as_deref(),
                                            &task.package_id,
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
                                        .when_some(fallback_source, |b, (alt_src, _)| {
                                            b.child(
                                                Button::new(SharedString::from(format!(
                                                    "q-alt-{tid}"
                                                )))
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::RefreshCw)
                                                .label(format!("Try {alt_src}"))
                                                .tooltip(format!(
                                                    "Retry this package using alternate source {alt_src}"
                                                ))
                                                .on_click(move |_, window, cx| {
                                                    v_alt.update(cx, |app, cx| {
                                                        app.retry_task_with_fallback_source(
                                                            tid, window, cx,
                                                        );
                                                    });
                                                }),
                                            )
                                        })
                                        .when(
                                            task.status == QueueTaskStatus::Failed
                                                && task.kind == QueueTaskKind::Uninstall,
                                            |b| {
                                                let v_int = view.clone();
                                                b.child(
                                                    Button::new(SharedString::from(format!(
                                                        "q-interactive-{tid}"
                                                    )))
                                                    .outline()
                                                    .xsmall()
                                                    .icon(IconName::TriangleAlert)
                                                    .label("Retry Interactive")
                                                    .tooltip("Re-run using the original interactive UninstallString")
                                                    .on_click(move |_, window, cx| {
                                                        v_int.update(cx, |app, cx| {
                                                            app.retry_task_interactive(
                                                                tid, window, cx,
                                                            );
                                                        });
                                                    }),
                                                )
                                            },
                                        )
                                        .when(show_admin, |b| {
                                            b.child(
                                                Button::new(SharedString::from(format!(
                                                    "q-admin-{tid}"
                                                )))
                                                .primary()
                                                .xsmall()
                                                .icon(IconName::ShieldCheck)
                                                .label(if is_tech_mismatch {
                                                    "Clean Upgrade (Admin)"
                                                } else {
                                                    "Retry as Admin"
                                                })
                                                .tooltip("Retry operation with one-shot UAC elevation")
                                                .on_click(move |_, window, cx| {
                                                    v_admin.update(cx, |app, cx| {
                                                        app.retry_task_as_admin(tid, window, cx);
                                                    });
                                                }),
                                            )
                                        })
                                    },
                                )
                                .when(can_open_detail, |this| {
                                    let v_det = view.clone();
                                    let slug = task.app_slug.clone();
                                    let pkg = task.package_id.clone();
                                    this.child(
                                        Button::new(SharedString::from(format!("q-det-{tid}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Info)
                                            .tooltip("Open App Detail page")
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
                                .when(has_logs, |this| {
                                    let v_log_focus = view.clone();
                                    let focused = state.terminal_task_filter == Some(tid);
                                    this.child(
                                        Button::new(SharedString::from(format!(
                                            "q-logfocus-{tid}"
                                        )))
                                        .when(focused, |b| b.primary())
                                        .when(!focused, |b| b.ghost())
                                        .xsmall()
                                        .icon(IconName::Terminal)
                                        .tooltip("Show only this task's output in the sticky terminal drawer")
                                        .on_click(move |_, _, cx| {
                                            v_log_focus.update(cx, |app, cx| {
                                                app.state.terminal_drawer_open = true;
                                                app.state.terminal_task_filter = if focused {
                                                    None
                                                } else {
                                                    Some(tid)
                                                };
                                                app.state.terminal_active_only = false;
                                                app.state.terminal_auto_scroll = true;
                                                app.terminal_paused_base_lines.set(None);
                                                app.terminal_last_set_y.set(None);
                                                cx.notify();
                                            });
                                        }),
                                    )
                                })
                                .when(!task.status.is_active() && has_logs, |this| {
                                    let v_clr = view.clone();
                                    this.child(
                                        Button::new(SharedString::from(format!("q-clrlog-{tid}")))
                                            .outline()
                                            .xsmall()
                                            .label("Clear Log")
                                            .tooltip("Clear captured terminal lines for this queue item")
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
                                        Button::new(SharedString::from(format!("q-rm-{tid}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .tooltip("Remove this entry from Activity Queue")
                                            .on_click(move |_, _, cx| {
                                                v_rm.update(cx, |app, cx| {
                                                    app.remove_queue_task(tid, cx);
                                                });
                                            }),
                                    )
                                }),
                        ),
                )
                .when(task.status.is_active() || task.progress > 0.5, |this| {
                    this.child(
                        Progress::new(SharedString::from(format!("q-prog-{}", task.id)))
                            .loading(task.status.is_active() && task.progress <= 0.5)
                            .value(task.progress),
                    )
                })
                .when_some(task.error.as_ref(), |this, err| {
                    let is_choco_conflict = altair_pm::is_chocolatey_winget_conflict(
                        Some(err.as_str()),
                        &task.package_id,
                    );
                    let is_tech_mismatch = altair_pm::is_clean_upgrade_error(
                        Some(err.as_str()),
                        &task.package_id,
                    );
                    let (summary, has_more) = summarize_queue_error(err);
                    let expanded = state.expanded_queue_errors.contains(&tid);
                    let v_err_toggle = view.clone();
                    this.child(
                        v_flex()
                            .gap_1()
                            .px_3()
                            .py_2()
                            .rounded(px(8.0))
                            .bg(cx.theme().danger.opacity(0.08))
                            .border_1()
                            .border_color(cx.theme().danger.opacity(0.28))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_start()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(cx.theme().danger)
                                            .child(if expanded {
                                                err.clone()
                                            } else {
                                                summary
                                            }),
                                    )
                                    .when(has_more, |row| {
                                        row.child(
                                            Button::new(SharedString::from(format!(
                                                "q-err-more-{tid}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .label(if expanded {
                                                "Hide Details"
                                            } else {
                                                "Full Error"
                                            })
                                            .on_click(move |_, _, cx| {
                                                v_err_toggle.update(cx, |app, cx| {
                                                    if !app
                                                        .state
                                                        .expanded_queue_errors
                                                        .remove(&tid)
                                                    {
                                                        app.state
                                                            .expanded_queue_errors
                                                            .insert(tid);
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                        )
                                    }),
                            )
                            .when(is_choco_conflict, |b| {
                                b.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Chocolatey.Chocolatey disables WinGet in-place upgrades (0x8A150114). Click 'Upgrade via Choco' to update safely using Chocolatey itself, or 'Ignore in WinGet' to mute this WinGet prompt."),
                                )
                            })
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
}

fn format_task_elapsed(task: &QueueTask) -> String {
    let end = if task.status.is_active() {
        Utc::now()
    } else {
        task.finished_at.unwrap_or(task.created_at)
    };
    format_elapsed_seconds(
        end.signed_duration_since(task.created_at)
            .num_seconds()
            .max(0),
    )
}

fn format_elapsed_seconds(total_secs: i64) -> String {
    let s = total_secs.max(0);
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    }
}

#[cfg(test)]
mod tests {
    use super::{collect_filtered_queue_lines, format_elapsed_seconds, summarize_queue_error};
    use altair_core::{PackageSourceKind, QueueTask, QueueTaskKind, QueueTaskStatus};
    use chrono::Utc;

    #[test]
    fn elapsed_seconds_formats_compactly() {
        assert_eq!(format_elapsed_seconds(-3), "0s");
        assert_eq!(format_elapsed_seconds(9), "9s");
        assert_eq!(format_elapsed_seconds(84), "1m 24s");
        assert_eq!(format_elapsed_seconds(3905), "1h 05m");
    }

    #[test]
    fn terminal_orders_completed_tasks_above_newly_active_task() {
        let completed = QueueTask {
            id: 1,
            app_slug: None,
            app_name: "FirstApp".into(),
            package_id: "First.App".into(),
            source: PackageSourceKind::Winget,
            kind: QueueTaskKind::Update,
            status: QueueTaskStatus::Completed,
            cancelling: false,
            progress: 100.0,
            speed_mbps: None,
            logs: vec!["first done".into()],
            error: None,
            previous_version: None,
            created_at: Utc::now(),
            finished_at: Some(Utc::now()),
        };
        let active = QueueTask {
            id: 2,
            app_slug: None,
            app_name: "SecondApp".into(),
            package_id: "Second.App".into(),
            source: PackageSourceKind::Winget,
            kind: QueueTaskKind::Update,
            status: QueueTaskStatus::Installing,
            cancelling: false,
            progress: 40.0,
            speed_mbps: None,
            logs: vec!["second active".into()],
            error: None,
            previous_version: None,
            created_at: Utc::now(),
            finished_at: None,
        };
        let queue = vec![active, completed];
        let lines = collect_filtered_queue_lines(&queue, None, false);
        let first_idx = lines.iter().position(|l| l.contains("FirstApp")).unwrap();
        let second_idx = lines.iter().position(|l| l.contains("SecondApp")).unwrap();
        assert!(first_idx < second_idx);

        let active_only = collect_filtered_queue_lines(&queue, None, true);
        assert!(active_only.iter().any(|l| l.contains("SecondApp")));
        assert!(!active_only.iter().any(|l| l.contains("FirstApp")));
    }

    #[test]
    fn summarize_queue_error_handles_multiline_and_long_messages() {
        let (short, more) = summarize_queue_error("Exit code 1603");
        assert_eq!(short, "Exit code 1603");
        assert!(!more);

        let (multi, has_more) = summarize_queue_error("Line 1 failure\nLine 2 stack detail");
        assert_eq!(multi, "Line 1 failure");
        assert!(has_more);
    }
}
