use crate::app::AltairApp;
use crate::components::{
    active_task_pill, badge_pill, installed_app_icon_with_cache, loading_banner,
};
use crate::state::{AltairState, Screen};
use altair_core::{InstallScope, UpdateMode};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 5: Updates & Auto-Update Center.
pub fn render_updates(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let updates = state.actionable_updates();
    let v_check = view.clone();
    let v_all = view.clone();
    let v_admin_all = view.clone();
    let v_guards = view.clone();
    let v_set = view.clone();
    let can_elevate = !altair_pm::is_running_elevated();
    let failed_count = state.failed_tasks().len();
    let policy_label = match state.settings.update_mode {
        UpdateMode::Manual => "Manual Only",
        UpdateMode::Notify => "Notify Me",
        UpdateMode::SilentAuto => "Silent Auto-Update",
    };
    let schedule_label = state.settings.update_schedule.display_label();
    let guards_clear = state.guard_status.is_clear();
    let guard_summary = if guards_clear {
        "All Clear".to_string()
    } else {
        state.guard_status.summary_reasons()
    };

    v_flex()
        .gap_4()
        .w_full()
        .when(state.scanning_inventory, |this| {
            this.child(loading_banner(
                "Checking WinGet & package managers for available updates...",
                cx,
            ))
        })
        // Summary header card
        .child(
            div()
                .p_5()
                .rounded(px(14.0))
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
                                .gap_1()
                                .child(
                                    div()
                                        .text_xl()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(if updates.is_empty() {
                                            "All apps are up to date".to_string()
                                        } else {
                                            format!("{} update(s) available", updates.len())
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Respects pinned versions, skipped versions, and self-updating apps."),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("upd-check")
                                        .outline()
                                        .icon(IconName::RefreshCw)
                                        .loading(state.scanning_inventory)
                                        .label(if state.scanning_inventory {
                                            "Checking..."
                                        } else {
                                            "Check Now"
                                        })
                                        .on_click(move |_, _, cx| {
                                            v_check.update(cx, |app, cx| {
                                                app.refresh_installed_inventory(true, cx)
                                            });
                                        }),
                                )
                                .when(!updates.is_empty(), |this| {
                                    this.child(
                                        Button::new("upd-all")
                                            .primary()
                                            .icon(IconName::ArrowUp)
                                            .label(format!("Update All ({})", updates.len()))
                                            .on_click(move |_, window, cx| {
                                                v_all.update(cx, |app, cx| {
                                                    app.enqueue_update_all(window, cx)
                                                });
                                            }),
                                    )
                                })
                                .when(can_elevate && failed_count > 0, |this| {
                                    this.child(
                                        Button::new("upd-retry-admin-all")
                                            .outline()
                                            .icon(IconName::ShieldCheck)
                                            .label(format!("Retry Failed as Admin ({failed_count})"))
                                            .on_click(move |_, window, cx| {
                                                v_admin_all.update(cx, |app, cx| {
                                                    app.retry_all_failed_as_admin(window, cx);
                                                });
                                            }),
                                    )
                                }),
                        ),
                ),
        )
        // Smart Guards & Auto-Update Policy Status Strip
        .child(
            div()
                .px_4()
                .py_3()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(if guards_clear {
                    cx.theme().border
                } else {
                    cx.theme().warning.opacity(0.6)
                })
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
                                .child(badge_pill(
                                    &format!("{policy_label} • {schedule_label}"),
                                    cx.theme().primary,
                                    cx.theme().primary.opacity(0.14),
                                ))
                                .child(badge_pill(
                                    &if guards_clear {
                                        "Smart Guards: Clear".to_string()
                                    } else {
                                        format!("Paused: {guard_summary}")
                                    },
                                    if guards_clear {
                                        cx.theme().accent
                                    } else {
                                        cx.theme().warning
                                    },
                                    if guards_clear {
                                        cx.theme().accent.opacity(0.14)
                                    } else {
                                        cx.theme().warning.opacity(0.16)
                                    },
                                )),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .child(
                                    Button::new("upd-recheck-guards")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ShieldCheck)
                                        .label("Re-check Guards")
                                        .on_click(move |_, _, cx| {
                                            v_guards.update(cx, |app, cx| {
                                                app.recheck_guards_and_processes(cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("upd-open-settings")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Settings)
                                        .label("Settings")
                                        .on_click(move |_, _, cx| {
                                            v_set.update(cx, |app, cx| {
                                                app.navigate(Screen::Settings, cx);
                                            });
                                        }),
                                ),
                        ),
                ),
        )
        // Update rows
        .child(if updates.is_empty() {
            div()
                .p_8()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("No pending WinGet updates detected. Click 'Check Now' to scan installed packages.")
                .into_any_element()
        } else {
            v_flex()
                .gap_2()
                .children(updates.into_iter().map(|app| {
                    let pkg_id = app.winget_id.clone().unwrap_or_else(|| app.id.clone());
                    let avail = app.available_version.clone().unwrap_or_default();
                    let name = app.name.clone();
                    let src = app.source;
                    let icon_path = app
                        .catalog_slug
                        .as_deref()
                        .and_then(|slug| state.icon_paths.get(slug))
                        .map(|p| p.as_path());
                    let active_task = state.active_task_for_installed(app);
                    let failed_task_id = state.latest_failed_task_for_installed(app).map(|t| t.id);
                    let is_running = state.is_installed_app_running(app);
                    let v_upd = view.clone();
                    let v_admin = view.clone();
                    let v_skip = view.clone();
                    let v_ign = view.clone();
                    let v_notes = view.clone();
                    let v_det = view.clone();
                    let inst_det = app.clone();
                    let pkg1 = pkg_id.clone();
                    let pkg2 = pkg_id.clone();
                    let pkg3 = pkg_id.clone();
                    let pkg4 = pkg_id.clone();
                    let av2 = avail.clone();
                    let expanded_notes = state.expanded_update_notes.contains(&pkg_id);
                    let notes_text = state.update_release_notes.get(&pkg_id).cloned();
                    let loading_notes = state.loading_update_notes.as_deref() == Some(&pkg_id);

                    div()
                        .px_4()
                        .py_3()
                        .rounded(px(10.0))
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
                                        .gap_3()
                                        .child(installed_app_icon_with_cache(
                                            &app.name,
                                            icon_path,
                                            32.0,
                                        ))
                                        .child({
                                            let v_title = view.clone();
                                            let inst_title = app.clone();
                                            v_flex()
                                                .id(SharedString::from(format!("upd-info-{pkg_id}")))
                                                .flex_1()
                                                .min_w_0()
                                                .gap_1()
                                                .cursor_pointer()
                                                .on_click(move |_, _, cx| {
                                                    let inst = inst_title.clone();
                                                    v_title.update(cx, |this, cx| {
                                                        this.open_installed_app_detail(&inst, cx);
                                                    });
                                                })
                                                .child(
                                                    h_flex()
                                                        .gap_2()
                                                        .items_center()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_semibold()
                                                                .text_color(cx.theme().foreground)
                                                                .child(app.name.clone()),
                                                        )
                                                        .child(badge_pill(
                                                            &format!("{} → {avail}", app.installed_version),
                                                            cx.theme().accent,
                                                            cx.theme().accent.opacity(0.16),
                                                        ))
                                                        .when_some(app.install_scope, |this, sc| {
                                                            let label = match sc {
                                                                InstallScope::Machine => "All Users",
                                                                InstallScope::User => "Per-User",
                                                            };
                                                            this.child(badge_pill(
                                                                label,
                                                                cx.theme().muted_foreground,
                                                                cx.theme().secondary,
                                                            ))
                                                        })
                                                        .when(
                                                            can_elevate && app.requires_admin_msi_upgrade(),
                                                            |this| {
                                                                this.child(badge_pill(
                                                                    "Needs Admin",
                                                                    cx.theme().warning,
                                                                    cx.theme().warning.opacity(0.16),
                                                                ))
                                                            },
                                                        )
                                                        .when(app.is_self_updating, |this| {
                                                            this.child(badge_pill(
                                                                "Self-Updater",
                                                                cx.theme().warning,
                                                                cx.theme().warning.opacity(0.16),
                                                            ))
                                                        })
                                                        .when(is_running, |this| {
                                                            this.child(badge_pill(
                                                                "Running",
                                                                cx.theme().danger,
                                                                cx.theme().danger.opacity(0.16),
                                                            ))
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!("{pkg_id} • {}", src.display_name())),
                                                )
                                        })
                                        .child(if let Some(task) = active_task {
                                            h_flex().child(active_task_pill(task, cx))
                                        } else {
                                            h_flex()
                                                .gap_1p5()
                                                .child(
                                                    Button::new(SharedString::from(format!("upd-det-{pkg_id}")))
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Details")
                                                        .on_click(move |_, _, cx| {
                                                            let inst = inst_det.clone();
                                                            v_det.update(cx, |this, cx| {
                                                                this.open_installed_app_detail(&inst, cx);
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!("upd-notes-{pkg_id}")))
                                                        .ghost()
                                                        .xsmall()
                                                        .label(if expanded_notes { "Hide Notes" } else { "Release Notes" })
                                                        .on_click(move |_, _, cx| {
                                                            let p = pkg4.clone();
                                                            v_notes.update(cx, |this, cx| {
                                                                this.toggle_update_notes(&p, cx)
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!("upd-skip-{pkg_id}")))
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Skip Version")
                                                        .on_click(move |_, _, cx| {
                                                            let p = pkg2.clone();
                                                            let v = av2.clone();
                                                            v_skip.update(cx, |this, cx| {
                                                                this.skip_version(&p, &v, cx)
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!("upd-ign-{pkg_id}")))
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Ignore")
                                                        .on_click(move |_, _, cx| {
                                                            let p = pkg3.clone();
                                                            v_ign.update(cx, |this, cx| {
                                                                this.ignore_package(&p, cx)
                                                            });
                                                        }),
                                                )
                                                .when_some(
                                                    failed_task_id.filter(|_| can_elevate),
                                                    |this, ftid| {
                                                        this.child(
                                                            Button::new(SharedString::from(
                                                                format!("upd-admin-{pkg_id}"),
                                                            ))
                                                            .outline()
                                                            .small()
                                                            .icon(IconName::ShieldCheck)
                                                            .label("Retry Admin")
                                                            .on_click(move |_, window, cx| {
                                                                v_admin.update(cx, |app, cx| {
                                                                    app.retry_task_as_admin(
                                                                        ftid, window, cx,
                                                                    );
                                                                });
                                                            }),
                                                        )
                                                    },
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!("upd-go-{pkg_id}")))
                                                        .primary()
                                                        .small()
                                                        .icon(IconName::ArrowUp)
                                                        .label("Update")
                                                        .on_click(move |_, window, cx| {
                                                            let p = pkg1.clone();
                                                            let n = name.clone();
                                                            v_upd.update(cx, |this, cx| {
                                                                this.enqueue_upgrade_raw(&n, &p, src, window, cx)
                                                            });
                                                        }),
                                                )
                                        }),
                                )
                                .when_some(active_task, |this, task| {
                                    this.child(
                                        Progress::new(SharedString::from(format!("upd-prog-{pkg_id}")))
                                            .loading(task.progress <= 0.5)
                                            .value(task.progress),
                                    )
                                })
                                .when(expanded_notes, |this| {
                                    this.child(
                                        div()
                                            .p_3()
                                            .rounded(px(8.0))
                                            .bg(cx.theme().secondary)
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(if loading_notes {
                                                "Loading release notes...".to_string()
                                            } else {
                                                notes_text.unwrap_or_else(|| {
                                                    "No changelog notes published for this release."
                                                        .to_string()
                                                })
                                            }),
                                    )
                                }),
                        )
                }))
                .into_any_element()
        })
}
