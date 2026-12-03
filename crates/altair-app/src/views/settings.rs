use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip};
use crate::state::ShortcutAction;
use altair_core::{
    BackdropMode, CardDensity, InstallScope, KeyboardShortcuts, NotificationPlacement,
    SelfUpdateMode, TargetArch, UpdateMode, UpdateSchedule, normalize_hex_color,
    parse_hex_u32_rgba,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Screen 8: Deep Settings & Customizations.
pub fn render_settings(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> impl IntoElement {
    let state = &app_root.state;
    let s = &state.settings;

    v_flex()
        .gap_5()
        .w_full()
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_xl()
                        .font_bold()
                        .text_color(cx.theme().foreground)
                        .child("Settings & Customization"),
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
        // 1. Appearance & Themes
        .child(settings_section(
            "Appearance & Themes",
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
                                    filter_chip(
                                        &format!("thm-{}", name),
                                        &chip_label,
                                        active,
                                        None,
                                        cx,
                                        move |window, cx| {
                                            let n = name.clone();
                                            v.update(cx, |app, cx| {
                                                app.select_theme(&n, window, cx)
                                            });
                                        },
                                    )
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Window Backdrop"),
                        )
                        .children(
                            [
                                ("Mica", BackdropMode::Mica),
                                ("Acrylic", BackdropMode::Acrylic),
                                ("Solid", BackdropMode::Solid),
                            ]
                            .into_iter()
                            .map(|(lbl, mode)| {
                                let v = view.clone();
                                filter_chip(
                                    &format!("bd-{lbl}"),
                                    lbl,
                                    s.backdrop == mode,
                                    None,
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Card Density"),
                        )
                        .children(
                            [
                                ("Compact", CardDensity::Compact),
                                ("Comfortable", CardDensity::Comfortable),
                                ("Spacious", CardDensity::Spacious),
                            ]
                            .into_iter()
                            .map(|(lbl, d)| {
                                let v = view.clone();
                                filter_chip(
                                    &format!("dens-{lbl}"),
                                    lbl,
                                    s.card_density == d,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.card_density = d;
                                            app.state.save_settings();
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("UI Font Scale"),
                        )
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
                                filter_chip(
                                    &format!("scale-{lbl}"),
                                    lbl,
                                    (s.sanitized_font_scale() - sc).abs() < 0.02,
                                    None,
                                    cx,
                                    move |window, cx| {
                                        v.update(cx, |app, cx| {
                                            app.set_font_scale(sc, window, cx)
                                        });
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
                                .child(
                                    div()
                                        .text_xs()
                                        .w(px(140.0))
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Custom Accent"),
                                )
                                .child({
                                    let v_def = view.clone();
                                    filter_chip(
                                        "acc-default",
                                        "Theme Default",
                                        s.custom_accent_hex.is_none() && !s.sync_windows_accent,
                                        None,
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
                                        let color_u32 =
                                            parse_hex_u32_rgba(hex).unwrap_or(0x6366_F1FF);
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
                    "Reduced Motion (disable spring/transition effects)",
                    s.reduced_motion,
                    cx,
                    {
                        let v = view.clone();
                        move |checked, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.reduced_motion = checked;
                                app.state.save_settings();
                                cx.notify();
                            });
                        }
                    },
                ))
                .child(toggle_row(
                    "set-os-motion",
                    "Respect Windows Visual Effects 'Animation effects' preference",
                    s.respect_os_reduced_motion,
                    cx,
                    {
                        let v = view.clone();
                        move |checked, cx| {
                            v.update(cx, |app, cx| {
                                app.set_respect_os_reduced_motion(checked, cx);
                            });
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
                    cx,
                    {
                        let v = view.clone();
                        move |checked, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.auto_fetch_icons = checked;
                                app.state.save_settings();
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
                    cx,
                    {
                        let v = view.clone();
                        move |checked, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.auto_fetch_screenshots = checked;
                                app.state.save_settings();
                                cx.notify();
                            });
                        }
                    },
                )),
            cx,
        ))
        // 2. Package Managers
        .child(settings_section(
            "Package Managers",
            v_flex()
                .gap_3()
                .child(toggle_row(
                    "pm-winget",
                    "WinGet (Microsoft Official Source & source2.msix)",
                    s.enable_winget,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_winget = c;
                                app.state.save_settings();
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "pm-scoop",
                    "Scoop (Portable user-space apps, zero UAC)",
                    s.enable_scoop,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_scoop = c;
                                app.state.save_settings();
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "pm-choco",
                    "Chocolatey (Legacy / Enterprise packages)",
                    s.enable_chocolatey,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_chocolatey = c;
                                app.state.save_settings();
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "pm-gh",
                    "Direct GitHub Releases (Release notes & indie FOSS)",
                    s.enable_github_releases,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_github_releases = c;
                                app.state.save_settings();
                                cx.notify();
                            })
                        }
                    },
                )),
            cx,
        ))
        // 3. Auto-Updates & Smart Guards
        .child(settings_section(
            "Auto-Updates & Smart Guards",
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Update Policy"),
                        )
                        .children(
                            [
                                ("Manual Only", UpdateMode::Manual),
                                ("Notify Me", UpdateMode::Notify),
                                ("Silent Auto-Update", UpdateMode::SilentAuto),
                            ]
                            .into_iter()
                            .map(|(lbl, mode)| {
                                let v = view.clone();
                                filter_chip(
                                    &format!("upd-mode-{lbl}"),
                                    lbl,
                                    s.update_mode == mode,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.update_mode = mode;
                                            app.state.save_settings();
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Check Schedule"),
                        )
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
                                filter_chip(
                                    &format!("upd-sched-{sched:?}"),
                                    sched.display_label(),
                                    s.update_schedule == sched,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.update_schedule = sched;
                                            app.state.save_settings();
                                            if app.state.settings.background_scheduler_enabled {
                                                let _ = altair_pm::sync_background_scheduler(
                                                    true, sched,
                                                );
                                            }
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
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.set_background_scheduler(c, cx);
                            });
                        }
                    },
                ))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Altair Self-Update"),
                        )
                        .children(
                            [
                                SelfUpdateMode::AutoDownloadPrompt,
                                SelfUpdateMode::Notify,
                                SelfUpdateMode::Manual,
                            ]
                            .into_iter()
                            .map(|mode| {
                                let v = view.clone();
                                filter_chip(
                                    &format!("self-upd-{mode:?}"),
                                    mode.display_label(),
                                    s.self_update_mode == mode,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.self_update_mode = mode;
                                            app.state.save_settings();
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        )
                        .child({
                            let v_chk = view.clone();
                            Button::new("set-check-altair-update")
                                .outline()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .label("Check Altair Update")
                                .on_click(move |_, _, cx| {
                                    v_chk.update(cx, |app, cx| {
                                        app.check_for_self_update(true, cx);
                                        app.navigate(crate::state::Screen::Changelog, cx);
                                    });
                                })
                        }),
                )
                .child(toggle_row(
                    "gd-gaming",
                    "Pause updates while Gaming / Fullscreen app active",
                    s.pause_on_gaming_fullscreen,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.pause_on_gaming_fullscreen = c;
                                app.state.refresh_guard_status();
                                app.state.save_settings();
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "gd-metered",
                    "Pause on Metered / Hotspot Wi-Fi",
                    s.pause_on_metered_network,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.pause_on_metered_network = c;
                                app.state.refresh_guard_status();
                                app.state.save_settings();
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "gd-battery",
                    "Pause on Battery Saver (<30%)",
                    s.pause_on_low_battery,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.pause_on_low_battery = c;
                                app.state.refresh_guard_status();
                                app.state.save_settings();
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "gd-quiet",
                    &format!(
                        "Quiet Hours ({}–{})",
                        s.quiet_hours_start, s.quiet_hours_end
                    ),
                    s.quiet_hours_enabled,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.quiet_hours_enabled = c;
                                app.state.refresh_guard_status();
                                app.state.save_settings();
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Quiet Window"),
                        )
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
                                let active =
                                    s.quiet_hours_start == st && s.quiet_hours_end == en;
                                filter_chip(
                                    &format!("qh-{st}-{en}"),
                                    lbl,
                                    active,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.quiet_hours_enabled = true;
                                            app.state.settings.quiet_hours_start = st.to_string();
                                            app.state.settings.quiet_hours_end = en.to_string();
                                            app.state.refresh_guard_status();
                                            app.state.save_settings();
                                            cx.notify();
                                        });
                                    },
                                )
                            }),
                        ),
                )
                .child(toggle_row(
                    "gd-self",
                    "Auto-ignore known self-updating apps (Discord, VS Code)",
                    s.auto_ignore_self_updaters,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.auto_ignore_self_updaters = c;
                                app.state.save_settings();
                                cx.notify();
                            })
                        }
                    },
                ))
                .child({
                    let g = &state.guard_status;
                    let power_lbl = match (g.on_ac_power, g.battery_percent) {
                        (true, Some(p)) => format!("Power: AC ({p}%)"),
                        (true, None) => "Power: AC".to_string(),
                        (false, Some(p)) => format!("Power: Battery {p}%"),
                        (false, None) => "Power: Battery".to_string(),
                    };
                    let net_lbl = if g.is_metered_network {
                        "Network: Metered".to_string()
                    } else {
                        "Network: Unrestricted".to_string()
                    };
                    let fs_lbl = if g.is_gaming_or_fullscreen {
                        "Fullscreen: Active".to_string()
                    } else {
                        "Fullscreen: Idle".to_string()
                    };
                    let v_chk = view.clone();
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
                                            &net_lbl,
                                            cx.theme().muted_foreground,
                                            cx.theme().popover,
                                        ))
                                        .child(badge_pill(
                                            &fs_lbl,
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
                                        .on_click(move |_, _, cx| {
                                            v_chk.update(cx, |app, cx| {
                                                app.recheck_guards_and_processes(cx);
                                            });
                                        }),
                                ),
                        )
                }),
            cx,
        ))
        // 4. Install & Uninstall Defaults
        .child(settings_section(
            "Install & Uninstall Defaults",
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Default Scope"),
                        )
                        .children(
                            [
                                ("User (No UAC when possible)", InstallScope::User),
                                ("Machine (All Users)", InstallScope::Machine),
                            ]
                            .into_iter()
                            .map(|(lbl, sc)| {
                                let v = view.clone();
                                filter_chip(
                                    &format!("scope-{lbl}"),
                                    lbl,
                                    s.install_scope == sc,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.install_scope = sc;
                                            app.state.save_settings();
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Architecture"),
                        )
                        .children(
                            [
                                ("Auto", TargetArch::Auto),
                                ("x64", TargetArch::X64),
                                ("arm64", TargetArch::Arm64),
                            ]
                            .into_iter()
                            .map(|(lbl, arch)| {
                                let v = view.clone();
                                filter_chip(
                                    &format!("arch-{lbl}"),
                                    lbl,
                                    s.target_arch == arch,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.state.settings.target_arch = arch;
                                            app.state.save_settings();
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
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.prefer_portable_scoop = c;
                                app.state.save_settings();
                                cx.notify();
                            })
                        }
                    },
                ))
                .child(toggle_row(
                    "inst-clean",
                    "Offer Clean Uninstall Leftover Scan after uninstalling",
                    s.clean_uninstall_scan,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.clean_uninstall_scan = c;
                                app.state.save_settings();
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Parallel Queue"),
                        )
                        .children([1u8, 2, 3, 4, 5].into_iter().map(|n| {
                            let v = view.clone();
                            filter_chip(
                                &format!("par-{n}"),
                                &format!("{n} concurrent"),
                                s.max_parallel_downloads == n,
                                None,
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.set_max_parallel_downloads(n, cx);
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Cache Limit"),
                        )
                        .children([256u32, 512, 1024, 2048].into_iter().map(|mb| {
                            let v = view.clone();
                            filter_chip(
                                &format!("cache-{mb}"),
                                &format!("{mb} MB"),
                                s.cache_limit_mb == mb,
                                None,
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| app.set_cache_limit_mb(mb, cx));
                                },
                            )
                        })),
                )
                .child({
                    let v_prx = view.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("HTTP Proxy URL"),
                        )
                        .child(div().flex_1().child(Input::new(&app_root.proxy_url_input).cleanable(true)))
                        .child(
                            Button::new("set-apply-proxy")
                                .outline()
                                .xsmall()
                                .label("Apply Proxy")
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Catalog Feed URL"),
                        )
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
                                .on_click(move |_, _, cx| {
                                    v_cat.update(cx, |app, cx| {
                                        app.check_remote_catalog_update(cx);
                                    });
                                }),
                        )
                })
                .child(toggle_row(
                    "inst-hooks-enable",
                    "Enable Pre/Post-Install PowerShell Hooks (runs on Install & Update)",
                    s.enable_install_hooks,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.enable_install_hooks = c;
                                app.state.save_settings();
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
        // 5. Keyboard Shortcuts
        .child(settings_section(
            "Keyboard Shortcuts",
            v_flex()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Click 'Rebind' and press any key combination (e.g., Ctrl+B). F5 also triggers Manual Refresh."),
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
                            .on_click(move |_, _, cx| {
                                v_reset.update(cx, |app, cx| {
                                    app.state.settings.shortcuts = KeyboardShortcuts::default();
                                    app.state.capturing_shortcut = None;
                                    app.state.save_settings();
                                    cx.notify();
                                });
                            }),
                    )
                }),
            cx,
        ))
        // 6. System Integration, Startup & Notifications
        .child(settings_section(
            "System Integration, Startup & Notifications",
            v_flex()
                .gap_3()
                .child(toggle_row(
                    "sys-autostart",
                    "Auto-start Altair when signing in to Windows",
                    s.launch_at_login,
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Startup Mode"),
                        )
                        .children(
                            [
                                ("Start in Window", false),
                                ("Start Minimized to Tray", true),
                            ]
                            .into_iter()
                            .map(|(lbl, minimized)| {
                                let v = view.clone();
                                filter_chip(
                                    &format!("sys-start-min-{minimized}"),
                                    lbl,
                                    s.start_minimized_to_tray == minimized,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        v.update(cx, |app, cx| {
                                            app.set_start_minimized(minimized, cx)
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
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.minimize_to_tray_on_close = c;
                                app.state.save_settings();
                                cx.notify();
                            });
                        }
                    },
                ))
                .child(toggle_row(
                    "sys-toasts",
                    "Enable Desktop & In-App Notifications",
                    s.toast_notifications,
                    cx,
                    {
                        let v = view.clone();
                        move |c, cx| {
                            v.update(cx, |app, cx| {
                                app.state.settings.toast_notifications = c;
                                app.state.save_settings();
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Toast Placement"),
                        )
                        .children(NotificationPlacement::all().into_iter().map(|pl| {
                            let v = view.clone();
                            filter_chip(
                                &format!("toast-pl-{pl:?}"),
                                pl.display_label(),
                                s.notification_placement == pl,
                                None,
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
                        .child(
                            div()
                                .text_xs()
                                .w(px(140.0))
                                .text_color(cx.theme().muted_foreground)
                                .child("Toast Duration"),
                        )
                        .children([3u8, 5, 8, 12].into_iter().map(|secs| {
                            let v = view.clone();
                            filter_chip(
                                &format!("toast-dur-{secs}"),
                                &format!("{secs}s"),
                                s.sanitized_notification_duration() == u64::from(secs),
                                None,
                                cx,
                                move |_, cx| {
                                    v.update(cx, |app, cx| {
                                        app.state.settings.notification_duration_secs = secs;
                                        app.state.save_settings();
                                        cx.notify();
                                    });
                                },
                            )
                        })),
                )
                .child({
                    let startup_registered = altair_pm::is_launch_at_login_registered();
                    let is_elevated = altair_pm::is_running_elevated();
                    let v_test = view.clone();
                    let v_elev = view.clone();
                    let v_hide = view.clone();
                    let v_quit = view.clone();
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
                                            .child("Windows UIPI may block non-admin screenshot or global hotkeys while an elevated window is focused. Standard mode is recommended; WinGet prompts UAC when needed."),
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
                                                .on_click(move |_, _, cx| {
                                                    v_test.update(cx, |app, cx| {
                                                        app.send_test_notification(cx);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("sys-hide-tray")
                                                .ghost()
                                                .xsmall()
                                                .label("Hide to Tray")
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
                                                .on_click(move |_, _, cx| {
                                                    v_quit.update(cx, |app, cx| {
                                                        app.quit_app(cx);
                                                    });
                                                }),
                                        ),
                                ),
                        )
                }),
            cx,
        ))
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
    cx: &App,
    on_change: impl Fn(bool, &mut App) + 'static,
) -> Div {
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
            Switch::new(SharedString::from(id.to_string()))
                .checked(checked)
                .on_change(move |val, _, cx| on_change(*val, cx)),
        )
}
