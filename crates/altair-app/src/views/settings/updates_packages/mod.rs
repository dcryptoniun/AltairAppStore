use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::state::Screen;
use altair_core::{SelfUpdateMode, UpdateMode, UpdateSchedule};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use super::{field_label, settings_section, toggle_row};

mod hooks_workbench;
mod install_defaults;
mod network_catalog;
mod packages_hooks;
mod providers;
mod storage;
mod storage_locations;
pub(super) use packages_hooks::render_packages_hooks_tab;

pub(super) fn render_updates_guards_tab(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let state = &app_root.state;
    let s = &state.settings;
    let g = &state.guard_status;
    let power_lbl = match (g.on_ac_power, g.battery_percent) {
        (true, Some(p)) => format!("Power: AC ({p}%)"),
        (true, None) => "Power: AC".to_string(),
        (false, Some(p)) => format!("Power: Battery {p}%"),
        (false, None) => "Power: Battery".to_string(),
    };
    let net_lbl = if g.is_metered_network {
        "Network: Metered"
    } else {
        "Network: Unrestricted"
    };
    let fs_lbl = if g.is_gaming_or_fullscreen {
        "Fullscreen: Active"
    } else {
        "Fullscreen: Idle"
    };
    let v_chk = view.clone();

    v_flex().gap_4().w_full().child(settings_section(
        &state.t("settings-updates-section"),
        v_flex()
            .gap_3()
            .child(toggle_row(
                "upd-auto-on-detect",
                &state.t("settings-auto-update-detect"),
                s.is_auto_update_enabled(),
                Some("Off by default (Notify Me). When enabled, queues non-running updates automatically as soon as detected (respects Smart Guards, pinned/ignored apps, and Skip self-updating)."),
                cx,
                {
                    let v = view.clone();
                    move |enabled, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.auto_update_on_detection = enabled;
                            if enabled {
                                app.state.settings.update_mode = UpdateMode::SilentAuto;
                            } else if app.state.settings.update_mode == UpdateMode::SilentAuto {
                                app.state.settings.update_mode = UpdateMode::Notify;
                            }
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Auto-Update on Detection",
                                if enabled { "Enabled" } else { "Disabled" },
                            );
                            if enabled {
                                app.maybe_apply_auto_update_policy(cx);
                            }
                            cx.notify();
                        });
                    }
                },
            ))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label(&state.t("settings-update-policy-label"), cx))
                    .children(
                        [
                            (
                                state.t("settings-policy-manual"),
                                UpdateMode::Manual,
                                "Never check or upgrade apps automatically",
                            ),
                            (
                                state.t("settings-policy-notify"),
                                UpdateMode::Notify,
                                "Alert when updates are available without auto-installing",
                            ),
                            (
                                state.t("settings-policy-silent"),
                                UpdateMode::SilentAuto,
                                "Automatically upgrade non-running apps as soon as updates are detected",
                            ),
                        ]
                        .into_iter()
                        .map(|(lbl, mode, hint)| {
                            let v = view.clone();
                            let audit_lbl = lbl.clone();
                            let active = match mode {
                                UpdateMode::Manual => s.update_mode == UpdateMode::Manual,
                                UpdateMode::Notify => {
                                    s.update_mode == UpdateMode::Notify
                                        && !s.auto_update_on_detection
                                }
                                UpdateMode::SilentAuto => s.is_auto_update_enabled(),
                            };
                            filter_chip_with_hint(
                                &format!("upd-mode-{mode:?}"),
                                &lbl,
                                active,
                                None,
                                Some(hint),
                                cx,
                                move |_, cx| {
                                    let al = audit_lbl.clone();
                                    v.update(cx, |app, cx| {
                                        app.state.settings.update_mode = mode;
                                        app.state.settings.auto_update_on_detection =
                                            mode == UpdateMode::SilentAuto;
                                        app.state.save_settings();
                                        app.audit_setting_change("Update Policy", &al);
                                        if mode == UpdateMode::SilentAuto {
                                            app.maybe_apply_auto_update_policy(cx);
                                        }
                                        cx.notify();
                                    });
                                },
                            )
                        }),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label(&state.t("settings-check-schedule-label"), cx))
                    .children(
                        [
                            UpdateSchedule::OnStartup,
                            UpdateSchedule::Every4Hours,
                            UpdateSchedule::Every6Hours,
                            UpdateSchedule::Every12Hours,
                            UpdateSchedule::Every24Hours,
                        ]
                        .into_iter()
                        .map(|sched| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("upd-sched-{sched:?}"),
                                sched.display_label(),
                                s.update_schedule == sched,
                                None,
                                Some("Interval between background update checks"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.state.settings.update_schedule = sched;
                                        app.state.save_settings();
                                        if app.state.settings.background_scheduler_enabled {
                                            let _ = altair_pm::sync_background_scheduler(true, sched);
                                        }
                                        app.audit_setting_change(
                                            "Check Schedule",
                                            sched.display_label(),
                                        );
                                        cx.notify();
                                    });
                                },
                            )
                        }),
                    ),
            )
            .child(toggle_row(
                "upd-bg-sched",
                &state.t("settings-bg-scheduler"),
                s.background_scheduler_enabled,
                Some("Creates a Windows Task Scheduler job using --background-check"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| app.set_background_scheduler(c, cx));
                    }
                },
            ))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label(&state.t("settings-self-update-label"), cx))
                    .children(
                        [
                            SelfUpdateMode::AutoDownloadPrompt,
                            SelfUpdateMode::Notify,
                            SelfUpdateMode::Manual,
                        ]
                        .into_iter()
                        .map(|mode| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("self-upd-{mode:?}"),
                                mode.display_label(),
                                s.self_update_mode == mode,
                                None,
                                Some("Controls how Altair updates itself from GitHub Releases"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.state.settings.self_update_mode = mode;
                                        app.state.save_settings();
                                        app.audit_setting_change(
                                            "Altair Self-Update",
                                            mode.display_label(),
                                        );
                                        cx.notify();
                                    });
                                },
                            )
                        }),
                    )
                    .child({
                        let v_chk2 = view.clone();
                        Button::new("set-check-altair-update")
                            .outline()
                            .xsmall()
                            .icon(IconName::RefreshCw)
                            .label(state.t("settings-btn-check-altair"))
                            .tooltip("Query GitHub Releases now and open About / Release Changelog")
                            .on_click(move |_, _, cx| {
                                v_chk2.update(cx, |app, cx| {
                                    app.state.about_changelog_expanded = true;
                                    app.check_for_self_update(true, cx);
                                    app.navigate(Screen::About, cx);
                                });
                            })
                    }),
            )
            .child(toggle_row(
                "gd-gaming",
                &state.t("settings-guard-gaming"),
                s.pause_on_gaming_fullscreen,
                Some("Prevents background downloads or installer interruptions during fullscreen games"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.pause_on_gaming_fullscreen = c;
                            app.state.refresh_guard_status();
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Guard: Gaming/Fullscreen",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_row(
                "gd-metered",
                &state.t("settings-guard-metered"),
                s.pause_on_metered_network,
                Some("Skip automatic updates on metered Windows network connections"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.pause_on_metered_network = c;
                            app.state.refresh_guard_status();
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Guard: Metered Network",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_row(
                "gd-battery",
                &state.t("settings-guard-battery"),
                s.pause_on_low_battery,
                Some("Preserve laptop battery by deferring background upgrades"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.pause_on_low_battery = c;
                            app.state.refresh_guard_status();
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Guard: Low Battery",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_row(
                "gd-quiet",
                &state.tf(
                    "settings-guard-quiet",
                    &[
                        ("start", altair_core::FluentValue::from(s.quiet_hours_start.as_str())),
                        ("end", altair_core::FluentValue::from(s.quiet_hours_end.as_str())),
                    ],
                ),
                s.quiet_hours_enabled,
                Some("Pause silent auto-updates during configured Quiet Hours"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.quiet_hours_enabled = c;
                            app.state.refresh_guard_status();
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Guard: Quiet Hours",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label(&state.t("settings-quiet-window-label"), cx))
                    .children(
                        [
                            ("23:00", "08:00", "Night (23:00–08:00)"),
                            ("22:00", "07:00", "Early (22:00–07:00)"),
                            ("00:00", "06:00", "Deep Night (00:00–06:00)"),
                            ("09:00", "17:00", "Work Hours (09:00–17:00)"),
                        ]
                        .into_iter()
                        .map(|(st, en, lbl)| {
                            let v = view.clone();
                            let active = s.quiet_hours_start == st && s.quiet_hours_end == en;
                            filter_chip_with_hint(
                                &format!("qh-{st}-{en}"),
                                lbl,
                                active,
                                None,
                                Some("Select Quiet Hours window"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.state.settings.quiet_hours_enabled = true;
                                        app.state.settings.quiet_hours_start = st.to_string();
                                        app.state.settings.quiet_hours_end = en.to_string();
                                        app.state.refresh_guard_status();
                                        app.state.save_settings();
                                        app.audit_setting_change("Quiet Hours Window", lbl);
                                        cx.notify();
                                    });
                                },
                            )
                        }),
                    ),
            )
            .child(toggle_row(
                "gd-auto-elev",
                &state.t("settings-auto-elevate"),
                s.auto_elevate_admin_packages,
                Some("Prompt once up front for Machine-scope / Chocolatey updates & installs instead of failing and retrying manually"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.auto_elevate_admin_packages = c;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Auto-Elevate Admin Packages",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_row(
                "gd-self",
                &state.t("settings-skip-self-updaters"),
                s.auto_ignore_self_updaters,
                Some("Avoid redundant WinGet upgrades on apps that update themselves"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.auto_ignore_self_updaters = c;
                            app.state.save_settings();
                            app.sync_tray_status();
                            app.audit_setting_change(
                                "Skip Self-Updating Apps",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_row(
                "gd-edge",
                &state.t("settings-check-edge-updates"),
                s.check_edge_updates,
                Some("Off by default: inbox Microsoft Edge updates itself via EdgeUpdate, whereas WinGet distributes MicrosoftEdgeEnterpriseX64.msi (install technology mismatch)."),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.check_edge_updates = c;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Check Microsoft Edge Updates",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            app.refresh_installed_inventory(true, cx);
                            cx.notify();
                        })
                    }
                },
            ))
            .child(
                div()
                    .mt_1()
                    .p_3()
                    .rounded(px(8.0))
                    .bg(cx.theme().secondary)
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .flex_wrap()
                                    .child(badge_pill(
                                        &if g.is_clear() {
                                            "Guards: All Clear".to_string()
                                        } else {
                                            format!("Guards Paused: {}", g.summary_reasons())
                                        },
                                        if g.is_clear() {
                                            cx.theme().accent
                                        } else {
                                            cx.theme().warning
                                        },
                                        if g.is_clear() {
                                            cx.theme().accent.opacity(0.14)
                                        } else {
                                            cx.theme().warning.opacity(0.16)
                                        },
                                    ))
                                    .child(badge_pill(
                                        &power_lbl,
                                        cx.theme().muted_foreground,
                                        cx.theme().popover,
                                    ))
                                    .child(badge_pill(
                                        net_lbl,
                                        cx.theme().muted_foreground,
                                        cx.theme().popover,
                                    ))
                                    .child(badge_pill(
                                        fs_lbl,
                                        cx.theme().muted_foreground,
                                        cx.theme().popover,
                                    )),
                            )
                            .child(
                                Button::new("set-recheck-guards")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::RefreshCw)
                                    .label(state.t("settings-recheck-now"))
                                    .tooltip("Re-evaluate battery, network, fullscreen, and process state")
                                    .on_click(move |_, _, cx| {
                                        v_chk.update(cx, |app, cx| {
                                            app.recheck_guards_and_processes(cx);
                                        });
                                    }),
                            ),
                    ),
            ),
        cx,
    ))
}
