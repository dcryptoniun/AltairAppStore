use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::views::settings::{field_label, settings_section, toggle_row};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const HOOK_ENV_VARS: [(&str, &str); 5] = [
    ("$env:ALTAIR_APP_NAME", "Display name of the target app"),
    (
        "$env:ALTAIR_APP_ID",
        "Package identifier (WinGet/Scoop/Choco/GitHub)",
    ),
    (
        "$env:ALTAIR_SOURCE",
        "Provider name (winget, scoop, choco, github, etc.)",
    ),
    (
        "$env:ALTAIR_ACTION",
        "Operation type: install, update, or uninstall",
    ),
    ("$env:ALTAIR_HOOK_PHASE", "Hook phase: pre or post"),
];

pub(super) fn render_hooks_workbench_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;

    let pre_buf = app_root.pre_hook_input.read(cx).value().trim().to_string();
    let post_buf = app_root.post_hook_input.read(cx).value().trim().to_string();
    let pre_saved = s.pre_install_hook.as_deref().unwrap_or("").trim();
    let post_saved = s.post_install_hook.as_deref().unwrap_or("").trim();
    let hooks_dirty = pre_buf != pre_saved || post_buf != post_saved;

    let v_pwsh = view.clone();
    let v_enable = view.clone();
    let v_save = view.clone();
    let v_test_pre = view.clone();
    let v_test_post = view.clone();
    let v_on_install = view.clone();
    let v_on_update = view.clone();
    let v_on_uninstall = view.clone();
    let v_abort = view.clone();

    settings_section(
        &state.t("settings-hooks-workbench-section"),
        v_flex()
            .gap_3()
            .child(toggle_row(
                "inst-pwsh7",
                &state.t("settings-prefer-pwsh7"),
                s.prefer_pwsh7,
                Some("Use installed PowerShell 7.x automatically for faster UAC execution, hooks, and UTF-8 logging, with automatic 5.1 fallback"),
                cx,
                move |c, cx| {
                    v_pwsh.update(cx, |app, cx| {
                        app.state.settings.prefer_pwsh7 = c;
                        app.state.save_settings();
                        app.audit_setting_change(
                            "Prefer PowerShell 7",
                            if c { "Enabled" } else { "Disabled" },
                        );
                        cx.notify();
                    })
                },
            ))
            .child(toggle_row(
                "inst-hooks-enable",
                &state.t("settings-enable-hooks"),
                s.enable_install_hooks,
                Some("Execute custom PowerShell commands before or after package operations"),
                cx,
                move |c, cx| {
                    v_enable.update(cx, |app, cx| {
                        app.state.settings.enable_install_hooks = c;
                        app.state.save_settings();
                        app.audit_setting_change(
                            "PowerShell Install Hooks",
                            if c { "Enabled" } else { "Disabled" },
                        );
                        cx.notify();
                    })
                },
            ))
            .when(s.enable_install_hooks, |this| {
                this.child(
                    v_flex()
                        .gap_3()
                        .p_3()
                        .rounded(px(10.0))
                        .bg(cx.theme().secondary.opacity(0.65))
                        .border_1()
                        .border_color(cx.theme().border)
                        // Available environment variables bar (click to copy)
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Injected Context Variables (click to copy):"),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .children(HOOK_ENV_VARS.into_iter().map(|(var, hint)| {
                                            let v_copy = view.clone();
                                            Button::new(SharedString::from(format!("hk-var-{var}")))
                                                .outline()
                                                .xsmall()
                                                .label(var)
                                                .tooltip(format!("{hint} — Click to copy"))
                                                .on_click(move |_, _, cx| {
                                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                                        var.to_string(),
                                                    ));
                                                    v_copy.update(cx, |app, cx| {
                                                        app.push_toast(
                                                            None,
                                                            format!("Copied {var}"),
                                                            Some(crate::toasts::ToastLevel::Info),
                                                            cx,
                                                        );
                                                    });
                                                })
                                        })),
                                ),
                        )
                        // Operation scope toggles
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(field_label("Run On", cx))
                                .child(filter_chip_with_hint(
                                    "hk-scope-install",
                                    "Install",
                                    s.hook_on_install,
                                    None,
                                    Some("Run hooks for package installs and adoptions"),
                                    cx,
                                    move |_, cx| {
                                        v_on_install.update(cx, |app, cx| {
                                            app.state.settings.hook_on_install =
                                                !app.state.settings.hook_on_install;
                                            app.state.save_settings();
                                            cx.notify();
                                        });
                                    },
                                ))
                                .child(filter_chip_with_hint(
                                    "hk-scope-update",
                                    "Update",
                                    s.hook_on_update,
                                    None,
                                    Some("Run hooks for package updates"),
                                    cx,
                                    move |_, cx| {
                                        v_on_update.update(cx, |app, cx| {
                                            app.state.settings.hook_on_update =
                                                !app.state.settings.hook_on_update;
                                            app.state.save_settings();
                                            cx.notify();
                                        });
                                    },
                                ))
                                .child(filter_chip_with_hint(
                                    "hk-scope-uninstall",
                                    "Uninstall",
                                    s.hook_on_uninstall,
                                    None,
                                    Some("Run hooks for package uninstalls"),
                                    cx,
                                    move |_, cx| {
                                        v_on_uninstall.update(cx, |app, cx| {
                                            app.state.settings.hook_on_uninstall =
                                                !app.state.settings.hook_on_uninstall;
                                            app.state.save_settings();
                                            cx.notify();
                                        });
                                    },
                                )),
                        )
                        // Timeout selector
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(field_label("Timeout", cx))
                                .children([30u64, 60, 120].into_iter().map(|secs| {
                                    let v_to = view.clone();
                                    filter_chip_with_hint(
                                        &format!("hk-timeout-{secs}"),
                                        &format!("{secs}s"),
                                        s.sanitized_hook_timeout_secs() == secs,
                                        None,
                                        Some("Maximum runtime before aborting a hung hook script"),
                                        cx,
                                        move |_, cx| {
                                            v_to.update(cx, |app, cx| {
                                                app.state.settings.hook_timeout_secs = secs;
                                                app.state.save_settings();
                                                cx.notify();
                                            });
                                        },
                                    )
                                })),
                        )
                        // Fail-fast toggle
                        .child(toggle_row(
                            "hk-abort-pre",
                            "Abort operation if Pre-Hook exits non-zero",
                            s.hook_abort_on_pre_failure,
                            Some("Recommended for safety: stops the install/update/uninstall when a pre-hook fails"),
                            cx,
                            move |c, cx| {
                                v_abort.update(cx, |app, cx| {
                                    app.state.settings.hook_abort_on_pre_failure = c;
                                    app.state.save_settings();
                                    cx.notify();
                                });
                            },
                        ))
                        // Pre-Operation Hook (stacked full-width with persistent label)
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child("Pre-Operation Hook (executes PowerShell with your user privileges)"),
                                        )
                                        .child(
                                            Button::new("hk-test-pre")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Play)
                                                .loading(state.testing_hook)
                                                .disabled(state.testing_hook)
                                                .label("Dry-Run Test")
                                                .tooltip("Run Pre-Hook with dummy ALTAIR_* variables")
                                                .on_click(move |_, _, cx| {
                                                    v_test_pre.update(cx, |app, cx| {
                                                        app.test_install_hook("pre", cx);
                                                    });
                                                }),
                                        ),
                                )
                                .child(
                                    Input::new(&app_root.pre_hook_input)
                                        .cleanable(true),
                                ),
                        )
                        // Post-Operation Hook (stacked full-width with persistent label)
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .child("Post-Operation Hook"),
                                        )
                                        .child(
                                            Button::new("hk-test-post")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Play)
                                                .loading(state.testing_hook)
                                                .disabled(state.testing_hook)
                                                .label("Dry-Run Test")
                                                .tooltip("Run Post-Hook with dummy ALTAIR_* variables")
                                                .on_click(move |_, _, cx| {
                                                    v_test_post.update(cx, |app, cx| {
                                                        app.test_install_hook("post", cx);
                                                    });
                                                }),
                                        ),
                                )
                                .child(
                                    Input::new(&app_root.post_hook_input)
                                        .cleanable(true),
                                ),
                        )
                        // Inline Dry-Run preview
                        .when_some(state.hook_test_output.as_ref(), |box_el, (ok, msg)| {
                            let color = if *ok {
                                cx.theme().success
                            } else {
                                cx.theme().danger
                            };
                            box_el.child(
                                div()
                                    .p_2p5()
                                    .rounded(px(8.0))
                                    .bg(color.opacity(0.10))
                                    .border_1()
                                    .border_color(color.opacity(0.35))
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(msg.clone()),
                            )
                        })
                        // Save bar with dirty state indicator
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .child(if hooks_dirty {
                                    badge_pill(
                                        "Unsaved changes",
                                        cx.theme().warning,
                                        cx.theme().warning.opacity(0.16),
                                    )
                                    .into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(
                                    Button::new("set-save-hooks")
                                        .when(hooks_dirty, |b| b.primary())
                                        .when(!hooks_dirty, |b| b.outline())
                                        .small()
                                        .label(if hooks_dirty {
                                            format!("{} *", state.t("settings-btn-save-hooks"))
                                        } else {
                                            state.t("settings-btn-save-hooks")
                                        })
                                        .tooltip("Persist pre/post PowerShell hooks")
                                        .on_click(move |_, window, cx| {
                                            v_save.update(cx, |app, cx| {
                                                app.save_install_hooks(window, cx);
                                            });
                                        }),
                                ),
                        ),
                )
            }),
        cx,
    )
    .into_any_element()
}
