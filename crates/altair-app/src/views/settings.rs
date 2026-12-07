use crate::app::AltairApp;
use crate::components::{
    animate_fade, badge_pill, dev_build_badge, filter_chip_with_hint, sticky_page,
};
use crate::state::{Screen, SettingsTab, ShortcutAction};
use crate::toasts::ToastLevel;
use altair_core::{
    BackdropMode, CardDensity, InstallScope, KeyboardShortcuts, NotificationPlacement,
    QueueAutoClearScope, SearchBarWidth, SelfUpdateMode, TargetArch, UpdateMode, UpdateSchedule,
    is_debug_build, normalize_hex_color, parse_hex_u32_rgba,
};
use altair_pm::PackageManagerKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 8: Tabbed Settings, Dependencies, Notifications, Queue Cleanup, and Shortcuts.
pub fn render_settings(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> impl IntoElement {
    let state = &app_root.state;
    let active_tab = state.settings_tab;
    let reduced = state.effective_reduced_motion();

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
                                        .child("Settings & Customization"),
                                )
                                .when(is_debug_build(), |b| {
                                    b.child(dev_build_badge("set-dev-badge", cx))
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "Stored at {}{}",
                                    state.paths.config_path().display(),
                                    if state.paths.is_portable {
                                        " (Portable Mode)"
                                    } else {
                                        ""
                                    }
                                )),
                        ),
                )
                .child(badge_pill(
                    if is_debug_build() {
                        "Profile: Debug Isolated"
                    } else {
                        "Profile: Release"
                    },
                    if is_debug_build() {
                        cx.theme().warning
                    } else {
                        cx.theme().accent
                    },
                    if is_debug_build() {
                        cx.theme().warning.opacity(0.16)
                    } else {
                        cx.theme().accent.opacity(0.14)
                    },
                )),
        )
        .child(
            h_flex()
                .gap_1p5()
                .flex_wrap()
                .children(SettingsTab::all().into_iter().map(|tab| {
                    let v = view.clone();
                    let icon = match tab {
                        SettingsTab::General => IconName::Bell,
                        SettingsTab::Appearance => IconName::Sparkles,
                        SettingsTab::UpdatesGuards => IconName::ShieldCheck,
                        SettingsTab::PackagesHooks => IconName::Package,
                        SettingsTab::LogsQueue => IconName::ScrollText,
                        SettingsTab::Shortcuts => IconName::Terminal,
                    };
                    filter_chip_with_hint(
                        &format!("set-tab-{tab:?}"),
                        tab.label(),
                        active_tab == tab,
                        Some(icon),
                        Some(tab.hint()),
                        cx,
                        move |_, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings_tab = tab;
                                cx.notify();
                            });
                        },
                    )
                })),
        );

    let tab_body = match active_tab {
        SettingsTab::General => render_general_tab(app_root, view, cx),
        SettingsTab::Appearance => render_appearance_tab(app_root, view, cx),
        SettingsTab::UpdatesGuards => render_updates_guards_tab(app_root, view, cx),
        SettingsTab::PackagesHooks => render_packages_hooks_tab(app_root, view, cx),
        SettingsTab::LogsQueue => render_logs_queue_tab(app_root, view, cx),
        SettingsTab::Shortcuts => render_shortcuts_tab(app_root, view, cx),
    };

    sticky_page(
        header,
        animate_fade(format!("set-pane-{active_tab:?}"), reduced, tab_body),
        cx,
    )
}

