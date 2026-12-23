use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use altair_core::NotificationPlacement;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{field_label, settings_section, toggle_row};

pub(super) fn render_general_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    v_flex()
        .gap_4()
        .w_full()
        .child(render_language_section(app_root, view.clone(), cx))
        .child(render_startup_section(app_root, view.clone(), cx))
        .child(render_storefront_section(app_root, view.clone(), cx))
        .child(render_support_reminders_section(app_root, view, cx))
}

#[inline(never)]
fn render_language_section(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let v_lang_reload = view.clone();
    let v_lang_open = view.clone();
    let v_lang_menu = view;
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

    settings_section(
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
    )
    .into_any_element()
}

#[inline(never)]
fn render_startup_section(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let startup_registered = altair_pm::is_launch_at_login_registered();
    let is_elevated = altair_pm::is_running_elevated();
    let v_test = view.clone();
    let v_elev = view.clone();
    let v_hide = view.clone();
    let v_quit = view.clone();

    settings_section(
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
                "sys-desktop-notifications",
                &state.t("settings-enable-desktop-notifications"),
                s.desktop_notifications,
                Some("Show native Windows desktop notifications when Altair is minimized, in the tray, or running background checks"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.desktop_notifications = c;
                            app.state.settings.notification_split_migrated = true;
                            app.state.settings.toast_notifications =
                                c || app.state.settings.in_app_notifications;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Desktop Notifications",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            app.push_toast(
                                None,
                                if c {
                                    "Desktop notifications enabled."
                                } else {
                                    "Desktop notifications disabled."
                                },
                                Some(crate::toasts::ToastLevel::Info),
                                cx,
                            );
                            cx.notify();
                        });
                    }
                },
            ))
            .child(toggle_row(
                "sys-inapp-notifications",
                &state.t("settings-enable-inapp-notifications"),
                s.in_app_notifications,
                Some("Show floating in-app toast confirmations and progress alerts inside the Altair window"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.in_app_notifications = c;
                            app.state.settings.notification_split_migrated = true;
                            app.state.settings.toast_notifications =
                                app.state.settings.desktop_notifications || c;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "In-App Notifications",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            if c {
                                app.push_toast(
                                    None,
                                    "In-app notifications enabled.",
                                    Some(crate::toasts::ToastLevel::Info),
                                    cx,
                                );
                            } else {
                                app.set_status_banner("In-app notifications disabled.", cx);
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
                                    app.audit_setting_change(
                                        "Toast Duration",
                                        &format!("{secs}s"),
                                    );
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
    )
    .into_any_element()
}

#[inline(never)]
fn render_storefront_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    settings_section(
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
                move |c, cx| {
                    view.update(cx, |app, cx| {
                        app.state.settings.show_installed_on_browse = c;
                        app.state.save_settings();
                        app.state.refresh_browse_results();
                        app.audit_setting_change(
                            "Show Installed Apps on Browse",
                            if c { "Enabled" } else { "Disabled" },
                        );
                        cx.notify();
                    });
                },
            )),
        cx,
    )
    .into_any_element()
}

#[inline(never)]
fn render_support_reminders_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let hint = state.t("settings-donation-disable-hint");
    settings_section(
        &state.t("settings-support-section"),
        v_flex().gap_3().child(toggle_row(
            "gen-donation-reminder-disabled",
            &state.t("settings-donation-disable-label"),
            s.donation_reminder_disabled,
            Some(&hint),
            cx,
            move |disabled, cx| {
                view.update(cx, |app, cx| {
                    app.state.settings.donation_reminder_disabled = disabled;
                    if disabled {
                        app.state.donation_banner_dismissed_session = true;
                    } else {
                        app.state.donation_banner_dismissed_session = false;
                    }
                    app.state.save_settings();
                    app.audit_setting_change(
                        "Hide Donation Reminders",
                        if disabled { "Enabled" } else { "Disabled" },
                    );
                    cx.notify();
                });
            },
        )),
        cx,
    )
    .into_any_element()
}
