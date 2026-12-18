use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use altair_core::{InstallScope, TargetArch};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::{field_label, settings_section, toggle_row};

pub(super) fn render_install_network_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    v_flex().gap_4().w_full()
        .child(settings_section(
            &state.t("settings-install-defaults-section"),
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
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
                        }),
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
                        })),
                )
                .child({
                    let v_prx = view.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(field_label(&state.t("settings-proxy-label"), cx))
                        .child(div().flex_1().child(Input::new(&app_root.proxy_url_input).cleanable(true)))
                        .child(
                            Button::new("set-apply-proxy")
                                .primary()
                                .small()
                                .label(state.t("settings-btn-apply-proxy"))
                                .tooltip("Route Altair HTTP downloads and API checks via this proxy")
                                .on_click(move |_, window, cx| {
                                    v_prx.update(cx, |app, cx| app.apply_proxy_setting(window, cx));
                                }),
                        )
                })
                .child({
                    let v_off = view.clone();
                    let v_toggle = view.clone();
                    let enabled = s.use_official_catalog;
                    div()
                        .p_3()
                        .rounded(px(10.0))
                        .bg(cx.theme().secondary)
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
                                        .flex_1()
                                        .min_w(px(240.0))
                                        .gap_1()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .flex_wrap()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_medium()
                                                        .text_color(cx.theme().foreground)
                                                        .child("Official Altair Catalog (dcryptoniun/altair-catalog)"),
                                                )
                                                .child(badge_pill(
                                                    if enabled { "Read-Only" } else { "Disabled" },
                                                    cx.theme().muted_foreground,
                                                    cx.theme().muted_foreground.opacity(0.14),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(if enabled {
                                                    cx.theme().muted_foreground
                                                } else {
                                                    cx.theme().muted_foreground.opacity(0.55)
                                                })
                                                .child(altair_catalog::DEFAULT_CATALOG_MANIFEST_URL),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            Button::new("set-sync-official")
                                                .outline()
                                                .small()
                                                .icon(IconName::RefreshCw)
                                                .disabled(!enabled || state.syncing_remote_catalog)
                                                .label(if state.syncing_remote_catalog {
                                                    state.t("settings-btn-checking")
                                                } else {
                                                    state.t("settings-btn-check-catalog")
                                                })
                                                .tooltip("Sync official dcryptoniun/altair-catalog updates without updating Altair")
                                                .on_click(move |_, _, cx| {
                                                    v_off.update(cx, |app, cx| {
                                                        app.sync_official_catalog(cx);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Switch::new("cat-official-enable")
                                                .checked(enabled)
                                                .on_change(move |val, _, cx| {
                                                    let c = *val;
                                                    v_toggle.update(cx, |app, cx| {
                                                        app.state.settings.use_official_catalog = c;
                                                        app.state.save_settings();
                                                        app.audit_setting_change(
                                                            "Official Altair Catalog",
                                                            if c { "Enabled" } else { "Disabled" },
                                                        );
                                                        cx.notify();
                                                    });
                                                }),
                                        ),
                                ),
                        )
                })
                .child({
                    let v_cat = view.clone();
                    let v_clr_cat = view.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .flex_wrap()
                        .child(field_label("Custom Catalog URL", cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(220.0))
                                .child(Input::new(&app_root.catalog_url_input).cleanable(true)),
                        )
                        .child(
                            Button::new("set-sync-catalog")
                                .outline()
                                .small()
                                .icon(IconName::RefreshCw)
                                .disabled(state.syncing_remote_catalog)
                                .label(if state.syncing_remote_catalog {
                                    state.t("settings-btn-checking")
                                } else {
                                    "Apply & Sync".to_string()
                                })
                                .tooltip("Apply and sync an optional custom third-party HTTPS catalog manifest URL without altering the official catalog")
                                .on_click(move |_, window, cx| {
                                    v_cat.update(cx, |app, cx| {
                                        app.apply_custom_catalog_url(window, cx);
                                    });
                                }),
                        )
                        .when(s.catalog_manifest_url.is_some(), |this| {
                            this.child(
                                Button::new("set-clear-custom-catalog")
                                    .outline()
                                    .small()
                                    .icon(IconName::X)
                                    .label("Clear")
                                    .tooltip("Remove custom catalog URL and return to Official Altair Catalog")
                                    .on_click(move |_, window, cx| {
                                        v_clr_cat.update(cx, |app, cx| {
                                            app.clear_custom_catalog_url(window, cx);
                                        });
                                    }),
                            )
                        })
                })
                .child(toggle_row(
                    "inst-pwsh7",
                    &state.t("settings-prefer-pwsh7"),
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
                    &state.t("settings-auto-sync-catalog"),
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
                    &state.t("settings-enable-hooks"),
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
                                        .primary()
                                        .small()
                                        .label(state.t("settings-btn-save-hooks"))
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
        .into_any_element()
}
