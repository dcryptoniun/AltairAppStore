use crate::app::AltairApp;
use crate::components::{altair_logo, badge_pill};
use crate::state::AltairState;
use altair_core::UpdateMode;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// 3-step First-Run Onboarding Wizard overlay guiding new users through
/// language/theme, package sources & safety defaults, and update preferences.
pub fn render_onboarding_wizard(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let step = state.onboarding_step.min(2);
    let border = cx.theme().border;
    let primary = cx.theme().primary;

    let v_skip = view.clone();
    let v_back = view.clone();
    let v_next = view.clone();
    let v_finish = view.clone();

    let header = h_flex()
        .justify_between()
        .items_center()
        .gap_3()
        .child(
            h_flex()
                .gap_2p5()
                .items_center()
                .child(altair_logo(32.0))
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child("Altair App Store"),
                        )
                        .child(badge_pill(
                            &state.tf(
                                "onboarding-step-label",
                                &[("step", altair_core::FluentValue::from((step + 1) as i64))],
                            ),
                            primary,
                            primary.opacity(0.14),
                        )),
                ),
        )
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .children((0..3u8).map(|idx| {
                    let active = idx == step;
                    let done = idx < step;
                    div()
                        .h(px(6.0))
                        .w(if active { px(24.0) } else { px(10.0) })
                        .rounded(px(999.0))
                        .bg(if active || done {
                            primary
                        } else {
                            border.opacity(0.85)
                        })
                })),
        );

    let body: Div = match step {
        0 => render_step_welcome(state, view.clone(), cx),
        1 => render_step_sources_safety(state, view.clone(), cx),
        _ => render_step_updates_scan(state, view.clone(), cx),
    };

    let footer = h_flex()
        .justify_between()
        .items_center()
        .gap_2()
        .pt_3()
        .border_t_1()
        .border_color(border.opacity(0.7))
        .child(
            Button::new("onb-skip")
                .ghost()
                .small()
                .label(state.t("onboarding-skip"))
                .on_click(move |_, _, cx| {
                    v_skip.update(cx, |app, cx| {
                        app.state.settings.onboarding_completed = true;
                        app.state.onboarding_open = false;
                        app.state.onboarding_step = 0;
                        app.state.save_settings();
                        cx.notify();
                    });
                }),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .when(step > 0, |row| {
                    row.child(
                        Button::new("onb-back")
                            .outline()
                            .small()
                            .label(state.t("onboarding-back"))
                            .on_click(move |_, _, cx| {
                                v_back.update(cx, |app, cx| {
                                    app.state.onboarding_step =
                                        app.state.onboarding_step.saturating_sub(1);
                                    cx.notify();
                                });
                            }),
                    )
                })
                .child(if step < 2 {
                    Button::new("onb-next")
                        .primary()
                        .small()
                        .icon(IconName::ChevronRight)
                        .label(state.t("onboarding-next"))
                        .on_click(move |_, _, cx| {
                            v_next.update(cx, |app, cx| {
                                app.state.onboarding_step = (app.state.onboarding_step + 1).min(2);
                                cx.notify();
                            });
                        })
                } else {
                    Button::new("onb-finish")
                        .primary()
                        .small()
                        .icon(IconName::CircleCheck)
                        .label(state.t("onboarding-finish"))
                        .on_click(move |_, _, cx| {
                            v_finish.update(cx, |app, cx| {
                                app.state.settings.onboarding_completed = true;
                                app.state.onboarding_open = false;
                                app.state.onboarding_step = 0;
                                app.state.save_settings();
                                if !app.state.scanning_inventory {
                                    app.refresh_installed_inventory(true, cx);
                                }
                                cx.notify();
                            });
                        })
                }),
        );

    div()
        .id("onboarding-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x0000_00A0))
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .child(
            div()
                .id("onboarding-card")
                .w(px(620.0))
                .max_w_full()
                .rounded(px(16.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(primary.opacity(0.45))
                .shadow_lg()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    v_flex()
                        .p_5()
                        .gap_4()
                        .child(header)
                        .child(body)
                        .child(footer),
                ),
        )
}

fn render_step_welcome(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> Div {
    let s = &state.settings;
    let border = cx.theme().border;
    let locales = state.localizer.available_locales();
    let auto_lbl = state.t("settings-language-auto");
    let current_lang_label = if let Some(chosen) = s.language.as_deref() {
        locales
            .iter()
            .find(|l| l.tag.eq_ignore_ascii_case(chosen))
            .map(|l| l.display_name.clone())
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
            (loc.tag.clone(), loc.display_name.clone(), active)
        })
        .collect();
    let is_auto = s.language.is_none();
    let v_lang = view.clone();

    v_flex()
        .gap_4()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xl()
                        .font_bold()
                        .text_color(cx.theme().foreground)
                        .child(state.t("onboarding-welcome-title")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("onboarding-welcome-subtitle")),
                ),
        )
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .p_3()
                .rounded(px(10.0))
                .bg(cx.theme().secondary.opacity(0.6))
                .border_1()
                .border_color(border.opacity(0.7))
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(state.t("onboarding-language-label")),
                )
                .child(
                    Button::new("onb-lang-dropdown")
                        .outline()
                        .small()
                        .icon(IconName::Globe)
                        .label(format!("{current_lang_label}  ▾"))
                        .dropdown_menu(move |menu, _, _| {
                            let v_auto = v_lang.clone();
                            let mut m = menu
                                .max_h(px(260.0))
                                .scrollable(true)
                                .item(
                                    PopupMenuItem::new(auto_lbl.clone())
                                        .checked(is_auto)
                                        .on_click(move |_, _, cx| {
                                            v_auto.update(cx, |app, cx| {
                                                app.set_language(None, cx);
                                            });
                                        }),
                                )
                                .separator();
                            for (tag, label, active) in &menu_items {
                                let chosen = tag.clone();
                                let v_pick = v_lang.clone();
                                m = m.item(
                                    PopupMenuItem::new(label.clone()).checked(*active).on_click(
                                        move |_, _, cx| {
                                            v_pick.update(cx, |app, cx| {
                                                app.set_language(Some(chosen.clone()), cx);
                                            });
                                        },
                                    ),
                                );
                            }
                            m
                        }),
                ),
        )
        .child(
            v_flex()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(state.t("onboarding-theme-label")),
                )
                .child(h_flex().gap_2().flex_wrap().children(
                    state.themes.iter().take(6).enumerate().map(|(idx, t)| {
                        let active = s.theme_name.eq_ignore_ascii_case(&t.name);
                        let name = t.name.clone();
                        let v_theme = view.clone();
                        let btn = Button::new(SharedString::from(format!("onb-theme-{idx}")))
                            .xsmall()
                            .label(t.name.clone())
                            .on_click(move |_, window, cx| {
                                v_theme.update(cx, |app, cx| {
                                    app.select_theme(&name, window, cx);
                                });
                            });
                        if active { btn.primary() } else { btn.outline() }
                    }),
                )),
        )
}

