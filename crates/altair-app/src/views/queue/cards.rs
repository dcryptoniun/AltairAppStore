use crate::app::AltairApp;
use crate::components::{
    badge_pill, format_task_status_label, installed_app_icon_with_cache, overflow_menu_button,
    pluralize, table_col_header, table_data_row, table_header_row, table_shell,
};
use crate::state::AltairState;
use altair_core::{CardDensity, PackageSourceKind, QueueTask, QueueTaskKind, QueueTaskStatus};
use chrono::{DateTime, Utc};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const Q_COL_OP: f32 = 176.0;
const Q_COL_STATUS: f32 = 216.0;
const Q_COL_ACTION: f32 = 196.0;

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

/// Extracts high-signal metadata already captured inside a task's raw console logs
/// (elevation status and suppressed shortcuts from Shortcut Guard).
pub(super) fn extract_log_highlights(task: &QueueTask) -> (bool, Vec<String>) {
    let mut ran_admin = false;
    let mut suppressed_shortcuts: Vec<String> = Vec::new();
    for line in &task.logs {
        let lower = line.to_ascii_lowercase();
        if !ran_admin
            && (lower.contains("[admin]")
                || lower.contains("administrator privileges")
                || lower.contains("elevated batch"))
        {
            ran_admin = true;
        }
        if let Some(pos) = lower.find("suppressed shortcut:") {
            let after = line[pos + "suppressed shortcut:".len()..].trim();
            if !after.is_empty() && !suppressed_shortcuts.iter().any(|s| s == after) {
                suppressed_shortcuts.push(after.to_string());
            }
        }
    }
    (ran_admin, suppressed_shortcuts)
}

fn format_version_tag(ver: &str) -> String {
    let trimmed = ver.trim();
    if trimmed.starts_with('v') || trimmed.starts_with('V') {
        trimmed.to_string()
    } else {
        format!("v{trimmed}")
    }
}

