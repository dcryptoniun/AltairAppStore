use crate::app::AltairApp;
use crate::components::{
    EmptyState, EmptyStateTone, EmptyStateVariant, animate_pop_in, badge_pill,
    filter_chip_with_hint, format_task_status_label, loading_banner, skeleton_row_list,
    sticky_page,
};
use crate::state::{AltairState, Screen, SelfUpdateStatus, SettingsTab, SourceScopeFilter};
use altair_core::{PackageSourceKind, QueueTask, QueueTaskKind, UpdateMode};
use altair_pm::ProviderHealthState;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

mod rows;

/// Computes an auto-adjustable grid column count for `Package source health` cards
/// that fits `available_width_px` while ensuring every row has the same number of cards.
fn compute_balanced_provider_grid_cols(item_count: usize, available_width_px: f32) -> u16 {
    if item_count <= 1 {
        return 1;
    }
    let usable = available_width_px.max(220.0);
    // Reserve ~194px minimum per card + 8px grid gap so labels, badges, and counts remain legible.
    let max_fit = (((usable + 8.0) / 202.0).floor() as usize).clamp(1, 5);
    for cols in (1..=max_fit).rev() {
        if item_count.is_multiple_of(cols) {
            return cols as u16;
        }
    }
    1
}

/// Screen 5: Updates & Auto-Update Center.
pub fn render_updates(
    state: &AltairState,
    view: Entity<AltairApp>,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let all_updates = state.actionable_updates();
    let updates: Vec<_> = all_updates
        .iter()
        .copied()
        .filter(|app| {
            let eff = app.effective_update_source();
            state.update_scope_filter.matches(eff)
                && state.update_provider_filter.is_none_or(|prov| eff == prov)
        })
        .collect();
    let active_update_tasks: Vec<&QueueTask> = state
        .queue
        .iter()
        .filter(|t| t.status.is_active() && t.kind == QueueTaskKind::Update)
        .collect();
    let altair_self_active = matches!(state.self_update, SelfUpdateStatus::Downloading { .. })
        || state.pending_self_update_after_queue;
    let queued_updates_count = active_update_tasks.len()
        + usize::from(altair_self_active && active_update_tasks.is_empty());

    let skipped_self_count = state.skipped_self_updaters_count();
    let suppressed_count = state.suppressed_updates_count();
    let v_check = view.clone();
    let v_all = view.clone();
    let v_admin_all = view.clone();
    let v_guards = view.clone();
    let v_set = view.clone();
    let v_skip_self = view.clone();
    let v_manage_exclusions = view.clone();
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

    let show_policy_notice = !state.settings.update_policy_notice_dismissed
        && state.settings.update_mode == UpdateMode::Notify
        && !state.settings.is_auto_update_enabled();

    let header = v_flex()
        .gap_3()
        .w_full()
        .when(state.scanning_inventory, |this| {
            this.child(loading_banner(
                "Scanning enabled package managers, global developer tools, and linked GitHub releases...",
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
                                        .child(if all_updates.is_empty() && queued_updates_count > 0 {
                                            format!("{queued_updates_count} update(s) in Activity Queue")
                                        } else if all_updates.is_empty() {
                                            state.t("updates-all-up-to-date")
                                        } else {
                                            state.tf(
                                                "updates-available-heading",
                                                &[(
                                                    "count",
                                                    altair_core::FluentValue::from(
                                                        all_updates.len() as i64,
                                                    ),
                                                )],
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if all_updates.is_empty() && queued_updates_count > 0 {
                                            "Active updates move to Activity Queue so you can track live progress without list clutter.".to_string()
                                        } else {
                                            state.t("updates-subtitle")
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("upd-check")
                                        .outline()
                                        .icon(IconName::RefreshCw)
                                        .disabled(state.scanning_inventory)
                                        .label(state.t("updates-check-now"))
                                        .tooltip("Refresh enabled package managers and dev-tool upgrade lists right now")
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
                                        .map(|a| a.effective_package_id().to_string())
                                        .collect();
                                    this.child(
                                        Button::new("upd-sel-all")
                                            .outline()
                                            .small()
                                            .icon(IconName::Check)
                                            .label(state.t("action-select-all"))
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
                                            .label(state.tf(
                                                "updates-update-all",
                                                &[(
                                                    "count",
                                                    altair_core::FluentValue::from(
                                                        updates.len() as i64,
                                                    ),
                                                )],
                                            ))
                                            .tooltip("Preview all pending updates (scope, UAC, conflicts) before queueing")
                                            .on_click(move |_, _, cx| {
                                                v_all.update(cx, |app, cx| {
                                                    app.open_update_plan_all(cx)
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
                .py_2p5()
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
                                    let skipped_list = state.skipped_self_updaters_summary();
                                    let label = if skipped_list.len() == 1 {
                                        format!("1 self-updater skipped: {}", skipped_list[0])
                                    } else {
                                        format!(
                                            "{skipped_self_count} self-updater(s) skipped: {}",
                                            skipped_list.join(", ")
                                        )
                                    };
                                    this.child(badge_pill(
                                        &label,
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.14),
                                    ))
                                })
                                .when(
                                    skipped_self_count > 0
                                        || matches!(
                                            state.self_update,
                                            SelfUpdateStatus::Available(_)
                                                | SelfUpdateStatus::Downloading { .. }
                                                | SelfUpdateStatus::ReadyToInstall { .. }
                                        ),
                                    |this| {
                                        let v_self = view.clone();
                                        let is_scoop_channel =
                                            altair_pm::current_altair_install_channel(
                                                state.paths.is_portable,
                                            ) == altair_pm::AltairInstallChannel::Scoop;
                                        let active_q = state.active_queue_count();
                                        let deferred =
                                            state.pending_self_update_after_queue && active_q > 0;
                                        let (btn_lbl, tip, is_checking, is_ready) =
                                            match &state.self_update {
                                                SelfUpdateStatus::Checking => (
                                                    "Checking Altair...".to_string(),
                                                    "Checking GitHub Releases for a newer Altair version",
                                                    true,
                                                    false,
                                                ),
                                                SelfUpdateStatus::Downloading { percent, .. } => (
                                                    format!("Updating Altair ({percent:.0}%)"),
                                                    "Downloading & verifying Altair update",
                                                    true,
                                                    false,
                                                ),
                                                _ if deferred => (
                                                    format!("Cancel Auto-Restart ({active_q} queued)"),
                                                    "Altair update will run automatically after active queue tasks finish — click to cancel",
                                                    false,
                                                    false,
                                                ),
                                                SelfUpdateStatus::Available(rel)
                                                    if is_scoop_channel && active_q > 0 =>
                                                {
                                                    (
                                                        format!(
                                                            "Queue Scoop Update ({})",
                                                            rel.tag_name
                                                        ),
                                                        "Wait for active queue tasks to finish, then run `scoop update altair` and relaunch",
                                                        false,
                                                        true,
                                                    )
                                                }
                                                SelfUpdateStatus::Available(rel)
                                                    if is_scoop_channel =>
                                                {
                                                    (
                                                        format!(
                                                            "Update Altair {} via Scoop",
                                                            rel.tag_name
                                                        ),
                                                        "Close Altair, run `scoop update altair`, and relaunch cleanly",
                                                        false,
                                                        true,
                                                    )
                                                }
                                                SelfUpdateStatus::Available(rel) => (
                                                    format!("Download Altair {}", rel.tag_name),
                                                    "Download and SHA-256 verify Altair's self-update package",
                                                    false,
                                                    true,
                                                ),
                                                SelfUpdateStatus::ReadyToInstall { release, .. }
                                                    if active_q > 0 =>
                                                {
                                                    (
                                                        format!("Queue Restart v{}", release.version),
                                                        "Install verified Altair update & relaunch automatically once active queue tasks finish",
                                                        false,
                                                        true,
                                                    )
                                                }
                                                SelfUpdateStatus::ReadyToInstall { release, .. } => (
                                                    format!("Install Altair v{}", release.version),
                                                    "Install verified Altair update and relaunch",
                                                    false,
                                                    true,
                                                ),
                                                SelfUpdateStatus::UpToDate
                                                | SelfUpdateStatus::Idle
                                                | SelfUpdateStatus::Failed(_) => (
                                                    "Check Altair Update".to_string(),
                                                    "Check GitHub Releases directly via Altair's SHA-256 self-updater",
                                                    false,
                                                    false,
                                                ),
                                            };
                                        let btn = Button::new("upd-self-update-btn")
                                            .small()
                                            .icon(if deferred {
                                                IconName::X
                                            } else {
                                                IconName::Download
                                            })
                                            .loading(is_checking)
                                            .label(btn_lbl)
                                            .tooltip(tip)
                                            .on_click(move |_, window, cx| {
                                                v_self.update(cx, |app, cx| {
                                                    if app.state.pending_self_update_after_queue
                                                        && app.state.has_active_queue_tasks()
                                                    {
                                                        app.cancel_deferred_self_update(cx);
                                                        return;
                                                    }
                                                    match app.state.self_update.clone() {
                                                        SelfUpdateStatus::Available(_)
                                                            if altair_pm::current_altair_install_channel(
                                                                app.state.paths.is_portable,
                                                            ) == altair_pm::AltairInstallChannel::Scoop =>
                                                        {
                                                            app.apply_self_update_and_restart(
                                                                window, cx,
                                                            );
                                                        }
                                                        SelfUpdateStatus::Available(rel) => {
                                                            app.start_self_update_download(rel, cx);
                                                        }
                                                        SelfUpdateStatus::ReadyToInstall { .. } => {
                                                            app.apply_self_update_and_restart(window, cx);
                                                        }
                                                        _ => {
                                                            app.check_for_self_update(true, cx);
                                                        }
                                                    }
                                                });
                                            });
                                        this.child(if is_ready { btn.primary() } else { btn.outline() })
                                    },
                                )
                                .when(suppressed_count > 0, |this| {
                                    this.child(
                                        Button::new("upd-manage-exclusions")
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::EyeOff)
                                            .label(format!(
                                                "{suppressed_count} excluded · Manage exclusions"
                                            ))
                                            .tooltip("Open Library → Ignore List to review or restore ignored apps and skipped versions")
                                            .on_click(move |_, _, cx| {
                                                v_manage_exclusions.update(cx, |app, cx| {
                                                    app.open_ignore_list_in_library(cx);
                                                });
                                            }),
                                    )
                                }),
                        )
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
                                )
                                .child(
                                    Button::new("upd-recheck-guards")
                                        .outline()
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
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::Settings)
                                        .label("Settings")
                                        .tooltip("Configure Auto-Update Policy and Smart Guards (exclusions live in Library → Ignore List)")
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
        // Lighter Provider & Scope Filter Strip (shows active / non-zero / failed providers)
        .when(!all_updates.is_empty() || state.update_provider_filter.is_some() || state.settings.enable_github_releases, |this| {
            let v_all_prov = view.clone();
            let v_gh_all = view.clone();
            let all_active = state.update_provider_filter.is_none()
                && state.update_scope_filter == SourceScopeFilter::All;
            let total_cnt = all_updates.len();
            let gh_upd_count = all_updates
                .iter()
                .filter(|a| a.effective_update_source() == PackageSourceKind::GitHub)
                .count();
            let gh_filter_active = state.update_provider_filter == Some(PackageSourceKind::GitHub);
            this.child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .flex_wrap()
                            .items_center()
                            .child(filter_chip_with_hint(
                                "upd-prov-all",
                                &format!("All ({total_cnt})"),
                                all_active,
                                None,
                                Some("Show pending updates across all enabled providers"),
                                cx,
                                move |_, cx| {
                                    v_all_prov.update(cx, |app, cx| {
                                        app.state.update_provider_filter = None;
                                        app.state.update_scope_filter = SourceScopeFilter::All;
                                        cx.notify();
                                    });
                                },
                            ))
                            .children(
                                [
                                    (
                                        SourceScopeFilter::Desktop,
                                        "Desktop & Store",
                                        "Filter pending updates to WinGet, Store, Scoop, Chocolatey, and GitHub",
                                    ),
                                    (
                                        SourceScopeFilter::DevTools,
                                        "Dev Tools",
                                        "Filter pending updates to global developer toolchains",
                                    ),
                                ]
                                .into_iter()
                                .map(|(sc_flt, lbl, hint)| {
                                    let v_sc = view.clone();
                                    filter_chip_with_hint(
                                        &format!("upd-scope-{sc_flt:?}"),
                                        lbl,
                                        state.update_scope_filter == sc_flt,
                                        None,
                                        Some(hint),
                                        cx,
                                        move |_, cx| {
                                            v_sc.update(cx, |app, cx| {
                                                if app.state.update_scope_filter == sc_flt {
                                                    app.state.update_scope_filter =
                                                        SourceScopeFilter::All;
                                                } else {
                                                    app.state.update_scope_filter = sc_flt;
                                                    if let Some(p) = app.state.update_provider_filter
                                                        && !sc_flt.matches(p)
                                                    {
                                                        app.state.update_provider_filter = None;
                                                    }
                                                }
                                                cx.notify();
                                            });
                                        },
                                    )
                                }),
                            )
                            .children(state.scan_report.providers.iter().filter_map(|entry| {
                                let prov_src = entry.source;
                                // GitHub Releases has a dedicated icon chip immediately below so it is never shown twice.
                                if prov_src == PackageSourceKind::GitHub {
                                    return None;
                                }
                                let prov_cnt = all_updates
                                    .iter()
                                    .filter(|a| a.effective_update_source() == prov_src)
                                    .count();
                                let active = state.update_provider_filter == Some(prov_src);
                                let is_failed = entry.update_state == ProviderHealthState::ScanFailed
                                    || entry.inventory_state == ProviderHealthState::ScanFailed;
                                if prov_cnt == 0 && !active && !is_failed {
                                    return None;
                                }
                                let chip_label = if is_failed {
                                    format!("{} ({prov_cnt}) • Failed", prov_src.display_name())
                                } else {
                                    format!("{} ({prov_cnt})", prov_src.display_name())
                                };
                                let tip = entry.error_summary.clone().unwrap_or_else(|| {
                                    format!(
                                        "{}: {} (click to filter)",
                                        entry.label,
                                        entry.update_state.label()
                                    )
                                });
                                let v_filt = view.clone();
                                Some(filter_chip_with_hint(
                                    &format!("upd-prov-{prov_src:?}"),
                                    &chip_label,
                                    active,
                                    None,
                                    Some(&tip),
                                    cx,
                                    move |_, cx| {
                                        v_filt.update(cx, |app, cx| {
                                            app.state.update_provider_filter =
                                                if active { None } else { Some(prov_src) };
                                            cx.notify();
                                        });
                                    },
                                ))
                            }))
                            .when(
                                {
                                    let gh_failed = state.scan_report.providers.iter().any(|e| {
                                        e.source == PackageSourceKind::GitHub
                                            && (e.update_state == ProviderHealthState::ScanFailed
                                                || e.inventory_state
                                                    == ProviderHealthState::ScanFailed)
                                    });
                                    gh_upd_count > 0 || gh_filter_active || gh_failed
                                },
                                |row| {
                                    let gh_entry = state
                                        .scan_report
                                        .providers
                                        .iter()
                                        .find(|e| e.source == PackageSourceKind::GitHub);
                                    let gh_failed = gh_entry.is_some_and(|e| {
                                        e.update_state == ProviderHealthState::ScanFailed
                                            || e.inventory_state == ProviderHealthState::ScanFailed
                                    });
                                    let chip_label = if gh_failed {
                                        format!("GitHub Releases ({gh_upd_count}) • Failed")
                                    } else {
                                        format!("GitHub Releases ({gh_upd_count})")
                                    };
                                    let tip = gh_entry
                                        .and_then(|e| e.error_summary.clone())
                                        .unwrap_or_else(|| {
                                            "Filter to pending updates delivered via GitHub Releases"
                                                .to_string()
                                        });
                                    let v_gh_filt = view.clone();
                                    row.child(filter_chip_with_hint(
                                        "upd-prov-GitHub",
                                        &chip_label,
                                        gh_filter_active,
                                        Some(IconName::Github),
                                        Some(&tip),
                                        cx,
                                        move |_, cx| {
                                            v_gh_filt.update(cx, |app, cx| {
                                                app.state.update_provider_filter =
                                                    if gh_filter_active {
                                                        None
                                                    } else {
                                                        Some(PackageSourceKind::GitHub)
                                                    };
                                                cx.notify();
                                            });
                                        },
                                    ))
                                },
                            ),
                    )
                    .when(state.settings.enable_github_releases, |row| {
                        row.child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .when_some(
                                    state.github_rate_limit_info.as_ref().filter(|info| {
                                        !(info.contains("(PAT active")
                                            && !info.starts_with("PAT invalid")
                                            && !info.starts_with("0/"))
                                    }),
                                    |b, info| {
                                        let (fg, bg) = if info.starts_with("PAT invalid") {
                                            (cx.theme().danger, cx.theme().danger.opacity(0.16))
                                        } else if info.contains("(PAT active") {
                                            (cx.theme().success, cx.theme().success.opacity(0.16))
                                        } else {
                                            (cx.theme().muted_foreground, cx.theme().secondary)
                                        };
                                        b.child(badge_pill(info, fg, bg))
                                    },
                                )
                                .child(
                                    Button::new("upd-check-gh-all")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::RefreshCw)
                                        .loading(state.checking_all_github_repos)
                                        .label(if state.checking_all_github_repos {
                                            "Checking GitHub..."
                                        } else {
                                            "Check GitHub Releases"
                                        })
                                        .tooltip("Force-refresh linked GitHub & AltairPortable release checks")
                                        .on_click(move |_, _, cx| {
                                            v_gh_all.update(cx, |app, cx| {
                                                app.check_custom_github_updates_with_options(true, cx);
                                            });
                                        }),
                                ),
                        )
                    }),
            )
        })
        .when(!state.selected_update_ids.is_empty(), |this| {
            let count = state.selected_update_ids.len();
            let v_upd_sel = view.clone();
            let v_ign_sel = view.clone();
            let v_clr_sel = view.clone();
            this.child(animate_pop_in(
                "upd-sel-bar-anim",
                state.effective_reduced_motion(),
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
                            .tooltip("Review selected updates (scope, UAC, conflicts) before queueing")
                            .on_click(move |_, _, cx| {
                                v_upd_sel.update(cx, |app, cx| {
                                    app.open_update_plan_selected(cx);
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
                            .outline()
                            .xsmall()
                            .label("Clear")
                            .on_click(move |_, _, cx| {
                                v_clr_sel.update(cx, |app, cx| {
                                    app.state.selected_update_ids.clear();
                                    cx.notify();
                                });
                            }),
                    ),
            ))
        });

    // Queue Handoff Confirmation Banner (when updates are queued/running in Activity Queue)
    let queue_handoff_banner: Option<AnyElement> = if !active_update_tasks.is_empty()
        || altair_self_active
    {
        let v_open_q = view.clone();
        let preview_parts: Vec<String> = active_update_tasks
            .iter()
            .take(3)
            .map(|t| format!("{} ({})", t.app_name, format_task_status_label(t)))
            .collect();
        let extra = active_update_tasks
            .len()
            .saturating_sub(preview_parts.len());
        let mut summary_names = preview_parts.join(", ");
        if extra > 0 {
            summary_names.push_str(&format!(" +{extra} more"));
        }
        if altair_self_active {
            let altair_note = if state.pending_self_update_after_queue {
                "Altair Self-Update (Waiting for queue)"
            } else {
                "Altair Self-Update (Downloading)"
            };
            if summary_names.is_empty() {
                summary_names = altair_note.to_string();
            } else {
                summary_names.push_str(&format!(", {altair_note}"));
            }
        }
        Some(animate_pop_in(
                "upd-queue-handoff-anim",
                state.effective_reduced_motion(),
                div()
                    .px_4()
                    .py_3()
                    .rounded(px(12.0))
                    .bg(cx.theme().primary.opacity(0.12))
                    .border_1()
                    .border_color(cx.theme().primary.opacity(0.4))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_2p5()
                            .child(
                                h_flex()
                                    .gap_2p5()
                                    .items_center()
                                    .flex_1()
                                    .min_w(px(220.0))
                                    .child(
                                        Spinner::new()
                                            .icon(IconName::LoaderCircle)
                                            .small()
                                            .color(cx.theme().primary),
                                    )
                                    .child(
                                        v_flex()
                                            .gap_0p5()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(format!(
                                                        "{queued_updates_count} update(s) moved to Activity Queue: {summary_names}"
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Updating apps are hidden from this page while active — track live download and install progress in Activity Queue."),
                                            ),
                                    ),
                            )
                            .child(
                                Button::new("upd-open-queue-btn")
                                    .primary()
                                    .small()
                                    .icon(IconName::Inbox)
                                    .label("Open Activity Queue")
                                    .tooltip("View live download and install progress in Activity Queue")
                                    .on_click(move |_, _, cx| {
                                        v_open_q.update(cx, |app, cx| {
                                            app.navigate(Screen::Queue, cx);
                                        });
                                    }),
                            ),
                    ),
            ))
    } else {
        None
    };

    // First-run Update-Policy Clarity Notice (P1-B)
    let policy_notice_card: Option<AnyElement> = if show_policy_notice {
        let v_dismiss = view.clone();
        let v_open_set = view.clone();
        Some(
            div()
                .px_4()
                .py_3()
                .rounded(px(12.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().primary.opacity(0.35))
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_2p5()
                                .items_start()
                                .flex_1()
                                .min_w(px(260.0))
                                .child(
                                    div()
                                        .pt(px(2.0))
                                        .text_color(cx.theme().primary)
                                        .child(Icon::new(IconName::Info).small()),
                                )
                                .child(
                                    v_flex()
                                        .gap_0p5()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child("How updates work by default (Notify Me)"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("Altair detects available updates automatically, and uses Notify Me on fresh installs so you can review changes before anything is queued. Automatic updates can be enabled anytime in Settings, while pins, ignored apps, skipped versions, self-updaters, and Smart Guards stay respected."),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .flex_shrink_0()
                                .child(
                                    Button::new("upd-policy-settings")
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::Settings)
                                        .label("Auto-Update Settings")
                                        .on_click(move |_, _, cx| {
                                            v_open_set.update(cx, |app, cx| {
                                                app.state.settings_tab =
                                                    SettingsTab::UpdatesGuards;
                                                app.navigate(Screen::Settings, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("upd-policy-dismiss")
                                        .primary()
                                        .xsmall()
                                        .label("Got it")
                                        .on_click(move |_, _, cx| {
                                            v_dismiss.update(cx, |app, cx| {
                                                app.dismiss_update_policy_notice(cx);
                                            });
                                        }),
                                ),
                        ),
                )
                .into_any_element(),
        )
    } else {
        None
    };

    // Collapsible Provider Health Disclosure (P1-A)
    let provider_health_card: Option<AnyElement> = if !state.scan_report.providers.is_empty() {
        let checked_entries: Vec<_> = state
            .scan_report
            .providers
            .iter()
            .filter(|e| {
                !(e.inventory_state == ProviderHealthState::Disabled
                    && e.update_state == ProviderHealthState::Disabled)
            })
            .collect();
        let disabled_entries_count = state
            .scan_report
            .providers
            .len()
            .saturating_sub(checked_entries.len());
        let failed_entries_count = checked_entries
            .iter()
            .filter(|e| {
                e.update_state == ProviderHealthState::ScanFailed
                    || e.inventory_state == ProviderHealthState::ScanFailed
            })
            .count();
        let degraded_entries_count = checked_entries
            .iter()
            .filter(|e| {
                matches!(
                    e.update_state,
                    ProviderHealthState::Unavailable | ProviderHealthState::OfflineSkipped
                ) || matches!(
                    e.inventory_state,
                    ProviderHealthState::Unavailable | ProviderHealthState::OfflineSkipped
                )
            })
            .count();
        let operational_count = checked_entries
            .len()
            .saturating_sub(failed_entries_count + degraded_entries_count);
        let status_text = if failed_entries_count > 0 {
            format!(
                "{failed_entries_count} failed · {operational_count}/{} operational",
                checked_entries.len()
            )
        } else if degraded_entries_count > 0 {
            format!(
                "{degraded_entries_count} unavailable/offline · {operational_count}/{} operational",
                checked_entries.len()
            )
        } else {
            "All operational".to_string()
        };
        let (status_color, border_color) = if failed_entries_count > 0 {
            (cx.theme().danger, cx.theme().danger.opacity(0.5))
        } else if degraded_entries_count > 0 {
            (cx.theme().warning, cx.theme().warning.opacity(0.5))
        } else {
            (cx.theme().success, cx.theme().border)
        };
        let expanded = state.updates_health_expanded;
        let sidebar_width = if state.settings.sidebar_collapsed {
            48.0
        } else {
            220.0
        };
        let available_health_width =
            (window.viewport_size().width.as_f32() - sidebar_width - 80.0).max(220.0);
        let grid_cols = compute_balanced_provider_grid_cols(
            state.scan_report.providers.len(),
            available_health_width,
        );
        let v_toggle_health = view.clone();
        let v_rescan_health = view.clone();
        let v_health_settings = view.clone();

        Some(
                div()
                    .px_4()
                    .py_2p5()
                    .rounded(px(12.0))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(border_color)
                    .child(
                        v_flex()
                            .gap_2p5()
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
                                                    .w(px(8.0))
                                                    .h(px(8.0))
                                                    .rounded_full()
                                                    .bg(status_color),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().foreground)
                                                    .child(format!(
                                                        "Package source health · {} providers checked",
                                                        checked_entries.len()
                                                    )),
                                            )
                                            .child(badge_pill(
                                                &status_text,
                                                status_color,
                                                status_color.opacity(0.14),
                                            ))
                                            .when(disabled_entries_count > 0, |this| {
                                                this.child(badge_pill(
                                                    &format!("{disabled_entries_count} disabled"),
                                                    cx.theme().muted_foreground,
                                                    cx.theme().secondary,
                                                ))
                                            })
                                            .when(failed_entries_count > 0, |this| {
                                                this.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("Previously scanned updates for healthy providers are preserved."),
                                                )
                                            }),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .items_center()
                                            .when(failed_entries_count > 0, |this| {
                                                this.child(
                                                    Button::new("upd-health-rescan")
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::RefreshCw)
                                                        .disabled(state.scanning_inventory)
                                                        .label("Rescan Providers")
                                                        .on_click(move |_, _, cx| {
                                                            v_rescan_health.update(cx, |app, cx| {
                                                                app.refresh_installed_inventory(
                                                                    true, cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                            })
                                            .child(
                                                Button::new("upd-health-toggle")
                                                    .outline()
                                                    .xsmall()
                                                    .icon(if expanded {
                                                        IconName::ChevronDown
                                                    } else {
                                                        IconName::ChevronRight
                                                    })
                                                    .label(if expanded {
                                                        "Hide details"
                                                    } else {
                                                        "View details"
                                                    })
                                                    .on_click(move |_, _, cx| {
                                                        v_toggle_health.update(cx, |app, cx| {
                                                            app.state.updates_health_expanded =
                                                                !app.state.updates_health_expanded;
                                                            cx.notify();
                                                        });
                                                    }),
                                            ),
                                    ),
                            )
                            .when(expanded, |this| {
                                this.child(
                                    v_flex()
                                        .gap_2()
                                        .pt_1p5()
                                        .border_t_1()
                                        .border_color(cx.theme().border.opacity(0.6))
                                        .child(
                                            div()
                                                .grid()
                                                .grid_cols(grid_cols)
                                                .gap_2()
                                                .w_full()
                                                .children(state.scan_report.providers.iter().map(|entry| {
                                            let prov_src = entry.source;
                                            let worst_state = if entry.update_state
                                                == ProviderHealthState::ScanFailed
                                                || entry.inventory_state
                                                    == ProviderHealthState::ScanFailed
                                            {
                                                ProviderHealthState::ScanFailed
                                            } else if entry.update_state
                                                == ProviderHealthState::OfflineSkipped
                                                || entry.inventory_state
                                                    == ProviderHealthState::OfflineSkipped
                                            {
                                                ProviderHealthState::OfflineSkipped
                                            } else if entry.update_state
                                                == ProviderHealthState::Unavailable
                                                || entry.inventory_state
                                                    == ProviderHealthState::Unavailable
                                            {
                                                ProviderHealthState::Unavailable
                                            } else if entry.inventory_state
                                                == ProviderHealthState::Disabled
                                            {
                                                ProviderHealthState::Disabled
                                            } else {
                                                entry.update_state
                                            };
                                            let badge_color = match worst_state {
                                                ProviderHealthState::Ready => cx.theme().success,
                                                ProviderHealthState::ScanFailed => cx.theme().danger,
                                                ProviderHealthState::Unavailable
                                                | ProviderHealthState::OfflineSkipped => {
                                                    cx.theme().warning
                                                }
                                                ProviderHealthState::Disabled
                                                | ProviderHealthState::NotScanned => {
                                                    cx.theme().muted_foreground
                                                }
                                            };
                                            let freshness = entry.freshness_label();
                                            let detail_line = entry
                                                .error_summary
                                                .clone()
                                                .map(|err| format!("{err} • {freshness}"))
                                                .unwrap_or_else(|| {
                                                    format!(
                                                        "{} installed • {} update(s) • {freshness}",
                                                        entry.inventory_count, entry.update_count
                                                    )
                                                });
                                            let retrying = state.retrying_provider == Some(prov_src);
                                            let can_retry = worst_state
                                                == ProviderHealthState::ScanFailed
                                                && prov_src != PackageSourceKind::GitHub;
                                            let v_retry = view.clone();

                                            h_flex()
                                                .w_full()
                                                .h_full()
                                                .min_w_0()
                                                .justify_between()
                                                .items_center()
                                                .gap_2()
                                                .px_3()
                                                .py_2()
                                                .rounded(px(8.0))
                                                .bg(cx.theme().secondary.opacity(0.65))
                                                .border_1()
                                                .border_color(cx.theme().border.opacity(0.4))
                                                .child(
                                                    v_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .gap_0p5()
                                                        .child(
                                                            h_flex()
                                                                .gap_1p5()
                                                                .items_center()
                                                                .justify_between()
                                                                .min_w_0()
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_semibold()
                                                                        .text_color(cx.theme().foreground)
                                                                        .truncate()
                                                                        .child(entry.label.clone()),
                                                                )
                                                                .child(badge_pill(
                                                                    worst_state.label(),
                                                                    badge_color,
                                                                    badge_color.opacity(0.16),
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .truncate()
                                                                .child(detail_line),
                                                        ),
                                                )
                                                .when(can_retry, |row| {
                                                    row.child(
                                                        Button::new(SharedString::from(format!(
                                                            "upd-health-retry-{prov_src:?}"
                                                        )))
                                                        .danger()
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::RefreshCw)
                                                        .loading(retrying)
                                                        .label("Retry")
                                                        .on_click(move |_, _, cx| {
                                                            v_retry.update(cx, |app, cx| {
                                                                app.retry_provider_scan(
                                                                    prov_src, cx,
                                                                );
                                                            });
                                                        }),
                                                    )
                                                })
                                        })),
                                        )
                                        .child(
                                            h_flex()
                                                .justify_end()
                                                .pt_0p5()
                                                .child(
                                                    Button::new("upd-health-open-pkgs")
                                                        .outline()
                                                        .xsmall()
                                                        .icon(IconName::Settings)
                                                        .label("Configure Sources & Dependencies")
                                                        .on_click(move |_, _, cx| {
                                                            v_health_settings.update(cx, |app, cx| {
                                                                app.state.settings_tab =
                                                                    SettingsTab::PackagesHooks;
                                                                app.navigate(Screen::Settings, cx);
                                                            });
                                                        }),
                                                ),
                                        ),
                                )
                            }),
                    )
                    .into_any_element(),
            )
    } else {
        None
    };

    // Update rows or contextual empty / loading / failure state
    let reduced_motion = state.effective_reduced_motion();
    let has_provider_failures = state.scan_report.providers.iter().any(|e| {
        e.update_state == ProviderHealthState::ScanFailed
            || e.inventory_state == ProviderHealthState::ScanFailed
    });
    let has_handoff_banner = queue_handoff_banner.is_some();
    let update_list = if updates.is_empty() {
        if !all_updates.is_empty() {
            let v_reset = view.clone();
            EmptyState::new(
                "upd-empty-filtered",
                IconName::FunnelX,
                state.t("empty-filtered-title"),
                state.t("empty-updates-filtered-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Neutral)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-show-all")
                    .outline()
                    .small()
                    .label(state.t("empty-updates-filtered-cta"))
                    .on_click(move |_, _, cx| {
                        v_reset.update(cx, |app, cx| {
                            app.state.update_provider_filter = None;
                            app.state.update_scope_filter = SourceScopeFilter::All;
                            cx.notify();
                        });
                    }),
            )
            .render(cx)
        } else if queued_updates_count > 0 && has_handoff_banner {
            // Single unified handoff panel is already rendered above; avoid duplicate Queue CTA.
            div().into_any_element()
        } else if queued_updates_count > 0 {
            let v_open_q = view.clone();
            EmptyState::new(
                "upd-empty-queued",
                IconName::ListChecks,
                state.t("empty-updates-queued-title"),
                state.t("empty-updates-queued-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Primary)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-open-queue")
                    .primary()
                    .small()
                    .icon(IconName::Inbox)
                    .label(state.t("empty-updates-queued-cta"))
                    .on_click(move |_, _, cx| {
                        v_open_q.update(cx, |app, cx| {
                            app.navigate(Screen::Queue, cx);
                        });
                    }),
            )
            .render(cx)
        } else if state.scanning_inventory && state.scan_report.providers.is_empty() {
            skeleton_row_list("upd-skel", 6, 70.0, reduced_motion, cx).into_any_element()
        } else if !state.is_effective_online() {
            EmptyState::new(
                "upd-empty-offline",
                IconName::WifiOff,
                state.t("empty-offline-title"),
                state.t("empty-offline-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Warning)
            .reduced_motion(reduced_motion)
            .render(cx)
        } else if has_provider_failures {
            let v_retry_scan = view.clone();
            EmptyState::new(
                "upd-empty-scan-failed",
                IconName::TriangleAlert,
                state.t("empty-scan-failed-title"),
                state.t("empty-scan-failed-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Danger)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-retry-scan")
                    .outline()
                    .small()
                    .icon(IconName::RefreshCw)
                    .disabled(state.scanning_inventory)
                    .label(state.t("empty-scan-failed-cta"))
                    .on_click(move |_, _, cx| {
                        v_retry_scan.update(cx, |app, cx| {
                            app.refresh_installed_inventory(true, cx);
                        });
                    }),
            )
            .render(cx)
        } else if suppressed_count > 0 {
            let v_open_ign = view.clone();
            EmptyState::new(
                "upd-empty-suppressed",
                IconName::EyeOff,
                state.t("empty-updates-suppressed-title"),
                state.tf(
                    "empty-updates-suppressed-desc",
                    &[(
                        "count",
                        altair_core::FluentValue::from(suppressed_count as i64),
                    )],
                ),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Neutral)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-manage-ign")
                    .outline()
                    .small()
                    .icon(IconName::EyeOff)
                    .label(state.tf(
                        "empty-updates-suppressed-cta",
                        &[(
                            "count",
                            altair_core::FluentValue::from(suppressed_count as i64),
                        )],
                    ))
                    .tooltip("Open Library → Ignore List to review or restore excluded updates")
                    .on_click(move |_, _, cx| {
                        v_open_ign.update(cx, |app, cx| {
                            app.open_ignore_list_in_library(cx);
                        });
                    }),
            )
            .render(cx)
        } else {
            let v_recheck = view.clone();
            EmptyState::new(
                "upd-empty-clean",
                IconName::CircleCheck,
                state.t("empty-updates-clean-title"),
                state.t("empty-updates-clean-desc"),
            )
            .variant(EmptyStateVariant::Page)
            .tone(EmptyStateTone::Success)
            .reduced_motion(reduced_motion)
            .action(
                Button::new("upd-empty-check")
                    .outline()
                    .small()
                    .icon(IconName::RefreshCw)
                    .disabled(state.scanning_inventory)
                    .label(state.t("empty-updates-clean-cta"))
                    .on_click(move |_, _, cx| {
                        v_recheck.update(cx, |app, cx| {
                            app.refresh_installed_inventory(true, cx);
                        });
                    }),
            )
            .render(cx)
        }
    } else {
        rows::render_update_rows(state, &updates, view.clone(), cx)
    };

    let body = v_flex()
        .gap_3()
        .flex_1()
        .w_full()
        .when_some(queue_handoff_banner, |this, el| this.child(el))
        .when_some(policy_notice_card, |this, el| this.child(el))
        .when_some(provider_health_card, |this, el| this.child(el))
        .child(update_list);

    sticky_page(
        "scroll-updates",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::compute_balanced_provider_grid_cols;

    #[test]
    fn provider_health_grid_always_produces_equal_rows() {
        for count in [1_usize, 4, 6, 8, 9, 10, 12, 15, 16] {
            for width in [320.0_f32, 600.0, 940.0, 1180.0, 1620.0] {
                let cols = compute_balanced_provider_grid_cols(count, width) as usize;
                assert!((1..=5).contains(&cols));
                assert_eq!(
                    count % cols,
                    0,
                    "count={count} width={width} picked cols={cols} with uneven last row"
                );
            }
        }
    }

    #[test]
    fn provider_health_grid_scales_up_with_width_for_fifteen_sources() {
        assert_eq!(compute_balanced_provider_grid_cols(15, 360.0), 1);
        assert_eq!(compute_balanced_provider_grid_cols(15, 620.0), 3);
        assert_eq!(compute_balanced_provider_grid_cols(15, 940.0), 3);
        assert_eq!(compute_balanced_provider_grid_cols(15, 1160.0), 5);
    }
}
