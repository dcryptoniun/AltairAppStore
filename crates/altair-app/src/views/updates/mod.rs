use crate::app::AltairApp;
use crate::components::{
    animate_pop_in, badge_pill, filter_chip_with_hint, loading_banner, sticky_page,
};
use crate::state::{AltairState, Screen, SelfUpdateStatus, SettingsTab, SourceScopeFilter};
use altair_core::{PackageSourceKind, UpdateMode};
use altair_pm::ProviderHealthState;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

mod rows;
mod suppressed;
pub(crate) use suppressed::render_suppressed_updates_card;

/// Screen 5: Updates & Auto-Update Center.
pub fn render_updates(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> impl IntoElement {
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
                                        .child(if all_updates.is_empty() {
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
                                        .child(state.t("updates-subtitle")),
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
                                            state.t("updates-checking")
                                        } else {
                                            state.t("updates-check-now")
                                        })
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
                                .when_some(state.scan_report.failed_summary(), |this, fail_msg| {
                                    this.child(badge_pill(
                                        &format!("Incomplete Scan ({fail_msg})"),
                                        cx.theme().danger,
                                        cx.theme().danger.opacity(0.16),
                                    ))
                                })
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
                                        let deferred = state.pending_self_update_after_queue && active_q > 0;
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
                                        .small()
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
                                        .outline()
                                        .small()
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
                                        .small()
                                        .icon(IconName::Settings)
                                        .label("Settings")
                                        .tooltip("Configure Auto-Update Policy and Smart Guards (ignored apps are in Settings → Ignore List)")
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
        // Incomplete / Failed Provider Alert with 1-click Retry & Health navigation
        .when_some(state.scan_report.failed_summary(), |this, fail_msg| {
            let v_rescan_fail = view.clone();
            let v_health = view.clone();
            this.child(
                div()
                    .px_4()
                    .py_2p5()
                    .rounded(px(12.0))
                    .bg(cx.theme().danger.opacity(0.08))
                    .border_1()
                    .border_color(cx.theme().danger.opacity(0.45))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!(
                                        "Incomplete provider scan ({fail_msg}) — previously scanned updates for healthy providers are preserved."
                                    )),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(
                                        Button::new("upd-retry-scan-btn")
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::RefreshCw)
                                            .disabled(state.scanning_inventory)
                                            .label("Rescan Providers")
                                            .on_click(move |_, _, cx| {
                                                v_rescan_fail.update(cx, |app, cx| {
                                                    app.refresh_installed_inventory(true, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("upd-provider-health-btn")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Settings)
                                            .label("Provider Health")
                                            .on_click(move |_, _, cx| {
                                                v_health.update(cx, |app, cx| {
                                                    app.state.settings_tab =
                                                        SettingsTab::PackagesHooks;
                                                    app.navigate(Screen::Settings, cx);
                                                });
                                            }),
                                    ),
                            ),
                    ),
            )
        })
        // Per-Provider Scan Health Strip & Filter
        .when(
            !state.scan_report.providers.is_empty() || state.settings.enable_github_releases,
            |this| {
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
                    div()
                        .px_4()
                        .py_2p5()
                        .rounded(px(12.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .flex_wrap()
                                        .items_center()
                                        .p_1()
                                        .rounded(px(10.0))
                                        .bg(cx.theme().secondary.opacity(0.45))
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .child(filter_chip_with_hint(
                                            "upd-prov-all",
                                            &format!("All Providers ({total_cnt})"),
                                            all_active,
                                            None,
                                            Some("Show pending updates across all enabled providers"),
                                            cx,
                                            move |_, cx| {
                                                v_all_prov.update(cx, |app, cx| {
                                                    app.state.update_provider_filter = None;
                                                    app.state.update_scope_filter =
                                                        SourceScopeFilter::All;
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
                                                            if app.state.update_scope_filter
                                                                == sc_flt
                                                            {
                                                                app.state.update_scope_filter =
                                                                    SourceScopeFilter::All;
                                                            } else {
                                                                app.state.update_scope_filter =
                                                                    sc_flt;
                                                                if let Some(p) = app
                                                                    .state
                                                                    .update_provider_filter
                                                                    && !sc_flt.matches(p)
                                                                {
                                                                    app.state
                                                                        .update_provider_filter =
                                                                        None;
                                                                }
                                                            }
                                                            cx.notify();
                                                        });
                                                    },
                                                )
                                            }),
                                        )
                                        .children(state.scan_report.providers.iter().filter(|e| {
                                            let is_dev = e.source.is_dev_tool();
                                            if e.inventory_state == ProviderHealthState::Disabled
                                                && e.update_count == 0
                                            {
                                                return false;
                                            }
                                            if is_dev
                                                && e.update_state == ProviderHealthState::Unavailable
                                                && e.update_count == 0
                                            {
                                                return false;
                                            }
                                            true
                                        }).map(|entry| {
                                            let prov_src = entry.source;
                                            let prov_cnt = all_updates
                                                .iter()
                                                .filter(|a| a.effective_update_source() == prov_src)
                                                .count();
                                            let active = state.update_provider_filter == Some(prov_src);
                                            let is_failed = entry.update_state == ProviderHealthState::ScanFailed
                                                || entry.inventory_state == ProviderHealthState::ScanFailed;
                                            let is_degraded = is_failed
                                                || matches!(
                                                    entry.update_state,
                                                    ProviderHealthState::Unavailable
                                                        | ProviderHealthState::OfflineSkipped
                                                );
                                            let chip_label = if is_failed {
                                                format!("{} ({prov_cnt}) • Failed", prov_src.display_name())
                                            } else if is_degraded {
                                                format!(
                                                    "{} ({prov_cnt}) • {}",
                                                    prov_src.display_name(),
                                                    entry.update_state.label()
                                                )
                                            } else {
                                                format!("{} ({prov_cnt})", prov_src.display_name())
                                            };
                                            let checked_suffix = entry
                                                .last_checked_hms
                                                .as_deref()
                                                .map(|t| format!(" @ {t}"))
                                                .unwrap_or_default();
                                            let tip = entry
                                                .error_summary
                                                .clone()
                                                .unwrap_or_else(|| {
                                                    format!(
                                                        "{}: {}{checked_suffix} (click to filter)",
                                                        entry.label,
                                                        entry.update_state.label()
                                                    )
                                                });
                                            let v_filt = view.clone();
                                            let v_retry = view.clone();
                                            let retrying = state.retrying_provider == Some(prov_src);
                                            h_flex()
                                                .gap_1()
                                                .items_center()
                                                .child(filter_chip_with_hint(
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
                                                .when(is_failed, |row| {
                                                    row.child(
                                                        Button::new(SharedString::from(format!(
                                                            "upd-retry-{prov_src:?}"
                                                        )))
                                                        .danger()
                                                        .outline()
                                                        .small()
                                                        .icon(IconName::RefreshCw)
                                                        .loading(retrying)
                                                        .tooltip(format!(
                                                            "Retry {} scan only",
                                                            prov_src.display_name()
                                                        ))
                                                        .on_click(move |_, _, cx| {
                                                            v_retry.update(cx, |app, cx| {
                                                                app.retry_provider_scan(prov_src, cx);
                                                            });
                                                        }),
                                                    )
                                                })
                                        }))
                                        .when(state.settings.enable_github_releases || gh_upd_count > 0, |row| {
                                            let v_gh_filt = view.clone();
                                            row.child(filter_chip_with_hint(
                                                "upd-prov-GitHub",
                                                &format!("GitHub Releases ({gh_upd_count})"),
                                                gh_filter_active,
                                                Some(IconName::Github),
                                                Some("Filter to pending updates delivered via GitHub Releases"),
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
                                        }),
                                )
                                .when(state.settings.enable_github_releases, |row| {
                                    row.child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .when_some(
                                                state.github_rate_limit_info.as_ref().filter(|info| {
                                                    // Hide active healthy PAT quota pill in Updates to keep the strip clean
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
                                                    .small()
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
                        ),
                )
            },
        )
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
            ))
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
                            .child(if !all_updates.is_empty() && updates.is_empty() {
                                "No pending updates match the selected provider filter. Click 'All Providers' above to view all updates."
                                    .to_string()
                            } else if suppressed_count > 0 {
                                format!(
                                    "No actionable updates detected ({suppressed_count} ignored or skipped item(s) hidden)."
                                )
                            } else {
                                "No pending updates detected across enabled providers. Click 'Check Now' to rescan installed packages."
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
        rows::render_update_rows(state, &updates, view.clone(), cx)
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

    sticky_page(
        "scroll-updates",
        state.effective_reduced_motion(),
        header,
        body,
        cx,
    )
}