fn format_relative_finished(ts: DateTime<Utc>) -> String {
    let secs = Utc::now().signed_duration_since(ts).num_seconds().max(0);
    if secs < 45 {
        "just now".to_string()
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3600)
    } else {
        let days = secs / 86_400;
        if days == 1 {
            "yesterday".to_string()
        } else {
            format!("{days}d ago")
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_queue_group(
    title: &str,
    accent: Hsla,
    tasks: &[&QueueTask],
    queue_positions: &std::collections::HashMap<u64, usize>,
    is_history: bool,
    state: &AltairState,
    can_elevate: bool,
    view: &Entity<AltairApp>,
    cx: &App,
) -> Div {
    v_flex()
        .gap_2()
        .when(!title.is_empty(), |col| {
            col.child(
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
        })
        .child(
            table_shell(cx)
                .child(
                    table_header_row(cx)
                        .child(table_col_header("App & Package ID", None, false))
                        .child(table_col_header("Operation", Some(Q_COL_OP), false))
                        .child(table_col_header("Status", Some(Q_COL_STATUS), false))
                        .child(table_col_header("Action", Some(Q_COL_ACTION), true)),
                )
                .children(tasks.iter().enumerate().map(|(row_idx, task)| {
                    render_queue_task_row(
                        task,
                        row_idx % 2 == 1,
                        queue_positions.get(&task.id).copied(),
                        is_history,
                        state,
                        can_elevate,
                        view,
                        cx,
                    )
                })),
        )
}

#[allow(clippy::too_many_arguments)]
fn build_queue_task_menu(
    menu: PopupMenu,
    tid: u64,
    app_slug: Option<String>,
    package_id: String,
    is_active: bool,
    is_queued: bool,
    is_failed: bool,
    is_history: bool,
    is_choco_conflict: bool,
    is_uninstall_failed: bool,
    show_admin: bool,
    rollback_ver: Option<String>,
    fallback_src: Option<PackageSourceKind>,
    can_open_detail: bool,
    has_logs: bool,
    log_focused: bool,
    view: &Entity<AltairApp>,
) -> PopupMenu {
    let mut menu = menu.min_w(px(210.0));

    if is_queued {
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new("Move to Top")
                .icon(IconName::ArrowUp)
                .on_click(move |_, _, cx| {
                    v.update(cx, |app, cx| app.move_queue_task_to_top(tid, cx));
                }),
        );
    }

    if !is_history && is_failed && !is_choco_conflict {
        if show_admin {
            let v = view.clone();
            menu = menu.item(
                PopupMenuItem::new("Retry (Normal)")
                    .icon(IconName::RotateCcw)
                    .on_click(move |_, window, cx| {
                        v.update(cx, |app, cx| app.retry_task(tid, window, cx));
                    }),
            );
        }
        if let Some(alt_src) = fallback_src {
            let v = view.clone();
            menu = menu.item(
                PopupMenuItem::new(format!("Try {alt_src}"))
                    .icon(IconName::RefreshCw)
                    .on_click(move |_, window, cx| {
                        v.update(cx, |app, cx| {
                            app.retry_task_with_fallback_source(tid, window, cx);
                        });
                    }),
            );
        }
        if is_uninstall_failed {
            let v = view.clone();
            menu = menu.item(
                PopupMenuItem::new("Retry Interactively")
                    .icon(IconName::TriangleAlert)
                    .on_click(move |_, window, cx| {
                        v.update(cx, |app, cx| app.retry_task_interactive(tid, window, cx));
                    }),
            );
        }
    }

    if !is_history && is_choco_conflict {
        let v = view.clone();
        let pid = package_id.clone();
        menu = menu.item(
            PopupMenuItem::new("Ignore in WinGet")
                .icon(IconName::EyeOff)
                .on_click(move |_, _, cx| {
                    let p = pid.clone();
                    v.update(cx, |app, cx| {
                        app.ignore_package(&p, cx);
                        app.remove_queue_task(tid, cx);
                    });
                }),
        );
    }

    if !is_history && let Some(prev_v) = rollback_ver {
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new(format!("Rollback to {prev_v}"))
                .icon(IconName::RotateCcw)
                .on_click(move |_, window, cx| {
                    v.update(cx, |app, cx| app.rollback_task(tid, window, cx));
                }),
        );
    }

    if has_logs {
        let v = view.clone();
        menu = menu.item(
            PopupMenuItem::new(if log_focused {
                "Show All Console Output"
            } else {
                "View Task Output"
            })
            .icon(IconName::Terminal)
            .on_click(move |_, _, cx| {
                v.update(cx, |app, cx| {
                    app.state.terminal_drawer_open = true;
                    app.state.settings.always_show_queue_terminal = true;
                    app.state.save_settings();
                    if log_focused {
                        app.state.terminal_scope_selected = false;
                    } else {
                        app.state.terminal_task_filter = Some(tid);
                        app.state.terminal_scope_selected = true;
                    }
                    app.state.terminal_active_only = false;
                    app.state.terminal_auto_scroll = true;
                    app.terminal_paused_base_lines.set(None);
                    app.terminal_last_set_y.set(None);
                    cx.notify();
                });
            }),
        );
        if !is_active && !is_history {
            let v = view.clone();
            menu = menu.item(
                PopupMenuItem::new("Clear Task Log")
                    .icon(IconName::Trash)
                    .on_click(move |_, _, cx| {
                        v.update(cx, |app, cx| app.clear_task_logs(tid, cx));
                    }),
            );
        }
    }

    if can_open_detail {
        let v = view.clone();
        let s = app_slug;
        let p = package_id;
        menu = menu.item(
            PopupMenuItem::new("App Details")
                .icon(IconName::Info)
                .on_click(move |_, _, cx| {
                    let sl = s.clone();
                    let pk = p.clone();
                    v.update(cx, |app, cx| {
                        app.open_queue_task_detail(sl.as_deref(), &pk, cx);
                    });
                }),
        );
    }

    if !is_active && !is_history {
        let v = view.clone();
        menu = menu.separator().item(
            PopupMenuItem::new("Remove from Queue")
                .icon(IconName::X)
                .on_click(move |_, _, cx| {
                    v.update(cx, |app, cx| app.remove_queue_task(tid, cx));
                }),
        );
    }

    menu
}

#[allow(clippy::too_many_arguments)]
fn render_queue_task_row(
    task: &QueueTask,
    is_odd: bool,
    queue_pos: Option<usize>,
    is_history: bool,
    state: &AltairState,
    can_elevate: bool,
    view: &Entity<AltairApp>,
    cx: &App,
) -> impl IntoElement {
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
    let finished_ago = task
        .finished_at
        .filter(|_| !task.status.is_active())
        .map(format_relative_finished);
    let installed_match = state.find_installed_by_package_id(&task.package_id);
    let icon_path = task
        .app_slug
        .as_deref()
        .or_else(|| installed_match.and_then(|i| i.catalog_slug.as_deref()))
        .and_then(|slug| state.icon_paths.get(slug))
        .map(|p| p.as_path());
    let launch_loc = installed_match.and_then(|i| i.install_location.clone());
    let tid = task.id;
    let is_active = task.status.is_active();
    let is_queued = task.status == QueueTaskStatus::Queued;
    let is_running = matches!(
        task.status,
        QueueTaskStatus::Downloading | QueueTaskStatus::Installing
    );
    let is_failed = task.status == QueueTaskStatus::Failed;
    let is_selected = state.terminal_task_filter == Some(tid);
    let log_focused = is_selected && state.terminal_scope_selected;
    let can_launch =
        task.status == QueueTaskStatus::Completed && task.kind != QueueTaskKind::Uninstall;
    let can_open_detail =
        task.kind != QueueTaskKind::Uninstall || task.status != QueueTaskStatus::Completed;
    let has_logs = !task.logs.is_empty();
    let (ran_admin, suppressed_shortcuts) = extract_log_highlights(task);
    let is_choco_conflict =
        altair_pm::is_chocolatey_winget_conflict(task.error.as_deref(), &task.package_id);
    let is_tech_mismatch =
        altair_pm::is_clean_upgrade_error(task.error.as_deref(), &task.package_id);
    let show_admin = !is_history
        && can_elevate
        && is_failed
        && matches!(
            task.source,
            PackageSourceKind::Winget | PackageSourceKind::Chocolatey
        );
    let fallback_src = (!is_history
        && is_failed
        && matches!(
            task.kind,
            QueueTaskKind::Install | QueueTaskKind::Update | QueueTaskKind::Adopt
        ))
    .then(|| {
        task.app_slug
            .as_deref()
            .and_then(|slug| state.curated_apps.iter().find(|a| a.slug == slug))
            .and_then(|cat_app| state.fallback_install_source_for_app(cat_app, task.source))
            .map(|(src, _)| src)
    })
    .flatten();
    let rollback_ver = (task.status == QueueTaskStatus::Completed
        && task.kind == QueueTaskKind::Update)
        .then(|| task.previous_version.clone())
        .flatten();
    let is_uninstall_failed = is_failed && task.kind == QueueTaskKind::Uninstall;

    // Version delta badge text (e.g. `v6.37 → v6.38`) for Update tasks.
    let version_delta = match (
        task.previous_version.as_deref(),
        task.target_version.as_deref(),
    ) {
        (Some(from), Some(to)) if !from.is_empty() && !to.is_empty() => Some(format!(
            "{} → {}",
            format_version_tag(from),
            format_version_tag(to)
        )),
        (Some(from), None) if task.kind == QueueTaskKind::Update && !from.is_empty() => {
            installed_match
                .map(|i| i.installed_version.as_str())
                .filter(|cur| !cur.is_empty() && *cur != from)
                .map(|cur| format!("{} → {}", format_version_tag(from), format_version_tag(cur)))
        }
        _ => None,
    };

    let row_py = match state.settings.card_density {
        CardDensity::Compact => px(7.0),
        CardDensity::Comfortable => px(10.0),
        CardDensity::Spacious => px(12.0),
    };

    let m_slug_ov = task.app_slug.clone();
    let m_pkg_ov = task.package_id.clone();
    let m_rb_ov = rollback_ver.clone();
    let m_view_ov = view.clone();

    let m_slug_ctx = task.app_slug.clone();
    let m_pkg_ctx = task.package_id.clone();
    let m_rb_ctx = rollback_ver;
    let m_view_ctx = view.clone();

    let v_row_select = view.clone();
    let left_accent = if is_failed {
        Some(cx.theme().danger)
    } else if is_selected {
        Some(cx.theme().primary)
    } else {
        None
    };

    let status_badge_label = if is_queued {
        match queue_pos {
            Some(pos) => format!("Queued • #{pos}"),
            None => "Queued".to_string(),
        }
    } else if is_running {
        match task.speed_mbps {
            Some(spd) => format!("{status_text} • {spd:.1} MB/s • {:.0}%", task.progress),
            None if task.progress > 0.5 => {
                format!("{status_text} • {:.0}% • {elapsed_text}", task.progress)
            }
            None => format!("{status_text} • {elapsed_text}"),
        }
    } else {
        match finished_ago {
            Some(ago) => format!("{status_text} • {elapsed_text} • {ago}"),
            None => format!("{status_text} • {elapsed_text}"),
        }
    };

    table_data_row(
        SharedString::from(format!("q-row-{tid}")),
        is_selected,
        is_odd,
        cx,
    )
    .relative()
    .px_4()
    .py(row_py)
    .cursor_pointer()
    .when_some(left_accent, |d, color| {
        d.border_l_2().border_color(color)
    })
    .on_click(move |_, _, cx| {
        v_row_select.update(cx, |app, cx| {
            app.state.terminal_task_filter = Some(tid);
            if app.state.terminal_drawer_open {
                app.state.terminal_scope_selected = true;
                app.state.terminal_active_only = false;
            }
            cx.notify();
        });
    })
    .child(
        v_flex()
            .gap_1p5()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_3()
                    // Col 1: App & Package ID + subtle log-derived pills (Admin, Shortcut Guard)
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2p5()
                            .items_center()
                            .child(installed_app_icon_with_cache(
                                &task.app_name,
                                icon_path,
                                30.0,
                            ))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child({
                                        let v_name = view.clone();
                                        let slug = task.app_slug.clone();
                                        let pkg = task.package_id.clone();
                                        div()
                                            .id(SharedString::from(format!("q-title-{tid}")))
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .truncate()
                                            .cursor_pointer()
                                            .on_click(move |_, _, cx| {
                                                cx.stop_propagation();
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
                                        h_flex()
                                            .gap_1p5()
                                            .items_center()
                                            .flex_wrap()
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
                                            )
                                            .when(ran_admin, |row| {
                                                row.child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "q-admin-pill-{tid}"
                                                        )))
                                                        .tooltip(|_, cx| {
                                                            cx.new(|_| {
                                                                PlainTooltip(
                                                                    "Executed with Administrator privileges (UAC elevation)."
                                                                        .to_string(),
                                                                )
                                                            })
                                                            .into()
                                                        })
                                                        .child(
                                                            h_flex()
                                                                .gap_1()
                                                                .items_center()
                                                                .px_1p5()
                                                                .py(px(1.0))
                                                                .rounded(px(5.0))
                                                                .bg(cx.theme().warning.opacity(0.14))
                                                                .text_color(cx.theme().warning)
                                                                .text_xs()
                                                                .font_medium()
                                                                .child(
                                                                    Icon::new(IconName::ShieldCheck)
                                                                        .size(px(10.0)),
                                                                )
                                                                .child("Admin"),
                                                        ),
                                                )
                                            })
                                            .when(!suppressed_shortcuts.is_empty(), |row| {
                                                let count = suppressed_shortcuts.len();
                                                let tip = format!(
                                                    "Shortcut Guard blocked:\n{}",
                                                    suppressed_shortcuts.join("\n")
                                                );
                                                let v_sg = view.clone();
                                                row.child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "q-sg-pill-{tid}"
                                                        )))
                                                        .cursor_pointer()
                                                        .tooltip(move |_, cx| {
                                                            let t = tip.clone();
                                                            cx.new(|_| PlainTooltip(t)).into()
                                                        })
                                                        .on_click(move |_, _, cx| {
                                                            cx.stop_propagation();
                                                            v_sg.update(cx, |app, cx| {
                                                                app.state.terminal_drawer_open =
                                                                    true;
                                                                app.state
                                                                    .settings
                                                                    .always_show_queue_terminal =
                                                                    true;
                                                                app.state.save_settings();
                                                                app.state.terminal_task_filter =
                                                                    Some(tid);
                                                                app.state
                                                                    .terminal_scope_selected = true;
                                                                cx.notify();
                                                            });
                                                        })
                                                        .child(
                                                            h_flex()
                                                                .gap_1()
                                                                .items_center()
                                                                .px_1p5()
                                                                .py(px(1.0))
                                                                .rounded(px(5.0))
                                                                .bg(cx.theme().primary.opacity(0.14))
                                                                .text_color(cx.theme().primary)
                                                                .text_xs()
                                                                .font_medium()
                                                                .child(
                                                                    Icon::new(IconName::Shield)
                                                                        .size(px(10.0)),
                                                                )
                                                                .child(format!(
                                                                    "{} blocked",
                                                                    pluralize(
                                                                        count,
                                                                        "shortcut",
                                                                        "shortcuts"
                                                                    )
                                                                )),
                                                        ),
                                                )
                                            }),
                                    ),
                            ),
                    )
                    // Col 2: Operation + optional version delta
                    .child(
                        h_flex()
                            .w(px(Q_COL_OP))
                            .flex_shrink_0()
                            .items_center()
                            .gap_1p5()
                            .child(badge_pill(
                                task.kind.label(),
                                cx.theme().muted_foreground,
                                cx.theme().secondary,
                            ))
                            .when_some(version_delta, |row, delta| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(delta),
                                )
                            }),
                    )
                    // Col 3: Status / speed / elapsed / relative time
                    .child(
                        h_flex()
                            .w(px(Q_COL_STATUS))
                            .flex_shrink_0()
                            .items_center()
                            .child(badge_pill(
                                &status_badge_label,
                                status_color,
                                status_color.opacity(0.16),
                            )),
                    )
                    // Col 4: State-aware primary action + quick Log button + overflow menu
                    .child(
                        h_flex()
                            .w(px(Q_COL_ACTION))
                            .flex_shrink_0()
                            .justify_end()
                            .items_center()
                            .gap_1()
                            .when(is_queued, |this| {
                                let v_top = view.clone();
                                this.child(
                                    Button::new(SharedString::from(format!("q-top-{tid}")))
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::ArrowUp)
                                        .tooltip("Move to top of queue")
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            v_top.update(cx, |app, cx| {
                                                app.move_queue_task_to_top(tid, cx);
                                            });
                                        }),
                                )
                            })
                            .when(can_launch, |this| {
                                let v_launch = view.clone();
                                let app_nm = task.app_name.clone();
                                let loc = launch_loc.clone();
                                this.child(
                                    Button::new(SharedString::from(format!("q-launch-{tid}")))
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::ExternalLink)
                                        .label("Launch")
                                        .tooltip("Launch installed app")
                                        .on_click(move |_, window, cx| {
                                            cx.stop_propagation();
                                            let nm = app_nm.clone();
                                            let l = loc.clone();
                                            v_launch.update(cx, |app, cx| {
                                                app.launch_app_from_library(l, nm, window, cx);
                                            });
                                        }),
                                )
                            })
                            .when(is_active, |this| {
                                let v_cancel = view.clone();
                                this.child(
                                    Button::new(SharedString::from(format!("q-cancel-{tid}")))
                                        .danger()
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::X)
                                        .disabled(task.cancelling)
                                        .label(if task.cancelling {
                                            "Stopping..."
                                        } else if is_queued {
                                            "Remove"
                                        } else {
                                            "Cancel"
                                        })
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            v_cancel.update(cx, |app, cx| {
                                                app.cancel_task(tid, cx);
                                            });
                                        }),
                                )
                            })
                            .when(
                                !is_history
                                    && matches!(
                                        task.status,
                                        QueueTaskStatus::Failed | QueueTaskStatus::Cancelled
                                    ),
                                |this| {
                                    if is_choco_conflict {
                                        let v_choco = view.clone();
                                        this.child(
                                            Button::new(SharedString::from(format!(
                                                "q-choco-{tid}"
                                            )))
                                            .primary()
                                            .xsmall()
                                            .icon(IconName::Terminal)
                                            .label("Via Choco")
                                            .tooltip("Upgrade Chocolatey natively via `choco upgrade chocolatey`")
                                            .on_click(move |_, window, cx| {
                                                cx.stop_propagation();
                                                v_choco.update(cx, |app, cx| {
                                                    app.upgrade_chocolatey_via_choco(
                                                        tid, window, cx,
                                                    );
                                                });
                                            }),
                                        )
                                    } else if show_admin {
                                        let v_admin = view.clone();
                                        this.child(
                                            Button::new(SharedString::from(format!(
                                                "q-admin-{tid}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::ShieldCheck)
                                            .label(if is_tech_mismatch {
                                                "Clean Admin"
                                            } else {
                                                "Retry"
                                            })
                                            .tooltip("Retry operation with one-shot UAC elevation")
                                            .on_click(move |_, window, cx| {
                                                cx.stop_propagation();
                                                v_admin.update(cx, |app, cx| {
                                                    app.retry_task_as_admin(tid, window, cx);
                                                });
                                            }),
                                        )
                                    } else {
                                        let v_retry = view.clone();
                                        this.child(
                                            Button::new(SharedString::from(format!(
                                                "q-retry-{tid}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::RotateCcw)
                                            .label(if is_tech_mismatch {
                                                "Clean"
                                            } else {
                                                "Retry"
                                            })
                                            .on_click(move |_, window, cx| {
                                                cx.stop_propagation();
                                                v_retry.update(cx, |app, cx| {
                                                    app.retry_task(tid, window, cx);
                                                });
                                            }),
                                        )
                                    }
                                },
                            )
                            .when(has_logs, |this| {
                                let v_log = view.clone();
                                let btn = Button::new(SharedString::from(format!("q-log-{tid}")))
                                    .xsmall()
                                    .icon(IconName::Terminal)
                                    .tooltip(if log_focused {
                                        "Viewing this task's console output"
                                    } else {
                                        "Inspect this task's output in Live Console"
                                    })
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        v_log.update(cx, |app, cx| {
                                            app.state.terminal_drawer_open = true;
                                            app.state.settings.always_show_queue_terminal = true;
                                            app.state.save_settings();
                                            app.state.terminal_task_filter = Some(tid);
                                            app.state.terminal_scope_selected = true;
                                            app.state.terminal_active_only = false;
                                            app.state.terminal_auto_scroll = true;
                                            app.terminal_paused_base_lines.set(None);
                                            app.terminal_last_set_y.set(None);
                                            cx.notify();
                                        });
                                    });
                                this.child(if log_focused {
                                    btn.primary()
                                } else {
                                    btn.ghost()
                                })
                            })
                            .child(overflow_menu_button(
                                SharedString::from(format!("q-more-{tid}")),
                                "More actions (Logs, Rollback, Details, Remove)",
                                move |menu, _, _| {
                                    build_queue_task_menu(
                                        menu,
                                        tid,
                                        m_slug_ov.clone(),
                                        m_pkg_ov.clone(),
                                        is_active,
                                        is_queued,
                                        is_failed,
                                        is_history,
                                        is_choco_conflict,
                                        is_uninstall_failed,
                                        show_admin,
                                        m_rb_ov.clone(),
                                        fallback_src,
                                        can_open_detail,
                                        has_logs,
                                        log_focused,
                                        &m_view_ov,
                                    )
                                },
                            )),
                    ),
            )
            // Use the animated `Progress` component for active tasks (WinGet and several sources
            // do not report live percentages), and hide it once a task finishes.
            .when(is_active, |this| {
                this.child(
                    Progress::new(SharedString::from(format!("q-prog-{}", task.id)))
                        .loading(is_active && task.progress <= 0.5)
                        .value(task.progress),
                )
            })
            .when_some(task.error.as_ref(), |this, err| {
                let (summary, has_more) = summarize_queue_error(err);
                let expanded = state.expanded_queue_errors.contains(&tid);
                let v_err_toggle = view.clone();
                let v_inspect = view.clone();
                this.child(
                    v_flex()
                        .gap_1()
                        .px_3()
                        .py_1p5()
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
                                        .child(if expanded { err.clone() } else { summary }),
                                )
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .flex_shrink_0()
                                        .when(has_logs, |r| {
                                            r.child(
                                                Button::new(SharedString::from(format!(
                                                    "q-err-log-{tid}"
                                                )))
                                                .ghost()
                                                .xsmall()
                                                .label("Inspect Error")
                                                .on_click(move |_, _, cx| {
                                                    cx.stop_propagation();
                                                    v_inspect.update(cx, |app, cx| {
                                                        app.state.terminal_drawer_open = true;
                                                        app.state
                                                            .settings
                                                            .always_show_queue_terminal = true;
                                                        app.state.save_settings();
                                                        app.state.terminal_task_filter = Some(tid);
                                                        app.state.terminal_scope_selected = true;
                                                        app.state.terminal_errors_only = true;
                                                        cx.notify();
                                                    });
                                                }),
                                            )
                                        })
                                        .when(has_more, |row| {
                                            row.child(
                                                Button::new(SharedString::from(format!(
                                                    "q-err-more-{tid}"
                                                )))
                                                .ghost()
                                                .xsmall()
                                                .label(if expanded { "Hide" } else { "Full" })
                                                .on_click(move |_, _, cx| {
                                                    cx.stop_propagation();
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
                                ),
                        )
                        .when(is_choco_conflict, |b| {
                            b.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Chocolatey blocks WinGet in-place upgrades (0x8A150114). Use 'Via Choco' or ignore in WinGet from the ••• menu."),
                            )
                        })
                        .when(is_tech_mismatch, |b| {
                            b.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Clean Upgrade removes the previous installer first while preserving %AppData% settings."),
                            )
                        }),
                )
            }),
    )
    .context_menu(move |menu, _, _| {
        build_queue_task_menu(
            menu,
            tid,
            m_slug_ctx.clone(),
            m_pkg_ctx.clone(),
            is_active,
            is_queued,
            is_failed,
            is_history,
            is_choco_conflict,
            is_uninstall_failed,
            show_admin,
            m_rb_ctx.clone(),
            fallback_src,
            can_open_detail,
            has_logs,
            log_focused,
            &m_view_ctx,
        )
    })
}

struct PlainTooltip(String);

impl Render for PlainTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2p5()
            .py_1p5()
            .rounded(px(6.0))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .text_xs()
            .text_color(cx.theme().foreground)
            .max_w(px(420.0))
            .child(self.0.clone())
    }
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