fn render_step_sources_safety(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> Div {
    let s = &state.settings;
    let border = cx.theme().border;
    let secondary = cx.theme().secondary;
    let foreground = cx.theme().foreground;

    let toggle_row =
        |id: &'static str, label: String, checked: bool, on_toggle: fn(bool, &mut AltairApp)| {
            let v = view.clone();
            h_flex()
                .justify_between()
                .items_center()
                .px_3()
                .py_2()
                .rounded(px(10.0))
                .bg(secondary.opacity(0.55))
                .border_1()
                .border_color(border.opacity(0.65))
                .child(div().text_xs().text_color(foreground).child(label))
                .child(
                    Switch::new(id)
                        .checked(checked)
                        .on_click(move |val, _, cx| {
                            let enabled = *val;
                            v.update(cx, |app, cx| {
                                on_toggle(enabled, app);
                                app.state.save_settings();
                                cx.notify();
                            });
                        }),
                )
        };

    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xl()
                        .font_bold()
                        .text_color(foreground)
                        .child(state.t("onboarding-sources-title")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("onboarding-sources-subtitle")),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    v_flex()
                        .flex_1()
                        .gap_1p5()
                        .child(toggle_row(
                            "onb-src-winget",
                            "WinGet".to_string(),
                            s.enable_winget,
                            |v, app| app.state.settings.enable_winget = v,
                        ))
                        .child(toggle_row(
                            "onb-src-scoop",
                            "Scoop".to_string(),
                            s.enable_scoop,
                            |v, app| app.state.settings.enable_scoop = v,
                        )),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .gap_1p5()
                        .child(toggle_row(
                            "onb-src-choco",
                            "Chocolatey".to_string(),
                            s.enable_chocolatey,
                            |v, app| app.state.settings.enable_chocolatey = v,
                        ))
                        .child(toggle_row(
                            "onb-src-gh",
                            "GitHub Releases".to_string(),
                            s.enable_github_releases,
                            |v, app| app.state.settings.enable_github_releases = v,
                        )),
                ),
        )
        .child(
            v_flex()
                .gap_1p5()
                .child(toggle_row(
                    "onb-safe-rp",
                    state.t("onboarding-safety-restore-point"),
                    s.uninstall_create_restore_point,
                    |v, app| {
                        app.state.settings.uninstall_create_restore_point = v;
                        app.state.settings.debloat_create_restore_point = v;
                        app.state.debloat.create_restore_point = v;
                    },
                ))
                .child(toggle_row(
                    "onb-safe-recycle",
                    state.t("onboarding-safety-recycle-bin"),
                    s.cleaner_use_recycle_bin,
                    |v, app| app.state.settings.cleaner_use_recycle_bin = v,
                )),
        )
}

