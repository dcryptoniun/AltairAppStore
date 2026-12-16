use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use altair_core::{BackupFormat, BackupSchedule, NotificationPlacement};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{field_label, settings_section, toggle_row};

pub(super) fn render_general_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let s = &state.settings;
    let startup_registered = altair_pm::is_launch_at_login_registered();
    let is_elevated = altair_pm::is_running_elevated();
    let v_test = view.clone();
    let v_elev = view.clone();
    let v_hide = view.clone();
    let v_quit = view.clone();
    let v_lang_reload = view.clone();
    let v_lang_open = view.clone();
    let v_lang_menu = view.clone();
    let os_loc_lbl = state.os_locale.as_deref().unwrap_or("en-US");
    let auto_lbl = state.tf(
        "settings-language-auto",
        &[("resolved", altair_core::FluentValue::from(os_loc_lbl))],
    );
    let locales = state.localizer.available_locales();
    let format_locale_label = |display_name: &str, coverage_percent: u8| -> String {
        if coverage_percent < 100 {
            format!("{display_name} ({coverage_percent}%)")
        } else {
            display_name.to_string()
        }
    };
    let current_lang_label = if let Some(chosen) = s.language.as_deref() {
        locales
            .iter()
            .find(|l| l.tag.eq_ignore_ascii_case(chosen))
            .map(|l| format_locale_label(&l.display_name, l.coverage_percent))
            .unwrap_or_else(|| chosen.to_string())
    } else {
        auto_lbl.clone()
    };
    let menu_items: Vec<(String, String, bool)> = locales
        .iter()
        .map(|loc| {
            let active = s
                .language
                .as_deref()
                .is_some_and(|l| l.eq_ignore_ascii_case(&loc.tag));
            (
                loc.tag.clone(),
                format_locale_label(&loc.display_name, loc.coverage_percent),
                active,
            )
        })
        .collect();
    let is_auto_lang = s.language.is_none();

    v_flex()
        .gap_4()
        .w_full()
        .child(settings_section(
            &state.t("settings-language-section"),
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(field_label(&state.t("settings-language-label"), cx))
                                .child(
                                    Button::new("lang-dropdown")
                                        .outline()
                                        .small()
                                        .icon(IconName::Globe)
                                        .label(format!("{current_lang_label}  ▾"))
                                        .tooltip("Choose Altair interface language")
                                        .dropdown_menu(move |menu, _, _| {
                                            let v_auto = v_lang_menu.clone();
                                            let auto_text = auto_lbl.clone();
                                            let mut m = menu
                                                .max_h(px(280.0))
                                                .scrollable(true)
                                                .item(
                                                    PopupMenuItem::new(auto_text)
                                                        .checked(is_auto_lang)
                                                        .on_click(move |_, _, cx| {
                                                            v_auto.update(cx, |app, cx| {
                                                                app.set_language(None, cx);
                                                            });
                                                        }),
                                                )
                                                .separator();
                                            for (tag, label, active) in &menu_items {
                                                let chosen = tag.clone();
                                                let v_pick = v_lang_menu.clone();
                                                m = m.item(
                                                    PopupMenuItem::new(label.clone())
                                                        .checked(*active)
                                                        .on_click(move |_, _, cx| {
                                                            v_pick.update(cx, |app, cx| {
                                                                app.set_language(
                                                                    Some(chosen.clone()),
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                );
                                            }
                                            m
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .child(
                                    Button::new("lang-open-folder")
                                        .outline()
                                        .small()
                                        .icon(IconName::FolderOpen)
                                        .label(state.t("settings-language-open-folder"))
                                        .tooltip("Open local .ftl folder to test custom community translations without rebuilding")
                                        .on_click(move |_, _, cx| {
                                            v_lang_open.update(cx, |app, cx| {
                                                app.open_locales_folder(cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("lang-reload")
                                        .outline()
                                        .small()
                                        .icon(IconName::RefreshCw)
                                        .label(state.t("settings-language-reload"))
                                        .tooltip("Re-scan embedded and local .ftl translation files")
                                        .on_click(move |_, _, cx| {
                                            v_lang_reload.update(cx, |app, cx| {
                                                app.reload_translations(cx);
                                            });
                                        }),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(260.0))
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} Want to help translate Altair into your language or refine a translation? Contributions are warmly welcome on GitHub!",
                                    state.t("settings-language-hint")
                                )),
                        )
                        .child(
                            Button::new("lang-help-translate")
                                .outline()
                                .small()
                                .icon(IconName::Github)
                                .label(state.t("settings-help-translate"))
                                .tooltip("Open translation submission guide on GitHub")
                                .on_click(|_, _, cx| {
                                    cx.open_url(
                                        "https://github.com/dcryptoniun/AltairAppStore/issues/new?template=translation.yml",
                                    );
                                }),
                        ),
                ),
            cx,
        ))
        .child(settings_section(
            &state.t("settings-startup-section"),
            v_flex()
                .gap_3()
                .child(toggle_row(
                    "sys-autostart",
                    &state.t("settings-autostart"),
                    s.launch_at_login,
                    Some("Register Windows sign-in Run entry for the current profile"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| app.set_launch_at_login(c, cx));
                        }
                    },
                ))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-startup-mode"), cx))
                        .children(
                            [
                                (
                                    state.t("settings-start-window"),
                                    false,
                                    "Open main window immediately on launch",
                                ),
                                (
                                    state.t("settings-start-tray"),
                                    true,
                                    "Boot silently in the System Tray until clicked",
                                ),
                            ]
                            .into_iter()
                            .map(|(lbl, minimized, hint)| {
                                let v = view.clone();
                                let audit_lbl = lbl.clone();
                                filter_chip_with_hint(
                                    &format!("sys-start-min-{minimized}"),
                                    &lbl,
                                    s.start_minimized_to_tray == minimized,
                                    None,
                                    Some(hint),
                                    cx,
                                    move |_, cx| {
                                        let al = audit_lbl.clone();
                                        v.update(cx, |app, cx| {
                                            app.set_start_minimized(minimized, cx);
                                            app.audit_setting_change("Startup Mode", &al);
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(toggle_row(
                    "sys-close-tray",
                    &state.t("settings-close-tray"),
                    s.minimize_to_tray_on_close,
                    Some("Keep Altair running in the background tray when closing the window"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.minimize_to_tray_on_close = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Minimize to Tray on Close",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            });
                        }
                    },
                ))
                .child(toggle_row(
                    "sys-tray-badges",
                    &state.t("settings-tray-dots"),
                    s.show_tray_status_badges,
                    Some("Draw colored circle indicators on the tray icon for updates, active installs, pauses, or errors"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.show_tray_status_badges = c;
                                app.state.save_settings();
                                app.sync_tray_status();
                                app.audit_setting_change(
                                    "Tray Status Indicator Dots",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            });
                        }
                    },
                ))
                .child(toggle_row(
                    "sys-toasts",
                    &state.t("settings-enable-toasts"),
                    s.toast_notifications,
                    Some("Show in-app overlay toasts when open, or Windows notifications when hidden"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.toast_notifications = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Desktop & In-App Notifications",
                                    if c { "Enabled" } else { "Disabled" },
                                );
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
                        .child(field_label(&state.t("settings-toast-placement"), cx))
                        .children(NotificationPlacement::all().into_iter().map(|pl| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("toast-pl-{pl:?}"),
                                pl.display_label(),
                                s.notification_placement == pl,
                                None,
                                Some("Anchor corner for floating in-app notifications"),
                                cx,
                                move |window, cx| {
                                    v.update(cx, |app, cx| {
                                        app.set_notification_placement(pl, window, cx);
                                    });
                                },
                            )
                        })),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-toast-duration"), cx))
                        .children([3u8, 5, 8, 12].into_iter().map(|secs| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("toast-dur-{secs}"),
                                &format!("{secs}s"),
                                s.sanitized_notification_duration() == u64::from(secs),
                                None,
                                Some("Auto-hide delay for floating in-app toast popups"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.state.settings.notification_duration_secs = secs;
                                        app.state.save_settings();
                                        app.audit_setting_change("Toast Duration", &format!("{secs}s"));
                                        cx.notify();
                                    });
                                },
                            )
                        })),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label(&state.t("settings-banner-timer"), cx))
                        .children(
                            [
                                (4u8, "4s".to_string()),
                                (6, "6s".to_string()),
                                (8, "8s".to_string()),
                                (12, "12s".to_string()),
                                (0, state.t("settings-manual-only")),
                            ]
                            .into_iter()
                            .map(|(secs, lbl)| {
                                let v = view.clone();
                                let audit_lbl = lbl.clone();
                                let active = if secs == 0 {
                                    s.status_banner_duration_secs == 0
                                } else {
                                    s.sanitized_status_banner_duration() == Some(u64::from(secs))
                                };
                                filter_chip_with_hint(
                                    &format!("ban-dur-{secs}"),
                                    &lbl,
                                    active,
                                    None,
                                    Some("Auto-dismiss timer for the top status banner with visual countdown"),
                                    cx,
                                    move |_, cx| {
                                        let al = audit_lbl.clone();
                                        v.update(cx, |app, cx| {
                                            app.state.settings.status_banner_duration_secs = secs;
                                            app.state.save_settings();
                                            app.audit_setting_change("Top Banner Timer", &al);
                                            app.set_status_banner(
                                                format!("Top status banner timer set to {al}."),
                                                cx,
                                            );
                                        });
                                    },
                                )
                            }),
                        ),
                )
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
                                        .flex_wrap()
                                        .child(badge_pill(
                                            &if startup_registered {
                                                state.t("settings-startup-registered")
                                            } else {
                                                state.t("settings-startup-not-registered")
                                            },
                                            if startup_registered {
                                                cx.theme().accent
                                            } else {
                                                cx.theme().muted_foreground
                                            },
                                            if startup_registered {
                                                cx.theme().accent.opacity(0.14)
                                            } else {
                                                cx.theme().popover
                                            },
                                        ))
                                        .child(badge_pill(
                                            &if is_elevated {
                                                state.t("settings-priv-admin")
                                            } else {
                                                state.t("settings-priv-user")
                                            },
                                            if is_elevated {
                                                cx.theme().warning
                                            } else {
                                                cx.theme().muted_foreground
                                            },
                                            if is_elevated {
                                                cx.theme().warning.opacity(0.16)
                                            } else {
                                                cx.theme().popover
                                            },
                                        )),
                                )
                                .when(is_elevated, |this| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("Windows UIPI may block non-admin screenshot or global hotkeys while an elevated window is focused. Standard mode is recommended."),
                                    )
                                })
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .when(!is_elevated, |this| {
                                            this.child(
                                                Button::new("sys-relaunch-admin")
                                                    .outline()
                                                    .small()
                                                    .icon(IconName::ShieldCheck)
                                                    .label(state.t("settings-relaunch-admin"))
                                                    .tooltip("Restart Altair with full Windows Administrator privileges")
                                                    .on_click(move |_, window, cx| {
                                                        v_elev.update(cx, |app, cx| {
                                                            app.relaunch_elevated(window, cx);
                                                        });
                                                    }),
                                            )
                                        })
                                        .child(
                                            Button::new("sys-test-toast")
                                                .outline()
                                                .small()
                                                .icon(IconName::Bell)
                                                .label(state.t("settings-test-notification"))
                                                .tooltip("Preview both the top countdown banner and floating toast")
                                                .on_click(move |_, _, cx| {
                                                    v_test.update(cx, |app, cx| {
                                                        app.set_status_banner(
                                                            "Preview status banner — hover to pause countdown!",
                                                            cx,
                                                        );
                                                        app.send_test_notification(cx);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("sys-hide-tray")
                                                .outline()
                                                .small()
                                                .label(state.t("settings-hide-tray"))
                                                .tooltip("Hide main window cleanly into the Windows System Tray")
                                                .on_click(move |_, window, cx| {
                                                    v_hide.update(cx, |app, _cx| {
                                                        app.hide_to_tray(window);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("sys-quit-app")
                                                .danger()
                                                .outline()
                                                .small()
                                                .label(state.t("settings-quit-altair"))
                                                .tooltip("Shut down Altair completely (including System Tray)")
                                                .on_click(move |_, _, cx| {
                                                    v_quit.update(cx, |app, cx| {
                                                        app.quit_app(cx);
                                                    });
                                                }),
                                        ),
                                ),
                        ),
                ),
            cx,
        ))
        .child(settings_section(
            &state.t("settings-storefront-section"),
            v_flex()
                .gap_3()
                .child(toggle_row(
                    "gen-show-installed-discover",
                    &state.t("settings-show-installed-discover"),
                    s.show_installed_on_discover,
                    Some("Include already-installed apps inside Discover storefront rails"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.show_installed_on_discover = c;
                                app.state.refresh_discover_cache();
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Show Installed Apps on Discover",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            });
                        }
                    },
                ))
                .child(toggle_row(
                    "gen-show-installed-browse",
                    &state.t("settings-show-installed-browse"),
                    s.show_installed_on_browse,
                    Some("Include already-installed apps in Browse category and search grids"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.show_installed_on_browse = c;
                                app.state.save_settings();
                                app.state.refresh_browse_results();
                                app.audit_setting_change(
                                    "Show Installed Apps on Browse",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            });
                        }
                    },
                )),
            cx,
        ))
        .child({
            let resolved_backup_dir = altair_core::resolve_backup_dir(s, &state.paths.data_dir);
            let backup_dir_str = resolved_backup_dir.display().to_string();
            let v_b_now = view.clone();
            let v_b_gist = view.clone();
            let v_b_restore = view.clone();
            let v_b_browse = view.clone();
            let v_b_reset = view.clone();
            let v_b_open = view.clone();
            let v_b_prefix = view.clone();

            settings_section(
                "Installed Packages Backup & Cloud Sync",
                v_flex()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("Automatically back up your installed desktop apps and global dev tools locally (.toml and/or UniGetUI-compatible .ubundle) and optionally sync to a Secret GitHub Gist."),
                    )
                    .child(toggle_row(
                        "backup-enabled",
                        "Enable automatic scheduled backups",
                        s.backup_enabled,
                        Some("Runs automatically after inventory scans and during background Task Scheduler checks when due"),
                        cx,
                        {
                            let v = view.clone();
                            move |enabled, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.backup_enabled = enabled;
                                    app.state.save_settings();
                                    app.audit_setting_change(
                                        "Scheduled Package Backup",
                                        if enabled { "Enabled" } else { "Disabled" },
                                    );
                                    if enabled {
                                        app.maybe_run_scheduled_backup(cx);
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
                            .child(field_label("Schedule", cx))
                            .children(
                                [
                                    BackupSchedule::OnStartup,
                                    BackupSchedule::Daily,
                                    BackupSchedule::Every3Days,
                                    BackupSchedule::Weekly,
                                ]
                                .into_iter()
                                .map(|sched| {
                                    let v = view.clone();
                                    filter_chip_with_hint(
                                        &format!("bkp-sched-{sched:?}"),
                                        sched.display_label(),
                                        s.backup_schedule == sched,
                                        None,
                                        Some("How often scheduled backups run"),
                                        cx,
                                        move |_, cx| {
                                            v.update(cx, |app, cx| {
                                                app.state.settings.backup_schedule = sched;
                                                app.state.save_settings();
                                                app.audit_setting_change(
                                                    "Backup Schedule",
                                                    sched.display_label(),
                                                );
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
                            .child(field_label("Format", cx))
                            .children(
                                [
                                    BackupFormat::Toml,
                                    BackupFormat::Ubundle,
                                    BackupFormat::Both,
                                ]
                                .into_iter()
                                .map(|fmt| {
                                    let v = view.clone();
                                    filter_chip_with_hint(
                                        &format!("bkp-fmt-{fmt:?}"),
                                        fmt.display_label(),
                                        s.backup_format == fmt,
                                        None,
                                        Some("Choose Altair native .toml bundle, UniGetUI .ubundle JSON, or both"),
                                        cx,
                                        move |_, cx| {
                                            v.update(cx, |app, cx| {
                                                app.state.settings.backup_format = fmt;
                                                app.state.save_settings();
                                                app.audit_setting_change(
                                                    "Backup Format",
                                                    fmt.display_label(),
                                                );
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
                            .child(field_label("Keep Copies", cx))
                            .children([(0u16, "Unlimited"), (5, "Keep 5"), (10, "Keep 10"), (20, "Keep 20"), (30, "Keep 30")].into_iter().map(
                                |(keep, lbl)| {
                                    let v = view.clone();
                                    filter_chip_with_hint(
                                        &format!("bkp-ret-{keep}"),
                                        lbl,
                                        s.backup_retention_count == keep,
                                        None,
                                        Some("Maximum timestamped backup files retained per format before pruning oldest"),
                                        cx,
                                        move |_, cx| {
                                            v.update(cx, |app, cx| {
                                                app.state.settings.backup_retention_count = keep;
                                                app.state.save_settings();
                                                app.audit_setting_change("Backup Retention", lbl);
                                                cx.notify();
                                            });
                                        },
                                    )
                                },
                            )),
                    )
                    .child(toggle_row(
                        "backup-timestamp",
                        "Append timestamp to backup filenames",
                        s.backup_append_timestamp,
                        Some("Appends YYYY-MM-DD-HH-MM-SS so each backup keeps versioned history instead of overwriting one file"),
                        cx,
                        {
                            let v = view.clone();
                            move |enabled, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.backup_append_timestamp = enabled;
                                    app.state.save_settings();
                                    cx.notify();
                                });
                            }
                        },
                    ))
                    .child(toggle_row(
                        "backup-prefs",
                        "Include pinned, ignored, skipped & per-app install preferences",
                        s.backup_include_preferences,
                        Some("Embeds [preferences] into .toml backups so restoring a backup recovers your Altair configuration too"),
                        cx,
                        {
                            let v = view.clone();
                            move |enabled, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.backup_include_preferences = enabled;
                                    app.state.save_settings();
                                    cx.notify();
                                });
                            }
                        },
                    ))
                    .child(toggle_row(
                        "backup-gist",
                        "Sync backup to a Secret GitHub Gist",
                        s.backup_gist_enabled,
                        Some("Uploads/updates a private Secret Gist using your saved GitHub PAT (requires `gist` scope) from Packages & Hooks"),
                        cx,
                        {
                            let v = view.clone();
                            move |enabled, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.backup_gist_enabled = enabled;
                                    app.state.save_settings();
                                    app.audit_setting_change(
                                        "Secret GitHub Gist Backup",
                                        if enabled { "Enabled" } else { "Disabled" },
                                    );
                                    cx.notify();
                                });
                            }
                        },
                    ))
                    .child(
                        v_flex()
                            .gap_2()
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
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child(format!("Backup folder: {backup_dir_str}")),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .child(
                                                Button::new("bkp-browse-dir")
                                                    .outline()
                                                    .xsmall()
                                                    .icon(IconName::FolderOpen)
                                                    .label("Browse...")
                                                    .on_click(move |_, window, cx| {
                                                        v_b_browse.update(cx, |app, cx| {
                                                            app.browse_backup_directory(window, cx);
                                                        });
                                                    }),
                                            )
                                            .when(s.backup_dir.is_some(), |r| {
                                                r.child(
                                                    Button::new("bkp-reset-dir")
                                                        .ghost()
                                                        .xsmall()
                                                        .label("Reset Default")
                                                        .on_click(move |_, _, cx| {
                                                            v_b_reset.update(cx, |app, cx| {
                                                                app.clear_backup_directory(cx);
                                                            });
                                                        }),
                                                )
                                            })
                                            .child(
                                                Button::new("bkp-open-dir")
                                                    .outline()
                                                    .xsmall()
                                                    .label("Open Folder")
                                                    .on_click(move |_, _, cx| {
                                                        v_b_open.update(cx, |app, cx| {
                                                            app.open_backup_directory(cx);
                                                        });
                                                    }),
                                            ),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(field_label("File Prefix", cx))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(200.0))
                                            .child(Input::new(&app_root.backup_prefix_input).small().cleanable(true)),
                                    )
                                    .child(
                                        Button::new("bkp-save-prefix")
                                            .outline()
                                            .small()
                                            .label("Save Prefix")
                                            .on_click(move |_, _, cx| {
                                                v_b_prefix.update(cx, |app, cx| {
                                                    app.save_backup_filename_prefix(cx);
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .child(badge_pill(
                                        &s.backup_last_run_utc
                                            .as_deref()
                                            .map(|ts| format!("Last backup: {}", &ts[..ts.len().min(19)]))
                                            .unwrap_or_else(|| "No backup created yet".to_string()),
                                        cx.theme().muted_foreground,
                                        cx.theme().secondary,
                                    ))
                                    .when_some(s.backup_gist_id.as_deref(), |row, gid| {
                                        row.child(badge_pill(
                                            &format!("Gist: {gid}"),
                                            cx.theme().accent,
                                            cx.theme().accent.opacity(0.14),
                                        ))
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child(
                                        Button::new("bkp-run-now")
                                            .primary()
                                            .small()
                                            .icon(IconName::Save)
                                            .loading(state.backing_up_now)
                                            .disabled(state.backing_up_now)
                                            .label("Backup Now")
                                            .on_click(move |_, _, cx| {
                                                v_b_now.update(cx, |app, cx| {
                                                    app.run_backup_now(true, true, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("bkp-upload-gist")
                                            .outline()
                                            .small()
                                            .icon(IconName::Github)
                                            .loading(state.uploading_backup_gist)
                                            .disabled(state.uploading_backup_gist || state.backing_up_now)
                                            .label("Upload Secret Gist")
                                            .tooltip("Upload or update your Secret GitHub Gist backup (requires PAT with `gist` scope)")
                                            .on_click(move |_, _, cx| {
                                                v_b_gist.update(cx, |app, cx| {
                                                    app.upload_backup_to_secret_gist(true, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("bkp-restore")
                                            .outline()
                                            .small()
                                            .icon(IconName::Download)
                                            .label("Restore Backup...")
                                            .tooltip("Import an Altair .toml or UniGetUI .ubundle/.json backup")
                                            .on_click(move |_, window, cx| {
                                                v_b_restore.update(cx, |app, cx| {
                                                    app.import_pack_file(false, window, cx);
                                                });
                                            }),
                                    ),
                            ),
                    ),
                cx,
            )
        })
}