fn render_general_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let s = &app_root.state.settings;
    let startup_registered = altair_pm::is_launch_at_login_registered();
    let is_elevated = altair_pm::is_running_elevated();
    let v_test = view.clone();
    let v_elev = view.clone();
    let v_hide = view.clone();
    let v_quit = view.clone();

    v_flex()
        .gap_4()
        .w_full()
        .child(settings_section(
            "Startup, Tray & Notifications",
            v_flex()
                .gap_3()
                .child(toggle_row(
                    "sys-autostart",
                    "Auto-start Altair when signing in to Windows",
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
                        .child(field_label("Startup Mode", cx))
                        .children(
                            [
                                ("Start in Window", false, "Open main window immediately on launch"),
                                ("Start Minimized to Tray", true, "Boot silently in the System Tray until clicked"),
                            ]
                            .into_iter()
                            .map(|(lbl, minimized, hint)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("sys-start-min-{minimized}"),
                                    lbl,
                                    s.start_minimized_to_tray == minimized,
                                    None,
                                    Some(hint),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.set_start_minimized(minimized, cx);
                                            app.audit_setting_change("Startup Mode", lbl);
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(toggle_row(
                    "sys-close-tray",
                    "Minimize to System Tray when closing window (×)",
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
                    "Show Status Indicator Dots on System Tray Icon",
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
                    "Enable Desktop & In-App Notifications",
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
                        .child(field_label("Toast Placement", cx))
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
                        .child(field_label("Toast Duration", cx))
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
                        .child(field_label("Top Banner Timer", cx))
                        .children(
                            [(4u8, "4s"), (6, "6s"), (8, "8s"), (12, "12s"), (0, "Manual Only")]
                                .into_iter()
                                .map(|(secs, lbl)| {
                                    let v = view.clone();
                                    let active = if secs == 0 {
                                        s.status_banner_duration_secs == 0
                                    } else {
                                        s.sanitized_status_banner_duration() == Some(u64::from(secs))
                                    };
                                    filter_chip_with_hint(
                                        &format!("ban-dur-{secs}"),
                                        lbl,
                                        active,
                                        None,
                                        Some("Auto-dismiss timer for the top status banner with visual countdown"),
                                        cx,
                                        move |_, cx| {
                                            v.update(cx, |app, cx| {
                                                app.state.settings.status_banner_duration_secs = secs;
                                                app.state.save_settings();
                                                app.audit_setting_change("Top Banner Timer", lbl);
                                                app.set_status_banner(
                                                    format!("Top status banner timer set to {lbl}."),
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
                                            if startup_registered {
                                                "Windows Startup: Registered"
                                            } else {
                                                "Windows Startup: Not Registered"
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
                                            if is_elevated {
                                                "Privileges: Administrator (UIPI active)"
                                            } else {
                                                "Privileges: Standard User"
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
                                                    .xsmall()
                                                    .icon(IconName::ShieldCheck)
                                                    .label("Relaunch as Admin")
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
                                                .xsmall()
                                                .icon(IconName::Bell)
                                                .label("Test Notification")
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
                                                .ghost()
                                                .xsmall()
                                                .label("Hide to Tray")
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
                                                .ghost()
                                                .xsmall()
                                                .label("Quit Altair")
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
}

fn render_appearance_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let s = &state.settings;

    v_flex().gap_4().w_full().child(settings_section(
        "Appearance, Colors & Motion",
        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Built-in & Custom .toml Themes"),
                            )
                            .child({
                                let v_imp_thm = view.clone();
                                Button::new("set-import-theme")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::Upload)
                                    .label("Import .toml Theme")
                                    .tooltip("Import a custom .toml color theme into Altair")
                                    .on_click(move |_, window, cx| {
                                        v_imp_thm.update(cx, |app, cx| {
                                            app.import_custom_theme_file(window, cx)
                                        });
                                    })
                            }),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .children(state.themes.iter().map(|t| {
                                let name = t.name.clone();
                                let active = s.theme_name.eq_ignore_ascii_case(&name);
                                let v = view.clone();
                                let chip_label = name.clone();
                                filter_chip_with_hint(
                                    &format!("thm-{}", name),
                                    &chip_label,
                                    active,
                                    None,
                                    Some("Apply this theme preset"),
                                    cx,
                                    move |window, cx| {
                                        let n = name.clone();
                                        v.update(cx, |app, cx| app.select_theme(&n, window, cx));
                                    },
                                )
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(field_label("Window Backdrop", cx))
                    .children(
                        [
                            ("Mica (Win11)", BackdropMode::Mica),
                            ("Acrylic", BackdropMode::Acrylic),
                            ("Solid", BackdropMode::Solid),
                        ]
                        .into_iter()
                        .map(|(lbl, mode)| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("bd-{lbl}"),
                                lbl,
                                s.backdrop == mode,
                                None,
                                Some("Switch window surface translucency style"),
                                cx,
                                move |window, cx| {
                                    v.update(cx, |app, cx| app.set_backdrop(mode, window, cx));
                                },
                            )
                        }),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(field_label("Card Density", cx))
                    .children(
                        [
                            ("Compact", CardDensity::Compact),
                            ("Comfortable", CardDensity::Comfortable),
                            ("Spacious", CardDensity::Spacious),
                        ]
                        .into_iter()
                        .map(|(lbl, d)| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("dens-{lbl}"),
                                lbl,
                                s.card_density == d,
                                None,
                                Some("Adjust card & row spacing across Browse and Library"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.state.settings.card_density = d;
                                        app.state.save_settings();
                                        app.audit_setting_change("Card Density", lbl);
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
                    .child(field_label("Top Search Bar", cx))
                    .children(
                        [
                            SearchBarWidth::Compact,
                            SearchBarWidth::Comfortable,
                            SearchBarWidth::FullWidth,
                        ]
                        .into_iter()
                        .map(|width| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("sbw-{width:?}"),
                                width.display_label(),
                                s.search_bar_width == width,
                                None,
                                Some("Choose Compact, Comfortable, or Full Width top search bar sizing"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.state.settings.search_bar_width = width;
                                        app.state.save_settings();
                                        app.audit_setting_change(
                                            "Top Search Bar Width",
                                            width.display_label(),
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
                    .child(field_label("UI Font Scale", cx))
                    .children(
                        [
                            ("90%", 0.90_f32),
                            ("100%", 1.00_f32),
                            ("110%", 1.10_f32),
                            ("115%", 1.15_f32),
                        ]
                        .into_iter()
                        .map(|(lbl, sc)| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("scale-{lbl}"),
                                lbl,
                                (s.sanitized_font_scale() - sc).abs() < 0.02,
                                None,
                                Some("Scale UI typography size across Altair"),
                                cx,
                                move |window, cx| {
                                    v.update(cx, |app, cx| app.set_font_scale(sc, window, cx));
                                },
                            )
                        }),
                    ),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(field_label("Custom Accent", cx))
                            .child({
                                let v_def = view.clone();
                                filter_chip_with_hint(
                                    "acc-default",
                                    "Theme Default",
                                    s.custom_accent_hex.is_none() && !s.sync_windows_accent,
                                    None,
                                    Some("Use the active theme's built-in primary accent color"),
                                    cx,
                                    move |window, cx| {
                                        v_def.update(cx, |app, cx| {
                                            app.set_custom_accent(None, window, cx);
                                        });
                                    },
                                )
                            })
                            .children(
                                [
                                    ("Indigo", "#6366F1"),
                                    ("Sky", "#0EA5E9"),
                                    ("Cyan", "#22D3EE"),
                                    ("Emerald", "#10B981"),
                                    ("Amber", "#F59E0B"),
                                    ("Rose", "#F43F5E"),
                                    ("Violet", "#A855F7"),
                                    ("Pink", "#EC4899"),
                                ]
                                .into_iter()
                                .map(|(lbl, hex)| {
                                    let v = view.clone();
                                    let active = s
                                        .custom_accent_hex
                                        .as_deref()
                                        .and_then(normalize_hex_color)
                                        .as_deref()
                                        == Some(hex);
                                    let color_u32 = parse_hex_u32_rgba(hex).unwrap_or(0x6366_F1FF);
                                    div()
                                        .id(SharedString::from(format!("acc-sw-{lbl}")))
                                        .px_2p5()
                                        .py_1()
                                        .rounded(px(8.0))
                                        .cursor_pointer()
                                        .bg(if active {
                                            cx.theme().secondary
                                        } else {
                                            cx.theme().popover
                                        })
                                        .border_1()
                                        .border_color(if active {
                                            cx.theme().primary
                                        } else {
                                            cx.theme().border
                                        })
                                        .hover(|s| s.opacity(0.92))
                                        .tooltip(move |window, cx| {
                                            Tooltip::new(format!(
                                                "Set accent color to {lbl} ({hex})"
                                            ))
                                            .build(window, cx)
                                        })
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .on_click(move |_, window, cx| {
                                            v.update(cx, |app, cx| {
                                                app.set_custom_accent(
                                                    Some(hex.to_string()),
                                                    window,
                                                    cx,
                                                );
                                            });
                                        })
                                        .child(
                                            div()
                                                .w(px(12.0))
                                                .h(px(12.0))
                                                .rounded_full()
                                                .bg(rgba(color_u32)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .child(lbl),
                                        )
                                }),
                            ),
                    )
                    .child({
                        let v_hex = view.clone();
                        h_flex()
                            .gap_2()
                            .items_center()
                            .pl(px(148.0))
                            .child(
                                div()
                                    .w(px(150.0))
                                    .child(Input::new(&app_root.accent_hex_input).cleanable(true)),
                            )
                            .child(
                                Button::new("set-apply-accent-hex")
                                    .outline()
                                    .xsmall()
                                    .label("Apply Hex")
                                    .tooltip("Apply custom #RRGGBB hex accent with auto-contrast")
                                    .on_click(move |_, window, cx| {
                                        v_hex.update(cx, |app, cx| {
                                            app.apply_custom_accent_from_input(window, cx);
                                        });
                                    }),
                            )
                    }),
            )
            .child(toggle_row(
                "set-reduced-motion",
                "Reduced Motion (disable transition effects)",
                s.reduced_motion,
                Some("Turn off screen entrance and overlay animations"),
                cx,
                {
                    let v = view.clone();
                    move |checked, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.reduced_motion = checked;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Reduced Motion",
                                if checked { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        });
                    }
                },
            ))
            .child(toggle_row(
                "set-os-motion",
                "Respect Windows Visual Effects 'Animation effects' preference",
                s.respect_os_reduced_motion,
                Some("Automatically follow Windows accessibility animation settings"),
                cx,
                {
                    let v = view.clone();
                    move |checked, cx| {
                        v.update(cx, |app, cx| app.set_respect_os_reduced_motion(checked, cx));
                    }
                },
            ))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .py_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child("Sync Primary Accent with Windows Personalization"),
                    )
                    .child(
                        Switch::new("set-win-accent")
                            .checked(s.sync_windows_accent)
                            .on_change({
                                let v = view.clone();
                                move |val, window, cx| {
                                    let enabled = *val;
                                    v.update(cx, |app, cx| {
                                        app.set_sync_windows_accent(enabled, window, cx);
                                    });
                                }
                            }),
                    ),
            )
            .child(toggle_row(
                "set-fetch-icons",
                "Automatically fetch & cache real app icons",
                s.auto_fetch_icons,
                Some("Download curated app PNG icons locally for fast rendering"),
                cx,
                {
                    let v = view.clone();
                    move |checked, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.auto_fetch_icons = checked;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Auto-Fetch App Icons",
                                if checked { "Enabled" } else { "Disabled" },
                            );
                            if checked {
                                app.prefetch_catalog_icons(cx);
                            }
                            cx.notify();
                        });
                    }
                },
            ))
            .child(toggle_row(
                "set-fetch-shots",
                "Automatically fetch & cache app screenshots on Detail view",
                s.auto_fetch_screenshots,
                Some("Lazily cache GitHub/website previews when opening App Detail"),
                cx,
                {
                    let v = view.clone();
                    move |checked, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.auto_fetch_screenshots = checked;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Auto-Fetch Screenshots",
                                if checked { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        });
                    }
                },
            )),
        cx,
    ))
}

fn render_updates_guards_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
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
        "Auto-Updates, Scheduler & Smart Guards",
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label("Update Policy", cx))
                    .children(
                        [
                            ("Manual Only", UpdateMode::Manual, "Never check or upgrade apps automatically"),
                            ("Notify Me", UpdateMode::Notify, "Alert when updates are available without auto-installing"),
                            ("Silent Auto-Update", UpdateMode::SilentAuto, "Automatically upgrade non-running per-user apps when guards clear"),
                        ]
                        .into_iter()
                        .map(|(lbl, mode, hint)| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("upd-mode-{lbl}"),
                                lbl,
                                s.update_mode == mode,
                                None,
                                Some(hint),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.state.settings.update_mode = mode;
                                        app.state.save_settings();
                                        app.audit_setting_change("Update Policy", lbl);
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
                    .child(field_label("Check Schedule", cx))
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
                "Enable Windows Task Scheduler background update checks (runs headless even when Altair is closed)",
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
                    .child(field_label("Altair Self-Update", cx))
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
                            .label("Check Altair Update")
                            .tooltip("Query GitHub Releases now and open Changelog")
                            .on_click(move |_, _, cx| {
                                v_chk2.update(cx, |app, cx| {
                                    app.check_for_self_update(true, cx);
                                    app.navigate(Screen::Changelog, cx);
                                });
                            })
                    }),
            )
            .child(toggle_row(
                "gd-gaming",
                "Pause updates while Gaming / Fullscreen app active",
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
                "Pause on Metered / Hotspot Wi-Fi",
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
                "Pause on Battery Saver (<30%)",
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
                &format!("Quiet Hours ({}–{})", s.quiet_hours_start, s.quiet_hours_end),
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
                    .child(field_label("Quiet Window", cx))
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
                "Auto-Elevate Admin-Required Packages (Single & Batch UAC)",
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
                "Auto-ignore known self-updating apps (Discord, VS Code)",
                s.auto_ignore_self_updaters,
                Some("Avoid redundant WinGet upgrades on apps that update themselves"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.auto_ignore_self_updaters = c;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Auto-Ignore Self-Updaters",
                                if c { "Enabled" } else { "Disabled" },
                            );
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
                                    .label("Re-check Now")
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
    .child(settings_section(
        "Headless CLI & Automation Guide",
        render_headless_cli_card(view.clone(), cx),
        cx,
    ))
    .child(settings_section(
        "Ignored Updates & Skipped Versions",
        super::updates::render_suppressed_updates_card(state, "set", view.clone(), cx),
        cx,
    ))
}

fn render_headless_cli_card(view: Entity<AltairApp>, cx: &App) -> Div {
    let examples = [
        (
            "cli-sync",
            "Sync Remote Catalog",
            "altair.exe sync",
            "Fetch latest SHA-256 verified catalog.sqlite.zst from dcryptoniun/altair-catalog",
        ),
        (
            "cli-check",
            "Check Updates",
            "altair.exe check",
            "List pending WinGet updates respecting pinned & ignored lists",
        ),
        (
            "cli-update",
            "Update All",
            "altair.exe update --all",
            "Install pending WinGet updates headlessly from PowerShell or scripts",
        ),
        (
            "cli-export-json",
            "Export WinGet JSON",
            "altair.exe export --format winget-json --out apps.json",
            "Generate native winget import JSON snapshot of installed packages",
        ),
        (
            "cli-export-ps1",
            "Export .ps1 Script",
            "altair.exe export --format ps1 --out setup.ps1",
            "Generate a standalone PowerShell bootstrap installer script",
        ),
    ];

    v_flex()
        .gap_2p5()
        .w_full()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Run Altair directly from PowerShell or Windows Task Scheduler without opening the GUI window. Exit codes: 0 Ok, 1 Failed, 2 Invalid Args, 3 Provider Unavailable/Unsupported, 4 Partial Failure."),
        )
        .children(examples.into_iter().map(|(id, title, cmd, desc)| {
            let v_copy = view.clone();
            let cmd_str = cmd.to_string();
            div()
                .px_3()
                .py_2()
                .rounded(px(8.0))
                .bg(cx.theme().secondary)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py_0p5()
                                                .rounded(px(5.0))
                                                .bg(cx.theme().popover)
                                                .text_xs()
                                                .text_color(cx.theme().primary)
                                                .child(cmd),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(desc),
                                ),
                        )
                        .child(
                            Button::new(id)
                                .outline()
                                .xsmall()
                                .icon(IconName::Copy)
                                .label("Copy")
                                .tooltip("Copy CLI command to clipboard")
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        cmd_str.clone(),
                                    ));
                                    let copied_cmd = cmd_str.clone();
                                    v_copy.update(cx, |app, cx| {
                                        app.push_toast(
                                            None,
                                            format!("Copied `{copied_cmd}` to clipboard"),
                                            Some(ToastLevel::Success),
                                            cx,
                                        );
                                    });
                                }),
                        ),
                )
        }))
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Scheduler & URI flags: `--background-check` (Task Scheduler pass), `--minimized` (tray boot), `--open-window`, `--open-uri altair://updates`."),
        )
}

