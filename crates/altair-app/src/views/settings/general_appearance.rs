use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use altair_core::{
    BackdropMode, CardDensity, NotificationPlacement, SearchBarWidth, normalize_hex_color,
    parse_hex_u32_rgba,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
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
                                        .xsmall()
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
                                        .xsmall()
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
                                .ghost()
                                .xsmall()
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
                                                    .xsmall()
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
                                                .xsmall()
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
                                                .ghost()
                                                .xsmall()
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
                                                .ghost()
                                                .xsmall()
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
                ))
                .child(toggle_row(
                    "gen-skip-self-updaters",
                    &state.t("settings-skip-self-updaters"),
                    s.auto_ignore_self_updaters,
                    Some("Hide and skip apps that manage their own updates automatically"),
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
                            });
                        }
                    },
                )),
            cx,
        ))
}

pub(super) fn render_appearance_tab(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let state = &app_root.state;
    let s = &state.settings;

    v_flex().gap_4().w_full().child(settings_section(
        &state.t("settings-appearance-section"),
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
                                    .child(state.t("settings-themes-label")),
                            )
                            .child({
                                let v_imp_thm = view.clone();
                                Button::new("set-import-theme")
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::Upload)
                                    .label(state.t("settings-import-theme"))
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
                    .child(field_label(&state.t("settings-backdrop-label"), cx))
                    .children(
                        [
                            (state.t("settings-backdrop-mica"), BackdropMode::Mica),
                            (state.t("settings-backdrop-acrylic"), BackdropMode::Acrylic),
                            (state.t("settings-backdrop-solid"), BackdropMode::Solid),
                        ]
                        .into_iter()
                        .map(|(lbl, mode)| {
                            let v = view.clone();
                            filter_chip_with_hint(
                                &format!("bd-{mode:?}"),
                                &lbl,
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
                    .child(field_label(&state.t("settings-density-label"), cx))
                    .children(
                        [
                            (state.t("settings-density-compact"), CardDensity::Compact),
                            (
                                state.t("settings-density-comfortable"),
                                CardDensity::Comfortable,
                            ),
                            (state.t("settings-density-spacious"), CardDensity::Spacious),
                        ]
                        .into_iter()
                        .map(|(lbl, d)| {
                            let v = view.clone();
                            let audit_lbl = lbl.clone();
                            filter_chip_with_hint(
                                &format!("dens-{d:?}"),
                                &lbl,
                                s.card_density == d,
                                None,
                                Some("Adjust card & row spacing across Browse and Library"),
                                cx,
                                move |_, cx| {
                                    let al = audit_lbl.clone();
                                    v.update(cx, |app, cx| {
                                        app.state.settings.card_density = d;
                                        app.state.save_settings();
                                        app.audit_setting_change("Card Density", &al);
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
                    .child(field_label(&state.t("settings-search-width-label"), cx))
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
                    .child(field_label(&state.t("settings-font-scale-label"), cx))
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
                            .child(field_label(&state.t("settings-accent-label"), cx))
                            .child({
                                let v_def = view.clone();
                                filter_chip_with_hint(
                                    "acc-default",
                                    &state.t("settings-accent-default"),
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
                                    .label(state.t("settings-accent-apply"))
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
                &state.t("settings-reduced-motion"),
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
                &state.t("settings-os-motion"),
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
                            .child(state.t("settings-sync-win-accent")),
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
                &state.t("settings-fetch-icons"),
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
                &state.t("settings-fetch-shots"),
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
