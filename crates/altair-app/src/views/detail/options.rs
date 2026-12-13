use crate::app::AltairApp;
use crate::components::{animate_pop_in, badge_pill, filter_chip};
use crate::toasts::ToastLevel;
use altair_core::{InstallScope, PackageInstallOptions, TargetArch};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_detail_options_panel(
    app_root: &AltairApp,
    pid: &str,
    winget_id: Option<&str>,
    saved_pkg_opts: Option<&PackageInstallOptions>,
    is_installed: bool,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let cur_opts = saved_pkg_opts.cloned().unwrap_or_default();
    let versions = winget_id
        .and_then(|id| state.available_versions.get(id))
        .cloned()
        .unwrap_or_default();
    let loading_vers = winget_id.is_some_and(|id| state.loading_versions.as_deref() == Some(id));
    let v_clear_ver = view.clone();
    let v_save = view.clone();
    let v_reset = view.clone();
    let pid_save = pid.to_string();
    let pid_reset = pid.to_string();

    let panel = div()
        .p_4()
        .rounded(px(12.0))
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(format!(
                                    "Install & Update Options for {pid} (remembered across updates)"
                                )),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .when(loading_vers, |b| {
                                    b.child(badge_pill(
                                        "Loading versions...",
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.14),
                                    ))
                                })
                                .child(
                                    Button::new("det-opts-reset")
                                        .ghost()
                                        .xsmall()
                                        .label("Reset Defaults")
                                        .on_click(move |_, window, cx| {
                                            v_reset.update(cx, |this, cx| {
                                                this.reset_detail_package_options(
                                                    &pid_reset, window, cx,
                                                );
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("det-opts-save")
                                        .primary()
                                        .xsmall()
                                        .icon(IconName::Check)
                                        .label("Save Overrides")
                                        .on_click(move |_, window, cx| {
                                            let pid_s = pid_save.clone();
                                            v_save.update(cx, |this, cx| {
                                                this.save_detail_package_options(
                                                    &pid_s,
                                                    |_| {},
                                                    Some(window),
                                                    cx,
                                                );
                                                this.push_toast(
                                                    None,
                                                    format!("Saved custom options for {pid_s}."),
                                                    Some(ToastLevel::Success),
                                                    cx,
                                                );
                                            });
                                        }),
                                ),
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
                                .text_color(cx.theme().muted_foreground)
                                .child("Scope:"),
                        )
                        .children(
                            [
                                ("Global Default", None),
                                ("User", Some(InstallScope::User)),
                                ("Machine", Some(InstallScope::Machine)),
                            ]
                            .into_iter()
                            .map(|(lbl, sc)| {
                                let v = view.clone();
                                let pid_sc = pid.to_string();
                                filter_chip(
                                    &format!("det-scope-{lbl}"),
                                    lbl,
                                    cur_opts.scope == sc,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        let p = pid_sc.clone();
                                        v.update(cx, |this, cx| {
                                            this.save_detail_package_options(
                                                &p,
                                                |o| o.scope = sc,
                                                None,
                                                cx,
                                            );
                                        });
                                    },
                                )
                            }),
                        )
                        .child(
                            div()
                                .ml_3()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Arch:"),
                        )
                        .children(
                            [
                                ("Global Default", None),
                                ("x64", Some(TargetArch::X64)),
                                ("arm64", Some(TargetArch::Arm64)),
                            ]
                            .into_iter()
                            .map(|(lbl, ar)| {
                                let v = view.clone();
                                let pid_ar = pid.to_string();
                                filter_chip(
                                    &format!("det-arch-{lbl}"),
                                    lbl,
                                    cur_opts.arch == ar,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        let p = pid_ar.clone();
                                        v.update(cx, |this, cx| {
                                            this.save_detail_package_options(
                                                &p,
                                                |o| o.arch = ar,
                                                None,
                                                cx,
                                            );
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
                        .child({
                            let v = view.clone();
                            let p = pid.to_string();
                            filter_chip(
                                "det-opt-nodesk",
                                "Skip Desktop Shortcut",
                                cur_opts.no_desktop_shortcut,
                                None,
                                cx,
                                move |_, cx| {
                                    let id = p.clone();
                                    v.update(cx, |this, cx| {
                                        this.save_detail_package_options(
                                            &id,
                                            |o| o.no_desktop_shortcut = !o.no_desktop_shortcut,
                                            None,
                                            cx,
                                        );
                                    });
                                },
                            )
                        })
                        .child({
                            let v = view.clone();
                            let p = pid.to_string();
                            filter_chip(
                                "det-opt-nostart",
                                "Skip Start Menu Shortcut",
                                cur_opts.no_start_menu_shortcuts,
                                None,
                                cx,
                                move |_, cx| {
                                    let id = p.clone();
                                    v.update(cx, |this, cx| {
                                        this.save_detail_package_options(
                                            &id,
                                            |o| {
                                                o.no_start_menu_shortcuts =
                                                    !o.no_start_menu_shortcuts
                                            },
                                            None,
                                            cx,
                                        );
                                    });
                                },
                            )
                        })
                        .child({
                            let v = view.clone();
                            let p = pid.to_string();
                            filter_chip(
                                "det-opt-skiphash",
                                "Skip Hash Check",
                                cur_opts.skip_hash_check,
                                None,
                                cx,
                                move |_, cx| {
                                    let id = p.clone();
                                    v.update(cx, |this, cx| {
                                        this.save_detail_package_options(
                                            &id,
                                            |o| o.skip_hash_check = !o.skip_hash_check,
                                            None,
                                            cx,
                                        );
                                    });
                                },
                            )
                        })
                        .child({
                            let v = view.clone();
                            let p = pid.to_string();
                            filter_chip(
                                "det-opt-interactive",
                                "Always Interactive",
                                cur_opts.interactive,
                                None,
                                cx,
                                move |_, cx| {
                                    let id = p.clone();
                                    v.update(cx, |this, cx| {
                                        this.save_detail_package_options(
                                            &id,
                                            |o| o.interactive = !o.interactive,
                                            None,
                                            cx,
                                        );
                                    });
                                },
                            )
                        }),
                )
                .when(!is_installed && !versions.is_empty(), |b| {
                    let total_versions = versions.len();
                    let show_all_vers = state.detail_versions_show_all;
                    let ver_limit = if show_all_vers { total_versions } else { 10 };
                    let v_more_vers = view.clone();
                    b.child(
                        h_flex()
                            .gap_1p5()
                            .flex_wrap()
                            .items_center()
                            .child(filter_chip(
                                "ver-latest",
                                "Latest",
                                state.selected_install_version.is_none(),
                                None,
                                cx,
                                move |_, cx| {
                                    v_clear_ver.update(cx, |this, cx| {
                                        this.state.selected_install_version = None;
                                        cx.notify();
                                    });
                                },
                            ))
                            .children(versions.into_iter().take(ver_limit).map(|ver| {
                                let v_pick = view.clone();
                                let ver_click = ver.clone();
                                let active =
                                    state.selected_install_version.as_deref() == Some(ver.as_str());
                                filter_chip(
                                    &format!("ver-{ver}"),
                                    &ver,
                                    active,
                                    None,
                                    cx,
                                    move |_, cx| {
                                        let picked = ver_click.clone();
                                        v_pick.update(cx, |this, cx| {
                                            this.state.selected_install_version = Some(picked);
                                            cx.notify();
                                        });
                                    },
                                )
                            }))
                            .when(total_versions > 10, |this| {
                                this.child(
                                    Button::new("det-ver-toggle-all")
                                        .ghost()
                                        .xsmall()
                                        .label(if show_all_vers {
                                            "Show Top 10".to_string()
                                        } else {
                                            format!("All {total_versions} versions")
                                        })
                                        .on_click(move |_, _, cx| {
                                            v_more_vers.update(cx, |this, cx| {
                                                this.state.detail_versions_show_all =
                                                    !this.state.detail_versions_show_all;
                                                cx.notify();
                                            });
                                        }),
                                )
                            }),
                    )
                })
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap_3()
                        .child(Input::new(&app_root.detail_location_input).cleanable(true))
                        .child(Input::new(&app_root.detail_override_input).cleanable(true)),
                ),
        );
    animate_pop_in("det-opts-anim", state.effective_reduced_motion(), panel)
}