fn render_packages_hooks_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let s = &state.settings;
    let v_check_deps = view.clone();

    v_flex()
        .gap_4()
        .w_full()
        .child(settings_section(
            "System Package Manager Dependencies",
            v_flex()
                .gap_2p5()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Altair relies on WinGet for core storefront updates, with Scoop, Chocolatey, and Git supported cleanly."),
                        )
                        .child(
                            Button::new("deps-recheck")
                                .outline()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .loading(state.checking_pm_deps)
                                .label(if state.checking_pm_deps {
                                    "Checking..."
                                } else {
                                    "Check Dependencies"
                                })
                                .tooltip("Scan WinGet, Scoop, Chocolatey, and Git installation & versions")
                                .on_click(move |_, _, cx| {
                                    v_check_deps.update(cx, |app, cx| {
                                        app.refresh_pm_dependencies(cx);
                                    });
                                }),
                        ),
                )
                .child(if state.pm_dependencies.is_empty() {
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(if state.checking_pm_deps {
                            "Probing system package managers..."
                        } else {
                            "Click 'Check Dependencies' to scan installed package managers."
                        })
                        .into_any_element()
                } else {
                    v_flex()
                        .gap_2()
                        .children(state.pm_dependencies.iter().map(|dep| {
                            let kind = dep.kind;
                            let installed = dep.installed;
                            let busy_this = state.installing_pm_dep == Some(kind);
                            let busy_any = state.installing_pm_dep.is_some();
                            let v_act = view.clone();
                            let status_lbl = if installed {
                                dep.version
                                    .as_deref()
                                    .map(|v| format!("Installed v{v}"))
                                    .unwrap_or_else(|| "Installed".to_string())
                            } else if kind.is_core_dependency() {
                                "Missing (Required)".to_string()
                            } else {
                                "Not Installed".to_string()
                            };
                            let status_color = if installed {
                                cx.theme().success
                            } else if kind.is_core_dependency() {
                                cx.theme().danger
                            } else {
                                cx.theme().muted_foreground
                            };
                            div()
                                .p_3()
                                .rounded(px(8.0))
                                .bg(cx.theme().secondary)
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .gap_3()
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
                                                                .child(kind.display_name()),
                                                        )
                                                        .child(badge_pill(
                                                            &status_lbl,
                                                            status_color,
                                                            status_color.opacity(0.16),
                                                        ))
                                                        .when(kind.is_core_dependency(), |b| {
                                                            b.child(badge_pill(
                                                                "Core",
                                                                cx.theme().primary,
                                                                cx.theme().primary.opacity(0.14),
                                                            ))
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(
                                                            dep.exe_path
                                                                .as_ref()
                                                                .map(|p| {
                                                                    format!(
                                                                        "{} • {}",
                                                                        dep.note,
                                                                        p.display()
                                                                    )
                                                                })
                                                                .unwrap_or_else(|| dep.note.clone()),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "dep-act-{kind:?}"
                                            )))
                                            .when(!installed && kind.is_core_dependency(), |b| {
                                                b.primary()
                                            })
                                            .when(installed || !kind.is_core_dependency(), |b| {
                                                b.outline()
                                            })
                                            .xsmall()
                                            .loading(busy_this)
                                            .disabled(busy_any)
                                            .icon(if installed {
                                                IconName::RefreshCw
                                            } else {
                                                IconName::Download
                                            })
                                            .label(if busy_this {
                                                if installed {
                                                    "Updating..."
                                                } else {
                                                    "Installing..."
                                                }
                                            } else if installed {
                                                "Update"
                                            } else {
                                                "Install"
                                            })
                                            .tooltip(match (kind, installed) {
                                                (PackageManagerKind::Winget, false) => {
                                                    "Download & install Microsoft App Installer (WinGet)"
                                                }
                                                (PackageManagerKind::Winget, true) => {
                                                    "Check for WinGet / Microsoft.AppInstaller updates"
                                                }
                                                (PackageManagerKind::PowerShell7, false) => {
                                                    "Install PowerShell 7 (Microsoft.PowerShell) via WinGet or Scoop"
                                                }
                                                (PackageManagerKind::PowerShell7, true) => {
                                                    "Upgrade PowerShell 7 (pwsh) via WinGet or Scoop"
                                                }
                                                (PackageManagerKind::Scoop, false) => {
                                                    "Install Scoop via official get.scoop.sh PowerShell script"
                                                }
                                                (PackageManagerKind::Scoop, true) => {
                                                    "Run 'scoop update' to refresh Scoop and buckets"
                                                }
                                                (PackageManagerKind::Chocolatey, false) => {
                                                    "Install Chocolatey via UAC-elevated official script"
                                                }
                                                (PackageManagerKind::Chocolatey, true) => {
                                                    "Upgrade Chocolatey via UAC ('choco upgrade chocolatey')"
                                                }
                                                (PackageManagerKind::Git, false) => {
                                                    "Install Git.Git via WinGet or Scoop"
                                                }
                                                (PackageManagerKind::Git, true) => {
                                                    "Upgrade Git for Windows"
                                                }
                                            })
                                            .on_click(move |_, _, cx| {
                                                v_act.update(cx, |app, cx| {
                                                    app.install_or_update_pm_dependency(
                                                        kind, installed, cx,
                                                    );
                                                });
                                            }),
                                        ),
                                )
                        }))
                        .into_any_element()
                }),
            cx,
        ))
        .child(settings_section(
            "Enabled Package Sources",
            v_flex()
                .gap_3()
                .child(toggle_row(
                    "pm-winget",
                    "WinGet (Microsoft Official Source & source2.msix)",
                    s.enable_winget,
                    Some("Include WinGet catalog results and manage WinGet apps"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_winget = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Source: WinGet",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "pm-scoop",
                    "Scoop (Portable user-space apps, zero UAC)",
                    s.enable_scoop,
                    Some("Support installing and updating Scoop manifests"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_scoop = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Source: Scoop",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "pm-choco",
                    "Chocolatey (Legacy / Enterprise packages)",
                    s.enable_chocolatey,
                    Some("Enable Chocolatey packages as an optional source"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_chocolatey = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Source: Chocolatey",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "pm-gh",
                    "Direct GitHub Releases (Release notes & indie FOSS)",
                    s.enable_github_releases,
                    Some("Fetch release notes and portable GitHub release assets"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_github_releases = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Source: GitHub Releases",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                )),
            cx,
        ))
        .child(settings_section(
            "Install Defaults, Network, Cache & Hooks",
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(field_label("Default Scope", cx))
                        .children(
                            [
                                ("User (No UAC when possible)", InstallScope::User),
                                ("Machine (All Users)", InstallScope::Machine),
                            ]
                            .into_iter()
                            .map(|(lbl, sc)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("scope-{lbl}"),
                                    lbl,
                                    s.install_scope == sc,
                                    None,
                                    Some("Default --scope passed when installing new applications"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.install_scope = sc;
                                            app.state.save_settings();
                                            app.audit_setting_change("Default Install Scope", lbl);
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
                        .child(field_label("Architecture", cx))
                        .children(
                            [
                                ("Auto", TargetArch::Auto),
                                ("x64", TargetArch::X64),
                                ("arm64", TargetArch::Arm64),
                            ]
                            .into_iter()
                            .map(|(lbl, arch)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("arch-{lbl}"),
                                    lbl,
                                    s.target_arch == arch,
                                    None,
                                    Some("Preferred installer CPU architecture"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.target_arch = arch;
                                            app.state.save_settings();
                                            app.audit_setting_change("Target Architecture", lbl);
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(toggle_row(
                    "inst-portable",
                    "Prefer Portable (Scoop) when available",
                    s.prefer_portable_scoop,
                    Some("Favor zero-install portable builds whenever offered"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.prefer_portable_scoop = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Prefer Portable (Scoop)",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "inst-clean",
                    "Offer Clean Uninstall Leftover Scan after uninstalling",
                    s.clean_uninstall_scan,
                    Some("Scan AppData/ProgramData folders for leftovers after uninstalling an app"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.clean_uninstall_scan = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Clean Uninstall Leftover Scan",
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
                        .child(field_label("Parallel Queue", cx))
                        .children([1u8, 2, 3, 4, 5].into_iter().map(|n| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("par-{n}"),
                                &format!("{n} concurrent"),
                                s.max_parallel_downloads == n,
                                None,
                                Some("Maximum concurrent package manager operations"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.set_max_parallel_downloads(n, cx);
                                        app.audit_setting_change(
                                            "Parallel Queue Concurrency",
                                            &n.to_string(),
                                        );
                                    });
                                },
                            )
                        }))
                        .child({
                            let v_clr = view.clone();
                            Button::new("set-clear-cache")
                                .outline()
                                .xsmall()
                                .icon(IconName::Trash)
                                .label("Clear Cache")
                                .tooltip("Delete cached app icons, screenshots, and temp download files")
                                .on_click(move |_, window, cx| {
                                    v_clr.update(cx, |app, cx| app.clear_app_cache(window, cx));
                                })
                        }),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label("Cache Limit", cx))
                        .children([256u32, 512, 1024, 2048].into_iter().map(|mb| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("cache-{mb}"),
                                &format!("{mb} MB"),
                                s.cache_limit_mb == mb,
                                None,
                                Some("Maximum local disk space used for cached icons and screenshots"),
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.set_cache_limit_mb(mb, cx);
                                        app.audit_setting_change("Cache Limit", &format!("{mb} MB"));
                                    });
                                },
                            )
                        })),
                )
                .child({
                    let v_prx = view.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(field_label("HTTP Proxy URL", cx))
                        .child(div().flex_1().child(Input::new(&app_root.proxy_url_input).cleanable(true)))
                        .child(
                            Button::new("set-apply-proxy")
                                .outline()
                                .xsmall()
                                .label("Apply Proxy")
                                .tooltip("Route Altair HTTP downloads and API checks via this proxy")
                                .on_click(move |_, window, cx| {
                                    v_prx.update(cx, |app, cx| app.apply_proxy_setting(window, cx));
                                }),
                        )
                })
                .child({
                    let v_cat = view.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label("Catalog Feed URL", cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(220.0))
                                .child(Input::new(&app_root.catalog_url_input).cleanable(true)),
                        )
                        .child(
                            Button::new("set-sync-catalog")
                                .outline()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .label(if state.syncing_remote_catalog {
                                    "Checking..."
                                } else {
                                    "Check Catalog Updates"
                                })
                                .tooltip("Check & apply remote .zst catalog updates without updating Altair")
                                .on_click(move |_, _, cx| {
                                    v_cat.update(cx, |app, cx| {
                                        app.check_remote_catalog_update(cx);
                                    });
                                }),
                        )
                })
                .child(toggle_row(
                    "inst-pwsh7",
                    "Prefer PowerShell 7 (pwsh.exe) for Elevated Runners & Hooks",
                    s.prefer_pwsh7,
                    Some("Use installed PowerShell 7.x automatically for faster UAC execution and UTF-8 logging, with automatic 5.1 fallback"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.prefer_pwsh7 = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Prefer PowerShell 7",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "cat-auto-sync",
                    "Auto-Sync External Remote Catalog (altair-catalog) on Startup",
                    s.auto_sync_remote_catalog,
                    Some("Automatically check dcryptoniun/altair-catalog for nightly SHA-256 verified catalog updates"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.auto_sync_remote_catalog = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "Auto-Sync Remote Catalog",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "inst-hooks-enable",
                    "Enable Pre/Post-Install PowerShell Hooks (runs on Install & Update)",
                    s.enable_install_hooks,
                    Some("Execute custom PowerShell commands before or after package operations"),
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_install_hooks = c;
                                app.state.save_settings();
                                app.audit_setting_change(
                                    "PowerShell Install Hooks",
                                    if c { "Enabled" } else { "Disabled" },
                                );
                                cx.notify();
                            })
                        }
                    },
                ))
                .when(s.enable_install_hooks, |this| {
                    let v_hk = view.clone();
                    this.child(
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(2)
                                    .gap_2()
                                    .child(Input::new(&app_root.pre_hook_input).cleanable(true))
                                    .child(Input::new(&app_root.post_hook_input).cleanable(true)),
                            )
                            .child(
                                h_flex().justify_end().child(
                                    Button::new("set-save-hooks")
                                        .outline()
                                        .xsmall()
                                        .label("Save Install Hooks")
                                        .tooltip("Persist pre/post PowerShell hooks")
                                        .on_click(move |_, window, cx| {
                                            v_hk.update(cx, |app, cx| {
                                                app.save_install_hooks(window, cx);
                                            });
                                        }),
                                ),
                            ),
                    )
                }),
            cx,
        ))
}

