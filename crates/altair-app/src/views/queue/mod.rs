use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, badge_pill, filter_chip_with_hint, pluralize,
    segmented_bar,
};
use crate::state::{QueueFilter, Screen};
use crate::toasts::ToastLevel;
use altair_core::{QueueTask, QueueTaskStatus};
use gpui_kit::assets::IconName;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;

mod cards;
mod terminal;
use cards::render_queue_group;
#[cfg(test)]
use cards::{extract_log_highlights, format_elapsed_seconds, summarize_queue_error};
#[cfg(test)]
use terminal::collect_filtered_queue_lines;
use terminal::{
    ConsoleFilterOptions, build_queue_terminal_display_lines, build_queue_terminal_full_logs,
    render_terminal_line,
};

const MIN_CONSOLE_HEIGHT: f32 = 140.0;
const MAX_CONSOLE_HEIGHT: f32 = 560.0;

/// Screen 6: Activity Queue & Docked, Resizable, Task-Scoped Live Console.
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
    let v_cancel_all = view.clone();
    let v_admin_all = view.clone();
    let v_retry_all = view.clone();
    let v_diag = view.clone();

    let total_tasks = state.queue.len();
    let running_n = state
        .queue
        .iter()
        .filter(|t| {
            matches!(
                t.status,
                QueueTaskStatus::Downloading | QueueTaskStatus::Installing
            )
        })
        .count();
    let queued_n = state
        .queue
        .iter()
        .filter(|t| t.status == QueueTaskStatus::Queued)
        .count();
    let active_count = running_n + queued_n;
    let done_n = state
        .queue
        .iter()
        .filter(|t| t.status == QueueTaskStatus::Completed)
        .count();
    let failed_count = state.failed_tasks().len();
    let stopped_n = state
        .queue
        .iter()
        .filter(|t| {
            matches!(
                t.status,
                QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
            )
        })
        .count();
    let has_finished = state.queue.iter().any(|t| !t.status.is_active());
    let can_elevate = !altair_pm::is_running_elevated();

    // Compute 1-based queue position for queued items (oldest queued task = #1).
    let mut queue_positions: HashMap<u64, usize> = HashMap::new();
    let mut queued_ids: Vec<&QueueTask> = state
        .queue
        .iter()
        .filter(|t| t.status == QueueTaskStatus::Queued)
        .collect();
    queued_ids.sort_by_key(|t| t.id);
    for (idx, task) in queued_ids.iter().enumerate() {
        queue_positions.insert(task.id, idx + 1);
    }

    // Combined task pool so selecting an "Earlier Today" history row also scopes the console.
    let console_pool: Vec<QueueTask> = if state.terminal_drawer_open {
        let mut pool = Vec::with_capacity(state.queue.len() + state.queue_history.len());
        pool.extend(state.queue.iter().cloned());
        if let Some(target_id) = state.terminal_task_filter
            && state.terminal_scope_selected
            && !state.queue.iter().any(|t| t.id == target_id)
            && let Some(hist) = state.queue_history.iter().find(|h| h.id == target_id)
        {
            pool.push(hist.clone());
        }
        pool
    } else {
        Vec::new()
    };

    let active_task_filter = state
        .terminal_scope_selected
        .then_some(state.terminal_task_filter)
        .flatten();
    let console_opts = ConsoleFilterOptions {
        task_filter: active_task_filter,
        active_only: state.terminal_active_only,
        errors_only: state.terminal_errors_only,
        search_query: &state.terminal_search_text,
    };

    let (terminal_lines, terminal_total_lines, terminal_char_len) = if state.terminal_drawer_open {
        build_queue_terminal_display_lines(&console_pool, &console_opts, 300)
    } else {
        (Vec::new(), 0, 0)
    };

    let filtered_tasks: Vec<_> = state
        .queue
        .iter()
        .filter(|t| match state.queue_filter {
            QueueFilter::All => true,
            QueueFilter::Active => t.status.is_active(),
            QueueFilter::Completed => t.status == QueueTaskStatus::Completed,
            QueueFilter::Failed => {
                matches!(
                    t.status,
                    QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
                )
            }
        })
        .collect();

    // Header — essential actions directly visible and state-aware (never hidden in a menu).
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
                                    div()
                                        .text_xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(state.t("queue-title")),
                                )
                                .when(active_count > 0 || failed_count > 0, |row| {
                                    let (badge_n, badge_c) = if failed_count > 0 {
                                        (failed_count, cx.theme().danger)
                                    } else {
                                        (active_count, cx.theme().primary)
                                    };
                                    row.child(badge_pill(
                                        &badge_n.to_string(),
                                        badge_c,
                                        badge_c.opacity(0.18),
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(if total_tasks == 0 {
                                    state.t("queue-subtitle")
                                } else if state.queue_paused && active_count > 0 {
                                    state.t("queue-subtitle-paused")
                                } else {
                                    state.t("queue-subtitle-tip")
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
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
                        // Active queue controls: Pause Queue + Cancel All (visible while tasks are running/queued).
                        .when(active_count > 0, |this| {
                            let is_paused = state.queue_paused;
                            this.child(
                                Button::new("queue-pause-resume")
                                    .when(is_paused, |b| b.primary())
                                    .when(!is_paused, |b| b.outline())
                                    .small()
                                    .icon(if is_paused {
                                        IconName::Play
                                    } else {
                                        IconName::Pause
                                    })
                                    .label(if is_paused {
                                        "Resume Queue"
                                    } else {
                                        "Pause Queue"
                                    })
                                    .tooltip("Pause or resume dispatching queued package tasks")
                                    .on_click(move |_, _, cx| {
                                        v_pause.update(cx, |app, cx| {
                                            app.set_queue_paused(!is_paused, cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("queue-cancel-all")
                                    .danger()
                                    .outline()
                                    .small()
                                    .icon(IconName::X)
                                    .label(format!("Cancel All ({active_count})"))
                                    .tooltip("Cancel all queued and running operations")
                                    .on_click(move |_, _, cx| {
                                        v_cancel_all.update(cx, |app, cx| {
                                            app.cancel_all_active_tasks(cx);
                                        });
                                    }),
                            )
                        })
                        // Failed task retry action (primary contextual CTA when failures exist).
                        .when(failed_count > 0 && can_elevate, |this| {
                            let v_a = v_admin_all.clone();
                            let v_n = v_retry_all.clone();
                            this.child(
                                h_flex()
                                    .items_center()
                                    .gap(px(1.0))
                                    .child(
                                        Button::new("queue-retry-admin-all")
                                            .primary()
                                            .small()
                                            .icon(IconName::ShieldCheck)
                                            .label(format!("Retry Admin ({failed_count})"))
                                            .tooltip("Retry all failed tasks under one UAC prompt")
                                            .on_click(move |_, window, cx| {
                                                v_a.update(cx, |app, cx| {
                                                    app.retry_all_failed_as_admin(window, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("queue-retry-menu")
                                            .primary()
                                            .small()
                                            .icon(IconName::ChevronDown)
                                            .dropdown_menu(move |menu, _, _| {
                                                let vn = v_n.clone();
                                                menu.item(
                                                    PopupMenuItem::new(format!(
                                                        "Retry Normal ({failed_count})"
                                                    ))
                                                    .icon(IconName::RotateCcw)
                                                    .on_click(move |_, window, cx| {
                                                        vn.update(cx, |app, cx| {
                                                            app.retry_all_failed(window, cx);
                                                        });
                                                    }),
                                                )
                                            }),
                                    ),
                            )
                        })
                        .when(failed_count > 0 && !can_elevate, |this| {
                            let v_n = v_retry_all.clone();
                            this.child(
                                Button::new("queue-retry-all")
                                    .primary()
                                    .small()
                                    .icon(IconName::RotateCcw)
                                    .label(format!("Retry Failed ({failed_count})"))
                                    .on_click(move |_, window, cx| {
                                        v_n.update(cx, |app, cx| {
                                            app.retry_all_failed(window, cx);
                                        });
                                    }),
                            )
                        })
                        // Promote Clear Completed directly to top header when finished items exist.
                        .when(has_finished, |this| {
                            this.child(
                                Button::new("queue-clear-completed")
                                    .outline()
                                    .small()
                                    .icon(IconName::Trash)
                                    .label(state.t("queue-clear-completed"))
                                    .tooltip("Remove finished, failed, and cancelled items from this session")
                                    .on_click(move |_, _, cx| {
                                        v_clear.update(cx, |app, cx| {
                                            app.state.queue.retain(|t| t.status.is_active());
                                            if let Some(tid) = app.state.terminal_task_filter
                                                && !app.state.queue.iter().any(|t| t.id == tid)
                                                && !app
                                                    .state
                                                    .queue_history
                                                    .iter()
                                                    .any(|h| h.id == tid)
                                            {
                                                app.state.terminal_task_filter = None;
                                                app.state.terminal_scope_selected = false;
                                            }
                                            cx.notify();
                                        });
                                    }),
                            )
                        })
                        // Copy Diagnostics always visible — essential support action.
                        .child(
                            Button::new("queue-copy-diagnostics")
                                .outline()
                                .small()
                                .icon(IconName::Copy)
                                .label(state.t("queue-copy-diag"))
                                .tooltip("Copy redacted system and queue diagnostic summary")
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
                        // Demoted secondary Console toggle with subtle active indicator dot (persisted!).
                        .child({
                            let open = state.terminal_drawer_open;
                            div()
                                .id("queue-toggle-logs-wrap")
                                .rounded(px(7.0))
                                .when(open, |d| {
                                    d.border_1().border_color(cx.theme().primary.opacity(0.55))
                                })
                                .child(
                                    Button::new("queue-toggle-logs")
                                        .outline()
                                        .small()
                                        .icon(IconName::Terminal)
                                        .label(if open {
                                            format!("● {}", state.t("queue-console-toggle"))
                                        } else {
                                            state.t("queue-console-toggle")
                                        })
                                        .tooltip(if open {
                                            "Hide Live Console drawer (preference saved)"
                                        } else {
                                            "Show Live Console drawer (preference saved)"
                                        })
                                        .on_click(move |_, _, cx| {
                                            v_drawer.update(cx, |app, cx| {
                                                let next = !app.state.terminal_drawer_open;
                                                app.state.terminal_drawer_open = next;
                                                app.state.settings.always_show_queue_terminal = next;
                                                app.state.save_settings();
                                                cx.notify();
                                            });
                                        }),
                                )
                        }),
                ),
        )
        // Compact deduplicated summary strip: segmented bar + single source of truth filter pills.
        .when(!state.queue.is_empty(), |this| {
            let v_all = view.clone();
            let v_act = view.clone();
            let v_done = view.clone();
            let v_fail = view.clone();
            let q_filt = state.queue_filter;
            this.child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .rounded(px(12.0))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(if stopped_n > 0 {
                        cx.theme().danger.opacity(0.42)
                    } else {
                        cx.theme().border
                    })
                    .px_4()
                    .py_2p5()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w(px(220.0))
                            .items_center()
                            .gap_3()
                            .child(
                                Icon::new(if state.queue_paused && active_count > 0 {
                                    IconName::Pause
                                } else if running_n > 0 {
                                    IconName::Download
                                } else if stopped_n > 0 {
                                    IconName::TriangleAlert
                                } else {
                                    IconName::CircleCheck
                                })
                                .small()
                                .text_color(if state.queue_paused && active_count > 0 {
                                    cx.theme().warning
                                } else if running_n > 0 {
                                    cx.theme().primary
                                } else if stopped_n > 0 {
                                    cx.theme().danger
                                } else {
                                    cx.theme().success
                                }),
                            )
                            .child(
                                div().flex_1().min_w(px(140.0)).child(segmented_bar(
                                    &[
                                        (running_n as f32, cx.theme().primary),
                                        (queued_n as f32, cx.theme().accent),
                                        (done_n as f32, cx.theme().success),
                                        (stopped_n as f32, cx.theme().danger),
                                    ],
                                    6.0,
                                    cx,
                                )),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .flex_wrap()
                            .child(filter_chip_with_hint(
                                "qf-all",
                                &format!("All ({total_tasks})"),
                                q_filt == QueueFilter::All,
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
                                q_filt == QueueFilter::Active,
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
                                "qf-completed",
                                &format!("Completed ({done_n})"),
                                q_filt == QueueFilter::Completed,
                                None,
                                None,
                                cx,
                                move |_, cx| {
                                    v_done.update(cx, |app, cx| {
                                        app.state.queue_filter = QueueFilter::Completed;
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(filter_chip_with_hint(
                                "qf-failed",
                                &format!("Failed ({stopped_n})"),
                                q_filt == QueueFilter::Failed,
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
                    ),
            )
        });

    let reduced_motion = state.effective_reduced_motion();
    let history_count = state.queue_history.len();
    let history_expanded = state.queue_history_expanded;
    let v_hist_toggle = view.clone();
    let v_hist_clear = view.clone();

    let history_section = (!state.queue_history.is_empty()).then(|| {
        let hist_refs: Vec<&QueueTask> = state.queue_history.iter().collect();
        let empty_positions = HashMap::new();
        v_flex()
            .gap_2()
            .pt_2()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        Button::new("queue-history-toggle")
                            .ghost()
                            .small()
                            .icon(if history_expanded {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .label(format!(
                                "Earlier Today & Recent History ({})",
                                pluralize(history_count, "task", "tasks")
                            ))
                            .on_click(move |_, _, cx| {
                                v_hist_toggle.update(cx, |app, cx| {
                                    app.state.queue_history_expanded =
                                        !app.state.queue_history_expanded;
                                    cx.notify();
                                });
                            }),
                    )
                    .when(history_expanded, |row| {
                        row.child(
                            Button::new("queue-history-clear")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Trash)
                                .label("Clear History")
                                .tooltip("Clear saved recent activity history")
                                .on_click(move |_, _, cx| {
                                    v_hist_clear.update(cx, |app, cx| {
                                        app.state.clear_queue_history();
                                        cx.notify();
                                    });
                                }),
                        )
                    }),
            )
            .when(history_expanded, |col| {
                col.child(render_queue_group(
                    "",
                    cx.theme().muted_foreground,
                    &hist_refs,
                    &empty_positions,
                    true,
                    state,
                    can_elevate,
                    &view,
                    cx,
                ))
            })
    });

    let body = v_flex()
        .gap_4()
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
            // Skip redundant section header when only one section is populated.
            let multi_section = usize::from(!active_tasks.is_empty())
                + usize::from(!attention_tasks.is_empty())
                + usize::from(!completed_tasks.is_empty())
                > 1;

            v_flex()
                .gap_4()
                .when(!active_tasks.is_empty(), |this| {
                    this.child(render_queue_group(
                        if multi_section { "Active & Queued" } else { "" },
                        cx.theme().primary,
                        &active_tasks,
                        &queue_positions,
                        false,
                        state,
                        can_elevate,
                        &view,
                        cx,
                    ))
                })
                .when(!attention_tasks.is_empty(), |this| {
                    this.child(render_queue_group(
                        if multi_section { "Needs Attention" } else { "" },
                        cx.theme().danger,
                        &attention_tasks,
                        &queue_positions,
                        false,
                        state,
                        can_elevate,
                        &view,
                        cx,
                    ))
                })
                .when(!completed_tasks.is_empty(), |this| {
                    this.child(render_queue_group(
                        if multi_section { "Completed" } else { "" },
                        cx.theme().success,
                        &completed_tasks,
                        &queue_positions,
                        false,
                        state,
                        can_elevate,
                        &view,
                        cx,
                    ))
                })
                .into_any_element()
        } else {
            let accent = match state.queue_filter {
                QueueFilter::Active => cx.theme().primary,
                QueueFilter::Completed => cx.theme().success,
                QueueFilter::Failed => cx.theme().danger,
                QueueFilter::All => cx.theme().primary,
            };
            render_queue_group(
                "",
                accent,
                &filtered_tasks,
                &queue_positions,
                false,
                state,
                can_elevate,
                &view,
                cx,
            )
            .into_any_element()
        })
        .when_some(history_section, |col, sec| col.child(sec));

    // Docked, resizable bottom Live Console drawer.
    let console_drawer = if state.terminal_drawer_open {
        let drawer_h = state
            .settings
            .queue_terminal_height
            .clamp(MIN_CONSOLE_HEIGHT, MAX_CONSOLE_HEIGHT);
        let term_handle = app_root.queue_terminal_scroll_handle.clone();
        let cur_sig = (
            terminal_char_len,
            active_task_filter,
            state.terminal_errors_only,
            state.terminal_active_only,
        );
        let just_opened = !app_root.terminal_was_open.get();
        app_root.terminal_was_open.set(true);

        let cur_y = term_handle.offset().y.as_f32();
        let max_y = term_handle.max_offset().y.as_f32().max(0.0);
        let prev_observed_y = app_root.terminal_last_observed_y.get();
        app_root.terminal_last_observed_y.set(cur_y);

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
                let v_pause_scroll = view.clone();
                window.on_next_frame(move |_, cx| {
                    v_pause_scroll.update(cx, |app, cx| {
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

        let selected_task_name = state.terminal_task_filter.and_then(|tid| {
            state
                .queue
                .iter()
                .chain(state.queue_history.iter())
                .find(|t| t.id == tid)
                .map(|t| t.app_name.clone())
        });
        let scope_is_selected = state.terminal_scope_selected && selected_task_name.is_some();
        let auto_scroll_on = state.terminal_auto_scroll;
        let errors_only_on = state.terminal_errors_only;
        let is_dragging = state.terminal_resize_drag_start.is_some();

        let v_drag_start = view.clone();
        let v_scope_sel = view.clone();
        let v_scope_all = view.clone();
        let v_err = view.clone();
        let v_follow = view.clone();
        let v_jump = view.clone();
        let v_copy = view.clone();
        let v_clr = view.clone();
        let v_close = view.clone();
        let v_wheel = view.clone();
        let term_handle_follow = term_handle.clone();
        let term_handle_jump = term_handle.clone();
        let term_handle_wheel = term_handle.clone();

        Some(
            v_flex()
                .flex_shrink_0()
                .w_full()
                .bg(cx.theme().popover)
                // Thin top drag-resize handle
                .child(
                    div()
                        .id("queue-console-resize-handle")
                        .w_full()
                        .h(px(7.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::ResizeUpDown)
                        .bg(if is_dragging {
                            cx.theme().primary.opacity(0.18)
                        } else {
                            cx.theme().border.opacity(0.28)
                        })
                        .hover(|s| s.bg(cx.theme().primary.opacity(0.18)))
                        .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                            let y = ev.position.y.as_f32();
                            v_drag_start.update(cx, |app, cx| {
                                let cur_h = app
                                    .state
                                    .settings
                                    .queue_terminal_height
                                    .clamp(MIN_CONSOLE_HEIGHT, MAX_CONSOLE_HEIGHT);
                                app.state.terminal_resize_drag_start = Some((y, cur_h));
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .w(px(36.0))
                                .h(px(3.0))
                                .rounded_full()
                                .bg(cx.theme().muted_foreground.opacity(if is_dragging {
                                    0.8
                                } else {
                                    0.42
                                })),
                        ),
                )
                // Clean console toolbar
                .child(
                    h_flex()
                        .w_full()
                        .px_4()
                        .py_1p5()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.75))
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .items_center()
                                        .child(
                                            Icon::new(IconName::Terminal)
                                                .xsmall()
                                                .text_color(cx.theme().accent),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(if scope_is_selected {
                                                    state.t("queue-console-task-output")
                                                } else {
                                                    state.t("queue-console-title")
                                                }),
                                        ),
                                )
                                // Selected Task / All Output switch
                                .when_some(selected_task_name, |row, task_name| {
                                    row.child(
                                        h_flex()
                                            .gap(px(1.0))
                                            .p(px(2.0))
                                            .rounded(px(6.0))
                                            .bg(cx.theme().secondary)
                                            .child({
                                                let btn = Button::new("drawer-scope-selected")
                                                    .xsmall()
                                                    .label(task_name)
                                                    .on_click(move |_, _, cx| {
                                                        v_scope_sel.update(cx, |app, cx| {
                                                            app.state.terminal_scope_selected = true;
                                                            app.state.terminal_auto_scroll = true;
                                                            app.terminal_last_set_y.set(None);
                                                            cx.notify();
                                                        });
                                                    });
                                                if scope_is_selected {
                                                    btn.primary()
                                                } else {
                                                    btn.ghost()
                                                }
                                            })
                                            .child({
                                                let btn = Button::new("drawer-scope-all")
                                                    .xsmall()
                                                    .label("All Output")
                                                    .on_click(move |_, _, cx| {
                                                        v_scope_all.update(cx, |app, cx| {
                                                            app.state.terminal_scope_selected = false;
                                                            app.state.terminal_auto_scroll = true;
                                                            app.terminal_last_set_y.set(None);
                                                            cx.notify();
                                                        });
                                                    });
                                                if !scope_is_selected {
                                                    btn.primary()
                                                } else {
                                                    btn.ghost()
                                                }
                                            }),
                                    )
                                })
                                .child(
                                    div().w(px(180.0)).child(
                                        Input::new(&app_root.terminal_search_input)
                                            .small()
                                            .cleanable(true)
                                            .prefix(
                                                Icon::new(IconName::Search)
                                                    .xsmall()
                                                    .text_color(cx.theme().muted_foreground),
                                            ),
                                    ),
                                )
                                .child(filter_chip_with_hint(
                                    "drawer-errors-only",
                                    "Errors only",
                                    errors_only_on,
                                    None,
                                    Some("Show warnings, errors, exit codes, and Shortcut Guard events"),
                                    cx,
                                    move |_, cx| {
                                        v_err.update(cx, |app, cx| {
                                            app.state.terminal_errors_only =
                                                !app.state.terminal_errors_only;
                                            app.terminal_last_set_y.set(None);
                                            cx.notify();
                                        });
                                    },
                                )),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .child({
                                    let btn = Button::new("toggle-terminal-follow")
                                        .xsmall()
                                        .icon(IconName::ArrowDown)
                                        .label(if auto_scroll_on {
                                            "Follow"
                                        } else {
                                            "Follow (Off)"
                                        })
                                        .tooltip("Auto-follow live output at bottom")
                                        .on_click(move |_, window, cx| {
                                            let h = term_handle_follow.clone();
                                            v_follow.update(cx, |app, cx| {
                                                let next = !app.state.terminal_auto_scroll;
                                                app.state.terminal_auto_scroll = next;
                                                if next {
                                                    app.terminal_paused_base_lines.set(None);
                                                    let target_y =
                                                        -h.max_offset().y.as_f32().max(0.0);
                                                    h.set_offset(point(px(0.0), px(target_y)));
                                                    app.terminal_last_set_y.set(Some(target_y));
                                                    app.terminal_last_observed_y.set(target_y);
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
                                        btn.primary()
                                    } else {
                                        btn.outline()
                                    }
                                })
                                .child(
                                    Button::new("copy-logs")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::Copy)
                                        .label("Copy")
                                        .tooltip("Copy filtered console output")
                                        .on_click(move |_, _, cx| {
                                            v_copy.update(cx, |app, cx| {
                                                let mut pool = app.state.queue.clone();
                                                if let Some(tid) = app.state.terminal_task_filter
                                                    && app.state.terminal_scope_selected
                                                    && !pool.iter().any(|t| t.id == tid)
                                                    && let Some(h) = app
                                                        .state
                                                        .queue_history
                                                        .iter()
                                                        .find(|h| h.id == tid)
                                                {
                                                    pool.push(h.clone());
                                                }
                                                let opts = ConsoleFilterOptions {
                                                    task_filter: app
                                                        .state
                                                        .terminal_scope_selected
                                                        .then_some(app.state.terminal_task_filter)
                                                        .flatten(),
                                                    active_only: app.state.terminal_active_only,
                                                    errors_only: app.state.terminal_errors_only,
                                                    search_query: &app.state.terminal_search_text,
                                                };
                                                let full =
                                                    build_queue_terminal_full_logs(&pool, &opts);
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    full,
                                                ));
                                                app.push_toast(
                                                    None,
                                                    "Copied console output to clipboard",
                                                    Some(ToastLevel::Success),
                                                    cx,
                                                );
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("clear-logs")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Trash)
                                        .tooltip("Clear live console output for current session")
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
                                    Button::new("close-drawer")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::X)
                                        .tooltip("Hide Live Console (preference saved)")
                                        .on_click(move |_, _, cx| {
                                            v_close.update(cx, |app, cx| {
                                                app.state.terminal_drawer_open = false;
                                                app.state.settings.always_show_queue_terminal =
                                                    false;
                                                app.state.save_settings();
                                                app.terminal_was_open.set(false);
                                                app.terminal_paused_base_lines.set(None);
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                )
                // Log viewport + floating "Jump to bottom" chip when scrolled up
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(drawer_h))
                        .bg(cx.theme().background.opacity(0.65))
                        .child(
                            div()
                                .id("queue-terminal-scroll")
                                .size_full()
                                .overflow_y_scroll()
                                .lock_scroll_axis()
                                .track_scroll(&term_handle)
                                .px_4()
                                .py_2()
                                .pr_5()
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
                                                        app.state.terminal_auto_scroll = false;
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
                                                    let max =
                                                        h_chk.max_offset().y.as_f32().max(0.0);
                                                    if max <= 1.0 || cur <= -(max - 16.0) {
                                                        v_chk.update(cx, |app, cx| {
                                                            if !app.state.terminal_auto_scroll {
                                                                app.state.terminal_auto_scroll =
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
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(if errors_only_on {
                                                        "No warnings or errors matching current view."
                                                    } else if !state
                                                        .terminal_search_text
                                                        .trim()
                                                        .is_empty()
                                                    {
                                                        "No log lines match your search."
                                                    } else {
                                                        "No command output recorded yet."
                                                    }),
                                            )
                                        })
                                        .when(!terminal_lines.is_empty(), |this| {
                                            this.children(
                                                terminal_lines
                                                    .into_iter()
                                                    .map(|line| render_terminal_line(&line, cx)),
                                            )
                                        }),
                                ),
                        )
                        .vertical_scrollbar(&term_handle)
                        .when(!auto_scroll_on && terminal_total_lines > 0, |wrap| {
                            wrap.child(
                                div()
                                    .absolute()
                                    .right_4()
                                    .bottom_3()
                                    .child(
                                        Button::new("drawer-jump-bottom-chip")
                                            .primary()
                                            .xsmall()
                                            .icon(IconName::ArrowDown)
                                            .label(if unseen_new_lines > 0 {
                                                format!("Jump to bottom (+{unseen_new_lines})")
                                            } else {
                                                "Jump to bottom".to_string()
                                            })
                                            .on_click(move |_, window, cx| {
                                                let h = term_handle_jump.clone();
                                                v_jump.update(cx, |app, cx| {
                                                    app.state.terminal_auto_scroll = true;
                                                    app.terminal_paused_base_lines.set(None);
                                                    let target_y =
                                                        -h.max_offset().y.as_f32().max(0.0);
                                                    h.set_offset(point(px(0.0), px(target_y)));
                                                    app.terminal_last_set_y.set(Some(target_y));
                                                    app.terminal_last_observed_y.set(target_y);
                                                    window.refresh();
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            )
                        }),
                ),
        )
    } else {
        app_root.terminal_was_open.set(false);
        app_root.terminal_paused_base_lines.set(None);
        None
    };

    let list_scroll_handle = app_root.queue_list_scroll_handle.clone();

    let v_drag_move = view.clone();
    let v_drag_up = view.clone();
    let v_drag_up_out = view;

    v_flex()
        .id("queue-root")
        .size_full()
        .min_h_0()
        .gap_0()
        .when(state.terminal_resize_drag_start.is_some(), |root| {
            root.cursor(CursorStyle::ResizeUpDown)
                .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                    let cur_y = ev.position.y.as_f32();
                    v_drag_move.update(cx, |app, cx| {
                        if let Some((start_y, start_h)) = app.state.terminal_resize_drag_start {
                            let delta = start_y - cur_y;
                            app.state.settings.queue_terminal_height =
                                (start_h + delta).clamp(MIN_CONSOLE_HEIGHT, MAX_CONSOLE_HEIGHT);
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    v_drag_up.update(cx, |app, cx| {
                        if app.state.terminal_resize_drag_start.take().is_some() {
                            app.state.save_settings();
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    v_drag_up_out.update(cx, |app, cx| {
                        if app.state.terminal_resize_drag_start.take().is_some() {
                            app.state.save_settings();
                            cx.notify();
                        }
                    });
                })
        })
        // Pinned header
        .child(
            div()
                .flex_shrink_0()
                .w_full()
                .pb_3()
                .border_b_1()
                .border_color(cx.theme().border.opacity(0.65))
                .child(header),
        )
        // Expandable task list — sits flush against docked console (zero dead void!)
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(
                    div()
                        .id("scroll-queue")
                        .size_full()
                        .overflow_y_scroll()
                        .lock_scroll_axis()
                        .track_scroll(&list_scroll_handle)
                        .pt_4()
                        .pb_4()
                        .pr_3()
                        .child(body),
                )
                .vertical_scrollbar(&list_scroll_handle),
        )
        // Docked bottom Live Console drawer
        .when_some(console_drawer, |root, drawer| root.child(drawer))
}

#[cfg(test)]
mod tests {
    use super::{
        collect_filtered_queue_lines, extract_log_highlights, format_elapsed_seconds,
        summarize_queue_error,
    };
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
    fn extracts_admin_and_shortcut_guard_highlights_from_logs() {
        let task = QueueTask {
            id: 42,
            app_slug: None,
            app_name: "Free Download Manager".into(),
            package_id: "SoftDeluxe.FreeDownloadManager".into(),
            source: PackageSourceKind::Winget,
            kind: QueueTaskKind::Update,
            status: QueueTaskStatus::Completed,
            cancelling: false,
            progress: 100.0,
            speed_mbps: None,
            previous_version: Some("6.37".into()),
            target_version: Some("6.38".into()),
            logs: vec![
                "[21:25:01] [admin] Running with Administrator privileges...".into(),
                "[21:25:10] [shortcut-guard] Suppressed shortcut: C:\\Users\\Me\\Desktop\\FDM.lnk"
                    .into(),
            ],
            error: None,
            created_at: Utc::now(),
            finished_at: Some(Utc::now()),
        };
        let (ran_admin, shortcuts) = extract_log_highlights(&task);
        assert!(ran_admin);
        assert_eq!(shortcuts.len(), 1);
        assert!(shortcuts[0].contains("FDM.lnk"));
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
            previous_version: None,
            target_version: None,
            logs: vec!["first done".into()],
            error: None,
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
            previous_version: None,
            target_version: None,
            logs: vec!["second active".into()],
            error: None,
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

        let long_line = "a".repeat(200);
        let (trunc, has_more) = summarize_queue_error(&long_line);
        assert!(has_more);
        assert!(trunc.ends_with("..."));
    }
}