fn render_step_updates_scan(state: &AltairState, view: Entity<AltairApp>, cx: &App) -> Div {
    let s = &state.settings;
    let border = cx.theme().border;
    let v_notify = view.clone();
    let v_auto = view.clone();
    let v_login = view;

    let is_auto = s.update_mode == UpdateMode::SilentAuto;

    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xl()
                        .font_bold()
                        .text_color(cx.theme().foreground)
                        .child(state.t("onboarding-ready-title")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(state.t("onboarding-ready-subtitle")),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child({
                    let btn = Button::new("onb-upd-notify")
                        .small()
                        .icon(IconName::Bell)
                        .label(state.t("onboarding-update-notify"))
                        .on_click(move |_, _, cx| {
                            v_notify.update(cx, |app, cx| {
                                app.state.settings.update_mode = UpdateMode::Notify;
                                app.state.settings.auto_update_on_detection = false;
                                app.state.save_settings();
                                cx.notify();
                            });
                        });
                    if !is_auto {
                        btn.primary()
                    } else {
                        btn.outline()
                    }
                })
                .child({
                    let btn = Button::new("onb-upd-auto")
                        .small()
                        .icon(IconName::Download)
                        .label(state.t("onboarding-update-auto"))
                        .on_click(move |_, _, cx| {
                            v_auto.update(cx, |app, cx| {
                                app.state.settings.update_mode = UpdateMode::SilentAuto;
                                app.state.settings.auto_update_on_detection = true;
                                app.state.save_settings();
                                cx.notify();
                            });
                        });
                    if is_auto {
                        btn.primary()
                    } else {
                        btn.outline()
                    }
                }),
        )
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .px_3()
                .py_2()
                .rounded(px(10.0))
                .bg(cx.theme().secondary.opacity(0.55))
                .border_1()
                .border_color(border.opacity(0.65))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(state.t("onboarding-launch-login")),
                )
                .child(
                    Switch::new("onb-launch-login")
                        .checked(s.launch_at_login)
                        .on_click(move |val, _, cx| {
                            let enabled = *val;
                            v_login.update(cx, |app, cx| {
                                app.set_launch_at_login(enabled, cx);
                            });
                        }),
                ),
        )
}