fn render_logs_queue_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let s = &state.settings;
    let v_open_logs = view.clone();
    let v_exp_logs = view.clone();
    let v_clr_logs = view.clone();
    let v_clr_q = view.clone();

    v_flex()
        .gap_4()
        .w_full()
        .child(settings_section(
            "Activity Queue Auto-Removal",
            v_flex()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Automatically removes aged task cards & terminal stream output from the Activity Queue screen after the selected interval. Persistent Audit Logs remain preserved."),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label("Auto-Remove After", cx))
                        .children(
                            [
                                (0u32, "Off (Manual)"),
                                (5, "5 min"),
                                (15, "15 min"),
                                (30, "30 min"),
                                (60, "1 hour"),
                                (1440, "24 hours"),
                            ]
                            .into_iter()
                            .map(|(mins, lbl)| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("q-autoclr-{mins}"),
                                    lbl,
                                    s.queue_auto_clear_minutes == mins,
                                    None,
                                    Some("Prune finished Activity Queue entries once older than this duration"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.queue_auto_clear_minutes = mins;
                                            app.state.save_settings();
                                            app.audit_setting_change("Queue Auto-Remove Interval", lbl);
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
                        .child(field_label("Removal Scope", cx))
                        .children(
                            [
                                QueueAutoClearScope::CompletedOnly,
                                QueueAutoClearScope::AllFinished,
                            ]
                            .into_iter()
                            .map(|scope| {
                                let v = view.clone();
                                filter_chip_with_hint(
                                    &format!("q-clrscope-{scope:?}"),
                                    scope.display_label(),
                                    s.queue_auto_clear_scope == scope,
                                    None,
                                    Some("Choose whether failed/cancelled queue entries are also auto-pruned"),
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.queue_auto_clear_scope = scope;
                                            app.state.save_settings();
                                            app.audit_setting_change(
                                                "Queue Auto-Remove Scope",
                                                scope.display_label(),
                                            );
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        )
                        .child(
                            Button::new("set-q-clear-now")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Trash)
                                .label("Clear Completed Queue Now")
                                .tooltip("Immediately remove all finished entries from Activity Queue")
                                .on_click(move |_, _, cx| {
                                    v_clr_q.update(cx, |app, cx| {
                                        app.state.queue.retain(|t| t.status.is_active());
                                        cx.notify();
                                    });
                                }),
                        ),
                ),
            cx,
        ))
        .child(settings_section(
            "Persistent Audit Logs",
            v_flex()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "Currently storing {} event(s) at {} (tracks settings changes, installs, updates, uninstalls, ignores, pins, and errors).",
                            state.audit_logs.len(),
                            state.paths.audit_log_path().display()
                        )),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("set-open-logs")
                                .primary()
                                .small()
                                .icon(IconName::ScrollText)
                                .label("Open Audit Logs Page")
                                .tooltip("Browse, filter, and search recorded application & package history")
                                .on_click(move |_, _, cx| {
                                    v_open_logs.update(cx, |app, cx| {
                                        app.navigate(Screen::Logs, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("set-export-logs")
                                .outline()
                                .small()
                                .icon(IconName::Download)
                                .label("Export Audit Log")
                                .tooltip("Save audit log history to a .txt or .jsonl file")
                                .on_click(move |_, window, cx| {
                                    v_exp_logs.update(cx, |app, cx| app.export_audit_logs(window, cx));
                                }),
                        )
                        .child(
                            Button::new("set-clear-logs")
                                .danger()
                                .ghost()
                                .small()
                                .icon(IconName::Trash)
                                .label("Clear Audit History")
                                .tooltip("Erase stored audit history from disk")
                                .on_click(move |_, _, cx| {
                                    v_clr_logs.update(cx, |app, cx| app.clear_audit_logs(cx));
                                }),
                        ),
                ),
            cx,
        ))
}

fn render_shortcuts_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    let state = &app_root.state;
    let s = &state.settings;

    v_flex().gap_4().w_full().child(settings_section(
        "Keyboard Shortcuts",
        v_flex()
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Click 'Rebind' and press any key combination (e.g., Ctrl+B). Built-in navigation: Ctrl+1–Ctrl+9 switch screens (Ctrl+9: Startup Apps), Esc goes back from App Detail, F5 refreshes."),
            )
            .child(shortcut_row(
                "Toggle Sidebar (Collapse / Expand)",
                ShortcutAction::ToggleSidebar,
                &s.shortcuts.toggle_sidebar,
                state.capturing_shortcut,
                view.clone(),
                cx,
            ))
            .child(shortcut_row(
                "Manual Inventory & Update Refresh",
                ShortcutAction::Refresh,
                &s.shortcuts.refresh,
                state.capturing_shortcut,
                view.clone(),
                cx,
            ))
            .child(shortcut_row(
                "Open Command Palette",
                ShortcutAction::CommandPalette,
                &s.shortcuts.command_palette,
                state.capturing_shortcut,
                view.clone(),
                cx,
            ))
            .child(shortcut_row(
                "Focus Global Search Bar",
                ShortcutAction::FocusSearch,
                &s.shortcuts.focus_search,
                state.capturing_shortcut,
                view.clone(),
                cx,
            ))
            .child({
                let v_reset = view.clone();
                h_flex().justify_end().child(
                    Button::new("sc-reset")
                        .outline()
                        .xsmall()
                        .label("Reset Shortcuts to Defaults")
                        .tooltip("Restore default Ctrl+K, Ctrl+B, Ctrl+R, and Ctrl+F bindings")
                        .on_click(move |_, _, cx| {
                            v_reset.update(cx, |app, cx| {
                                app.state.settings.shortcuts = KeyboardShortcuts::default();
                                app.state.capturing_shortcut = None;
                                app.state.save_settings();
                                app.audit_setting_change("Keyboard Shortcuts", "Reset to Defaults");
                                cx.notify();
                            });
                        }),
                )
            }),
        cx,
    ))
}

fn field_label(label: &str, cx: &App) -> Div {
    div()
        .text_xs()
        .w(px(140.0))
        .text_color(cx.theme().muted_foreground)
        .child(label.to_string())
}

fn shortcut_row(
    label: &str,
    action: ShortcutAction,
    binding: &str,
    capturing: Option<ShortcutAction>,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let is_capturing = capturing == Some(action);
    h_flex()
        .justify_between()
        .items_center()
        .py_1()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().foreground)
                .child(label.to_string()),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(badge_pill(
                    &if is_capturing {
                        "Press keys... (Esc cancel)".to_string()
                    } else {
                        KeyboardShortcuts::format_display(binding)
                    },
                    if is_capturing {
                        cx.theme().primary
                    } else {
                        cx.theme().foreground
                    },
                    cx.theme().secondary,
                ))
                .child(
                    Button::new(SharedString::from(format!("sc-rebind-{action:?}")))
                        .outline()
                        .xsmall()
                        .label(if is_capturing { "Cancel" } else { "Rebind" })
                        .tooltip("Click and press a new key combination")
                        .on_click(move |_, _, cx| {
                            view.update(cx, |app, cx| {
                                app.state.capturing_shortcut =
                                    if is_capturing { None } else { Some(action) };
                                cx.notify();
                            });
                        }),
                ),
        )
}

fn settings_section(title: &str, body: impl IntoElement, cx: &App) -> Div {
    div()
        .p_5()
        .rounded(px(12.0))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            v_flex()
                .gap_3()
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(title.to_string()),
                )
                .child(body),
        )
}

fn toggle_row(
    id: &str,
    label: &str,
    checked: bool,
    hint: Option<&str>,
    cx: &App,
    on_change: impl Fn(bool, &mut App) + 'static,
) -> Stateful<Div> {
    let hint_owned = hint.map(SharedString::from);
    h_flex()
        .id(SharedString::from(format!("row-{id}")))
        .justify_between()
        .items_center()
        .py_1()
        .when_some(hint_owned, |this, text| {
            this.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        })
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().foreground)
                .child(label.to_string()),
        )
        .child(
            Switch::new(SharedString::from(id.to_string()))
                .checked(checked)
                .on_change(move |val, _, cx| on_change(*val, cx)),
        )
}
