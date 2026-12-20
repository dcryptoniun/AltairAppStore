use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::views::settings::{field_label, settings_section, toggle_row};
use altair_core::{InstallScope, TargetArch};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

pub(super) fn render_install_defaults_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let usage_label = state.cache_usage_bytes.map(|b| {
        let mb = b as f64 / (1024.0 * 1024.0);
        format!("{mb:.1} MB / {} MB used", s.cache_limit_mb)
    });

    settings_section(
        &state.t("settings-install-defaults-section"),
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label(&state.t("settings-scope-label"), cx))
                    .children(
                        [
                            (state.t("settings-scope-user"), InstallScope::User),
                            (state.t("settings-scope-machine"), InstallScope::Machine),
                        ]
                        .into_iter()
                        .map(|(lbl, sc)| {
                            let v = view.clone();
                            let audit_lbl = lbl.clone();
                            filter_chip_with_hint(
                                &format!("scope-{sc:?}"),
                                &lbl,
                                s.install_scope == sc,
                                None,
                                Some("Default --scope passed when installing new applications"),
                                cx,
                                move |_, cx| {
                                    let al = audit_lbl.clone();
                                    v.update(cx, |app, cx| {
                                        app.state.settings.install_scope = sc;
                                        app.state.save_settings();
                                        app.audit_setting_change("Default Install Scope", &al);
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
                    .child(field_label(&state.t("settings-arch-label"), cx))
                    .children(
                        [
                            (state.t("settings-arch-auto"), TargetArch::Auto),
                            ("x64".to_string(), TargetArch::X64),
                            ("arm64".to_string(), TargetArch::Arm64),
                        ]
                        .into_iter()
                        .map(|(lbl, arch)| {
                            let v = view.clone();
                            let audit_lbl = lbl.clone();
                            filter_chip_with_hint(
                                &format!("arch-{arch:?}"),
                                &lbl,
                                s.target_arch == arch,
                                None,
                                Some("Preferred installer CPU architecture"),
                                cx,
                                move |_, cx| {
                                    let al = audit_lbl.clone();
                                    v.update(cx, |app, cx| {
                                        app.state.settings.target_arch = arch;
                                        app.state.save_settings();
                                        app.audit_setting_change("Target Architecture", &al);
                                        cx.notify();
                                    });
                                },
                            )
                        }),
                    ),
            )
            .child(toggle_row(
                "inst-portable",
                &state.t("settings-prefer-scoop"),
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
                "inst-no-desktop",
                &state.t("settings-no-desktop-lnk"),
                s.no_desktop_shortcut,
                Some("Automatically suppress newly created .lnk/.url icons added to User or Public Desktop"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.no_desktop_shortcut = c;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Skip Desktop Shortcuts",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_row(
                "inst-no-startmenu",
                &state.t("settings-no-startmenu-lnk"),
                s.no_start_menu_shortcuts,
                Some("Suppress newly created Start Menu program shortcuts added by installers"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.no_start_menu_shortcuts = c;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Skip Start Menu Shortcuts",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_row(
                "inst-interactive",
                &state.t("settings-interactive-installs"),
                s.default_interactive_installs,
                Some("Pass --interactive instead of --silent when installing apps (can be overridden per app)"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.default_interactive_installs = c;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Default Interactive Installers",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_row(
                "inst-skip-hash",
                &state.t("settings-skip-hash"),
                s.default_skip_hash_check,
                Some("Not recommended — disables checksum failure blocks unless overridden per app"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.default_skip_hash_check = c;
                            app.state.save_settings();
                            app.audit_setting_change(
                                "Skip Installer Hash Check",
                                if c { "Enabled" } else { "Disabled" },
                            );
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_row(
                "inst-clean",
                &state.t("settings-clean-uninstall"),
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
                    .child(field_label(&state.t("settings-parallel-queue-label"), cx))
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
                    })),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label(&state.t("settings-cache-limit-label"), cx))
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
                    }))
                    .child({
                        let v_clr = view.clone();
                        Button::new("set-clear-cache")
                            .outline()
                            .small()
                            .icon(IconName::Trash)
                            .label(state.t("settings-btn-clear-cache"))
                            .tooltip("Delete cached app icons, screenshots, and temp download files")
                            .on_click(move |_, window, cx| {
                                v_clr.update(cx, |app, cx| app.clear_app_cache(window, cx));
                            })
                    })
                    .child(if let Some(usage) = usage_label {
                        badge_pill(
                            &usage,
                            cx.theme().muted_foreground,
                            cx.theme().secondary,
                        )
                        .into_any_element()
                    } else {
                        let v_measure = view.clone();
                        Button::new("set-measure-cache")
                            .ghost()
                            .xsmall()
                            .label("Measure usage")
                            .on_click(move |_, _, cx| {
                                v_measure.update(cx, |app, cx| app.refresh_cache_usage(cx));
                            })
                            .into_any_element()
                    }),
            ),
        cx,
    )
    .into_any_element()
}
