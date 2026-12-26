use crate::app::AltairApp;
use crate::components::{
    badge_pill, format_task_status_label, hover_card_div, installed_app_icon_with_cache,
};
use crate::state::AltairState;
use altair_core::{CardDensity, PackageSourceKind, QueueTask, QueueTaskKind, QueueTaskStatus};
use chrono::Utc;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn summarize_queue_error(err: &str) -> (String, bool) {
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

pub(super) fn render_queue_group(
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

pub(super) fn render_queue_task_card(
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

    let card_py = match (state.settings.card_density, is_compact_done) {
        (CardDensity::Compact, _) => px(7.0),
        (CardDensity::Comfortable, true) => px(10.0),
        (CardDensity::Comfortable, false) => px(14.0),
        (CardDensity::Spacious, true) => px(12.0),
        (CardDensity::Spacious, false) => px(18.0),
    };
    hover_card_div(SharedString::from(format!("q-row-{tid}")), cx)
        .px_4()
        .py(card_py)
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

pub(super) fn format_elapsed_seconds(total_secs: i64) -> String {
    let s = total_secs.max(0);
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    }
}
