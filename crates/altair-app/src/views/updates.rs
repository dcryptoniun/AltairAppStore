use crate::app::AltairApp;
use crate::components::{
    active_task_pill, badge_pill, installed_app_icon_with_cache, loading_banner, sticky_page,
};
use crate::state::{AltairState, LibraryFilter, Screen, SettingsTab};
use altair_core::{InstallScope, UpdateMode};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 5: Updates & Auto-Update Center.
pub fn render_updates(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
    let updates = state.actionable_updates();
    let skipped_self_count = state.skipped_self_updaters_count();
    let suppressed_count = state.suppressed_updates_count();
    let v_check = view.clone();
    let v_all = view.clone();
    let v_admin_all = view.clone();
    let v_guards = view.clone();
    let v_set = view.clone();
    let v_skip_self = view.clone();
    let v_toggle_suppressed = view.clone();
    let can_elevate = !altair_pm::is_running_elevated();
    let failed_count = state.failed_tasks().len();
    let policy_label = if state.settings.update_mode == UpdateMode::Manual {
        "Manual Only"
    } else if state.settings.is_auto_update_enabled() {
        "Silent Auto-Update"
    } else {
        "Notify Me"
    };
    let schedule_label = state.settings.update_schedule.display_label();
    let guards_clear = state.guard_status.is_clear();
    let guard_summary = if guards_clear {
        "All Clear".to_string()
    } else {
        state.guard_status.summary_reasons()
    };

    let header = v_flex()
        .gap_3()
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
                                        .child("Respects pinned versions, ignored packages, skipped versions, and self-updating apps."),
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
                                        .tooltip("Refresh WinGet & Scoop upgrade lists right now")
                                        .on_click(move |_, _, cx| {
                                            v_check.update(cx, |app, cx| {
                                                app.refresh_installed_inventory(true, cx)
                                            });
                                        }),
                                )
                                .when(!updates.is_empty(), |this| {
                                    let v_sel_all = view.clone();
                                    let all_keys: Vec<String> = updates
                                        .iter()
                                        .map(|a| a.winget_id.as_deref().unwrap_or(&a.id).to_string())
                                        .collect();
                                    this.child(
                                        Button::new("upd-sel-all")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Check)
                                            .label("Select All")
                                            .tooltip("Select all pending updates for batch update or ignore")
                                            .on_click(move |_, _, cx| {
                                                let keys = all_keys.clone();
                                                v_sel_all.update(cx, |app, cx| {
                                                    for k in keys {
                                                        app.state.selected_update_ids.insert(k);
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("upd-all")
                                            .primary()
                                            .icon(IconName::ArrowUp)
                                            .label(format!("Update All ({})", updates.len()))
                                            .tooltip("Queue all pending updates (batches machine-scope apps under one UAC prompt)")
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
                                            .tooltip("Retry all failed updates sequentially with Administrator privileges")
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
                                    &if !state.is_effective_online() {
                                        "Offline (Checks Paused)".to_string()
                                    } else if guards_clear {
                                        "Smart Guards: Clear".to_string()
                                    } else {
                                        format!("Paused: {guard_summary}")
                                    },
                                    if !state.is_effective_online() || !guards_clear {
                                        cx.theme().warning
                                    } else {
                                        cx.theme().accent
                                    },
                                    if !state.is_effective_online() || !guards_clear {
                                        cx.theme().warning.opacity(0.16)
                                    } else {
                                        cx.theme().accent.opacity(0.14)
                                    },
                                ))
                                .when(skipped_self_count > 0, |this| {
                                    this.child(badge_pill(
                                        &format!("{skipped_self_count} self-updater(s) skipped"),
                                        cx.theme().muted_foreground,
                                        cx.theme().secondary,
                                    ))
                                })
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .items_center()
                                        .child(
                                            Switch::new("upd-skip-self")
                                                .checked(state.settings.auto_ignore_self_updaters)
                                                .tooltip("Skip self-updating apps (Discord, VS Code, Chrome, etc.) in Updates & auto-updates")
                                                .on_change(move |val, _, cx| {
                                                    let enabled = *val;
                                                    v_skip_self.update(cx, |app, cx| {
                                                        app.state.settings.auto_ignore_self_updaters = enabled;
                                                        app.state.save_settings();
                                                        app.sync_tray_status();
                                                        app.audit_setting_change(
                                                            "Skip Self-Updating Apps",
                                                            if enabled { "Enabled" } else { "Disabled" },
                                                        );
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("Skip self-updating"),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .when(suppressed_count > 0 || state.show_ignored_updates, |this| {
                                    let active = state.show_ignored_updates;
                                    let btn = Button::new("upd-toggle-suppressed")
                                        .xsmall()
                                        .icon(IconName::EyeOff)
                                        .label(format!("Ignored / Skipped ({suppressed_count})"))
                                        .tooltip("View and restore ignored packages or skipped update versions")
                                        .on_click(move |_, _, cx| {
                                            v_toggle_suppressed.update(cx, |app, cx| {
                                                app.state.show_ignored_updates =
                                                    !app.state.show_ignored_updates;
                                                cx.notify();
                                            });
                                        });
                                    this.child(if active { btn.primary() } else { btn.outline() })
                                })
                                .child(
                                    Button::new("upd-recheck-guards")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ShieldCheck)
                                        .label("Re-check Guards")
                                        .tooltip("Re-evaluate battery, network, fullscreen, and process guards")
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
                                        .tooltip("Configure Auto-Update Policy, Smart Guards, and Ignored Updates")
                                        .on_click(move |_, _, cx| {
                                            v_set.update(cx, |app, cx| {
                                                app.state.settings_tab = SettingsTab::UpdatesGuards;
                                                app.navigate(Screen::Settings, cx);
                                            });
                                        }),
                                ),
                        ),
                ),
        )
        .when(!state.selected_update_ids.is_empty(), |this| {
            let count = state.selected_update_ids.len();
            let v_upd_sel = view.clone();
            let v_ign_sel = view.clone();
            let v_clr_sel = view.clone();
            this.child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .items_center()
                    .px_3()
                    .py_2()
                    .rounded(px(10.0))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().primary.opacity(0.45))
                    .child(badge_pill(
                        &format!("{count} selected"),
                        cx.theme().primary,
                        cx.theme().primary.opacity(0.16),
                    ))
                    .child(
                        Button::new("upd-sel-run")
                            .primary()
                            .xsmall()
                            .icon(IconName::ArrowUp)
                            .label(format!("Update Selected ({count})"))
                            .tooltip("Queue upgrades only for the checked updates")
                            .on_click(move |_, window, cx| {
                                v_upd_sel.update(cx, |app, cx| {
                                    app.enqueue_selected_update_rows(window, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("upd-sel-ign")
                            .outline()
                            .xsmall()
                            .icon(IconName::EyeOff)
                            .label("Ignore Selected")
                            .tooltip("Ignore future update prompts for checked packages")
                            .on_click(move |_, _, cx| {
                                v_ign_sel.update(cx, |app, cx| {
                                    app.ignore_selected_update_rows(cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("upd-sel-clr")
                            .ghost()
                            .xsmall()
                            .label("Clear")
                            .on_click(move |_, _, cx| {
                                v_clr_sel.update(cx, |app, cx| {
                                    app.state.selected_update_ids.clear();
                                    cx.notify();
                                });
                            }),
                    ),
            )
        });

    // Update rows (plus expandable Ignored / Skipped manager)
    let update_list = if updates.is_empty() {
        let v_show_ign = view.clone();
        div()
            .p_6()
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
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(if suppressed_count > 0 {
                                format!(
                                    "No actionable WinGet updates detected ({suppressed_count} ignored or skipped item(s) hidden)."
                                )
                            } else {
                                "No pending WinGet updates detected. Click 'Check Now' to scan installed packages."
                                    .to_string()
                            }),
                    )
                    .when(suppressed_count > 0 && !state.show_ignored_updates, |this| {
                        this.child(
                            Button::new("upd-empty-manage-ign")
                                .outline()
                                .small()
                                .icon(IconName::EyeOff)
                                .label(format!("Manage Ignored ({suppressed_count})"))
                                .tooltip("Inspect or restore ignored packages and skipped versions")
                                .on_click(move |_, _, cx| {
                                    v_show_ign.update(cx, |app, cx| {
                                        app.state.show_ignored_updates = true;
                                        cx.notify();
                                    });
                                }),
                        )
                    }),
            )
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
                let host_change = state.installer_host_change_for(&pkg_id).cloned();
                let is_selected = state.selected_update_ids.contains(&pkg_id);
                let pkg_chk = pkg_id.clone();
                let v_chk = view.clone();

                div()
                    .px_4()
                    .py_3()
                    .rounded(px(10.0))
                    .bg(if is_selected {
                        cx.theme().secondary
                    } else {
                        cx.theme().popover
                    })
                    .border_1()
                    .border_color(if is_selected {
                        cx.theme().primary.opacity(0.6)
                    } else {
                        cx.theme().border
                    })
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        Button::new(SharedString::from(format!(
                                            "upd-chk-{pkg_id}"
                                        )))
                                        .ghost()
                                        .xsmall()
                                        .icon(if is_selected {
                                            IconName::Check
                                        } else {
                                            IconName::Square
                                        })
                                        .tooltip(if is_selected {
                                            "Deselect from batch updates"
                                        } else {
                                            "Select for batch update or ignore"
                                        })
                                        .on_click(
                                            move |_, _, cx| {
                                                let k = pkg_chk.clone();
                                                v_chk.update(cx, |app, cx| {
                                                    if !app.state.selected_update_ids.remove(&k) {
                                                        app.state.selected_update_ids.insert(k);
                                                    }
                                                    cx.notify();
                                                });
                                            },
                                        ),
                                    )
                                    .child(installed_app_icon_with_cache(
                                        &app.name, icon_path, 32.0,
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
                                                    .flex_wrap()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_semibold()
                                                            .text_color(cx.theme().foreground)
                                                            .child(app.name.clone()),
                                                    )
                                                    .child(badge_pill(
                                                        &format!(
                                                            "v{} → v{avail}",
                                                            if app.installed_version.is_empty() {
                                                                "?"
                                                            } else {
                                                                &app.installed_version
                                                            }
                                                        ),
                                                        cx.theme().accent,
                                                        cx.theme().accent.opacity(0.16),
                                                    ))
                                                    .when_some(host_change, |this, hc| {
                                                        let warn_color = cx.theme().warning;
                                                        let tip = SharedString::from(format!(
                                                            "Installer host changed since the installed version.\nOld: {}\nNew: {}\n\nThis is usually harmless (the publisher moved hosting), but can also indicate a hijacked package manifest. Verify the new source before upgrading.",
                                                            hc.old_host, hc.new_host
                                                        ));
                                                        this.child(
                                                            div()
                                                                .id(SharedString::from(format!(
                                                                    "upd-host-warn-{pkg_id}"
                                                                )))
                                                                .px_1p5()
                                                                .py(px(2.0))
                                                                .rounded(px(6.0))
                                                                .bg(warn_color.opacity(0.22))
                                                                .border_1()
                                                                .border_color(warn_color.opacity(0.65))
                                                                .text_color(warn_color)
                                                                .text_xs()
                                                                .font_bold()
                                                                .tooltip(move |window, cx| {
                                                                    Tooltip::new(tip.clone())
                                                                        .build(window, cx)
                                                                })
                                                                .child("! Host Changed"),
                                                        )
                                                    })
                                                    .child(badge_pill(
                                                        app.installer_tech().display_label(),
                                                        cx.theme().muted_foreground,
                                                        cx.theme().secondary,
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
                                                        can_elevate && app.likely_requires_admin(),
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
                                                    .child(format!(
                                                        "{pkg_id} • {} • Current: v{} • Update: v{avail}",
                                                        src.display_name(),
                                                        if app.installed_version.is_empty() {
                                                            "?"
                                                        } else {
                                                            &app.installed_version
                                                        }
                                                    )),
                                            )
                                    })
                                    .child(if let Some(task) = active_task {
                                        h_flex().child(active_task_pill(task, cx))
                                    } else {
                                        h_flex()
                                            .gap_1p5()
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "upd-det-{pkg_id}"
                                                )))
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
                                                Button::new(SharedString::from(format!(
                                                    "upd-notes-{pkg_id}"
                                                )))
                                                .ghost()
                                                .xsmall()
                                                .label(if expanded_notes {
                                                    "Hide Notes"
                                                } else {
                                                    "Release Notes"
                                                })
                                                .on_click(move |_, _, cx| {
                                                    let p = pkg4.clone();
                                                    v_notes.update(cx, |this, cx| {
                                                        this.toggle_update_notes(&p, cx)
                                                    });
                                                }),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "upd-skip-{pkg_id}"
                                                )))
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
                                                Button::new(SharedString::from(format!(
                                                    "upd-ign-{pkg_id}"
                                                )))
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
                                                        Button::new(SharedString::from(format!(
                                                            "upd-admin-{pkg_id}"
                                                        )))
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
                                                Button::new(SharedString::from(format!(
                                                    "upd-go-{pkg_id}"
                                                )))
                                                .primary()
                                                .small()
                                                .icon(IconName::ArrowUp)
                                                .label("Update")
                                                .on_click(move |_, window, cx| {
                                                    let p = pkg1.clone();
                                                    let n = name.clone();
                                                    v_upd.update(cx, |this, cx| {
                                                        this.enqueue_upgrade_raw(
                                                            &n, &p, src, window, cx,
                                                        )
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
    };

    let body = v_flex()
        .gap_3()
        .w_full()
        .when(state.show_ignored_updates, |this| {
            this.child(
                div()
                    .p_5()
                    .rounded(px(12.0))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(render_suppressed_updates_card(
                        state,
                        "upd",
                        view.clone(),
                        cx,
                    )),
            )
        })
        .child(update_list);

    sticky_page(header, body, cx)
}

/// Shared Ignored Packages & Skipped Versions manager rendered in Updates and Settings.
pub(crate) fn render_suppressed_updates_card(
    state: &AltairState,
    id_prefix: &str,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let ignored = &state.settings.ignored_packages;
    let skipped = &state.settings.skipped_versions;
    let total = ignored.len() + skipped.len();
    let pinned_count = state.settings.pinned_packages.len();
    let v_clear_all = view.clone();
    let v_pinned = view.clone();

    v_flex()
        .gap_3()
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
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(cx.theme().foreground)
                                        .child("Ignored Packages & Skipped Versions"),
                                )
                                .child(badge_pill(
                                    &format!("{total}"),
                                    if total > 0 {
                                        cx.theme().warning
                                    } else {
                                        cx.theme().muted_foreground
                                    },
                                    if total > 0 {
                                        cx.theme().warning.opacity(0.16)
                                    } else {
                                        cx.theme().secondary
                                    },
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Ignored packages hide all future updates; skipped versions hide only that version until a newer release arrives."),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .when(pinned_count > 0, |this| {
                            this.child(
                                Button::new(SharedString::from(format!("{id_prefix}-view-pinned")))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Bookmark)
                                    .label(format!("Pinned in Library ({pinned_count})"))
                                    .tooltip("Jump to Library filtered to Pinned packages")
                                    .on_click(move |_, _, cx| {
                                        v_pinned.update(cx, |app, cx| {
                                            app.state.library_filter = LibraryFilter::Pinned;
                                            app.navigate(Screen::Library, cx);
                                        });
                                    }),
                            )
                        })
                        .when(total > 0, |this| {
                            this.child(
                                Button::new(SharedString::from(format!("{id_prefix}-restore-all")))
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::RotateCcw)
                                    .label("Restore All")
                                    .tooltip("Remove all ignored packages and skipped versions")
                                    .on_click(move |_, _, cx| {
                                        v_clear_all.update(cx, |app, cx| {
                                            app.clear_all_ignored_and_skipped(cx);
                                        });
                                    }),
                            )
                        }),
                ),
        )
        .child(if total == 0 {
            div()
                .p_3()
                .rounded(px(8.0))
                .bg(cx.theme().secondary)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("No packages or versions are currently ignored. Click 'Ignore' or 'Skip Version' in Updates—or 'Ignore Updates' in App Detail—to defer updates cleanly.")
                .into_any_element()
        } else {
            v_flex()
                .gap_2()
                .children(ignored.iter().enumerate().map(|(idx, pkg_id)| {
                    let inst = state.find_installed_by_package_id(pkg_id).cloned();
                    let display_name = inst
                        .as_ref()
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|| pkg_id.clone());
                    let detail_meta = match inst.as_ref() {
                        Some(i) => match i.available_version.as_deref() {
                            Some(avail) if !avail.is_empty() && avail != i.installed_version => {
                                format!("{pkg_id} • v{} → v{avail} available", i.installed_version)
                            }
                            _ if !i.installed_version.is_empty() => {
                                format!("{pkg_id} • v{} installed", i.installed_version)
                            }
                            _ => pkg_id.clone(),
                        },
                        None => pkg_id.clone(),
                    };
                    let pkg_restore = pkg_id.clone();
                    let v_restore = view.clone();
                    let v_det = view.clone();

                    div()
                        .px_3()
                        .py_2()
                        .rounded(px(8.0))
                        .bg(cx.theme().secondary)
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .gap_2()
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
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(display_name),
                                                )
                                                .child(badge_pill(
                                                    "Ignored (All Updates)",
                                                    cx.theme().warning,
                                                    cx.theme().warning.opacity(0.16),
                                                ))
                                                .when(inst.is_none(), |b| {
                                                    b.child(badge_pill(
                                                        "Not installed",
                                                        cx.theme().muted_foreground,
                                                        cx.theme().popover,
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .truncate()
                                                .child(detail_meta),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .when_some(inst, |b, installed_app| {
                                            b.child(
                                                Button::new(SharedString::from(format!(
                                                    "{id_prefix}-ign-det-{idx}"
                                                )))
                                                .ghost()
                                                .xsmall()
                                                .label("Details")
                                                .tooltip("Open App Detail page")
                                                .on_click(move |_, _, cx| {
                                                    let inst = installed_app.clone();
                                                    v_det.update(cx, |app, cx| {
                                                        app.open_installed_app_detail(&inst, cx);
                                                    });
                                                }),
                                            )
                                        })
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "{id_prefix}-ign-restore-{idx}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::RotateCcw)
                                            .label("Restore")
                                            .tooltip("Re-enable update notifications and Updates list visibility")
                                            .on_click(move |_, _, cx| {
                                                let p = pkg_restore.clone();
                                                v_restore.update(cx, |app, cx| {
                                                    app.unignore_package(&p, cx);
                                                });
                                            }),
                                        ),
                                ),
                        )
                }))
                .children(skipped.iter().enumerate().map(|(idx, (pkg_id, ver))| {
                    let inst = state.find_installed_by_package_id(pkg_id).cloned();
                    let display_name = inst
                        .as_ref()
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|| pkg_id.clone());
                    let detail_meta = match inst.as_ref() {
                        Some(i) if !i.installed_version.is_empty() => {
                            format!("{pkg_id} • v{} installed", i.installed_version)
                        }
                        _ => pkg_id.clone(),
                    };
                    let pkg_clear = pkg_id.clone();
                    let ver_clear = ver.clone();
                    let v_clear = view.clone();
                    let v_det = view.clone();

                    div()
                        .px_3()
                        .py_2()
                        .rounded(px(8.0))
                        .bg(cx.theme().secondary)
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .gap_2()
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
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(display_name),
                                                )
                                                .child(badge_pill(
                                                    &format!("Skipped v{ver}"),
                                                    cx.theme().primary,
                                                    cx.theme().primary.opacity(0.14),
                                                ))
                                                .when(inst.is_none(), |b| {
                                                    b.child(badge_pill(
                                                        "Not installed",
                                                        cx.theme().muted_foreground,
                                                        cx.theme().popover,
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .truncate()
                                                .child(detail_meta),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .when_some(inst, |b, installed_app| {
                                            b.child(
                                                Button::new(SharedString::from(format!(
                                                    "{id_prefix}-skip-det-{idx}"
                                                )))
                                                .ghost()
                                                .xsmall()
                                                .label("Details")
                                                .tooltip("Open App Detail page")
                                                .on_click(move |_, _, cx| {
                                                    let inst = installed_app.clone();
                                                    v_det.update(cx, |app, cx| {
                                                        app.open_installed_app_detail(&inst, cx);
                                                    });
                                                }),
                                            )
                                        })
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "{id_prefix}-skip-clear-{idx}"
                                            )))
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::RotateCcw)
                                            .label("Unskip")
                                            .tooltip("Clear this skipped version so it reappears in Updates")
                                            .on_click(move |_, _, cx| {
                                                let p = pkg_clear.clone();
                                                let v = ver_clear.clone();
                                                v_clear.update(cx, |app, cx| {
                                                    app.unskip_version(&p, &v, cx);
                                                });
                                            }),
                                        ),
                                ),
                        )
                }))
                .into_any_element()
        })
}
