use crate::app::AltairApp;
use crate::views::settings::{field_label, toggle_row};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;

pub(in crate::views::settings::updates_packages) fn render_install_locations_section(
    app_root: &AltairApp,
    view: &Entity<AltairApp>,
    cx: &App,
) -> Div {
    let s = &app_root.state.settings;
    let v_pick_global = view.clone();
    let v_save_global = view.clone();
    let v_clear_global = view.clone();
    let v_pick_port = view.clone();
    let v_save_port = view.clone();
    let v_clear_port = view.clone();
    let global_dir_val = s.custom_install_dir.clone();
    let port_root_val = s.portable_custom_root.clone();

    v_flex()
        .gap_2()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .flex_wrap()
                .child(field_label("Default Install Root", cx))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.0))
                        .child(Input::new(&app_root.custom_install_dir_input).small().cleanable(true)),
                )
                .child(
                    Button::new("stor-global-browse")
                        .outline()
                        .small()
                        .icon(IconName::FolderOpen)
                        .label("Browse…")
                        .on_click(move |_, window, cx| {
                            v_pick_global.update(cx, |app, cx| {
                                app.pick_global_custom_install_dir(window, cx);
                            });
                        }),
                )
                .child(
                    Button::new("stor-global-save")
                        .primary()
                        .small()
                        .label("Save")
                        .on_click(move |_, _, cx| {
                            v_save_global.update(cx, |app, cx| {
                                app.save_global_custom_install_dir(cx);
                            });
                        }),
                )
                .when_some(global_dir_val, |row, dir| {
                    row.child(
                        Button::new("stor-global-open")
                            .ghost()
                            .small()
                            .icon(IconName::ExternalLink)
                            .tooltip("Open folder in Explorer")
                            .on_click(move |_, _, cx| {
                                cx.open_with_system(Path::new(&dir));
                            }),
                    )
                    .child(
                        Button::new("stor-global-clear")
                            .ghost()
                            .small()
                            .icon(IconName::X)
                            .tooltip("Clear default install root")
                            .on_click(move |_, window, cx| {
                                v_clear_global.update(cx, |app, cx| {
                                    app.custom_install_dir_input.update(cx, |i, cx| {
                                        i.set_value("", window, cx);
                                    });
                                    app.state.settings.custom_install_dir = None;
                                    app.state.save_settings();
                                    app.audit_setting_change(
                                        "Default Custom Install Dir",
                                        "Cleared",
                                    );
                                    app.push_toast(
                                        None,
                                        "Cleared default custom install root.",
                                        Some(crate::toasts::ToastLevel::Info),
                                        cx,
                                    );
                                    cx.notify();
                                });
                            }),
                    )
                }),
        )
        .child(toggle_row(
            "stor-append-sub",
            "Create app subfolder automatically for new installs",
            s.custom_install_append_subfolder,
            Some("Installs into <Default Install Root>\\<AppName> so multiple apps never overwrite each other"),
            cx,
            {
                let v = view.clone();
                move |c, cx| {
                    v.update(cx, |app, cx| {
                        app.state.settings.custom_install_append_subfolder = c;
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
                .child(field_label("Portable Apps Root", cx))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.0))
                        .child(Input::new(&app_root.portable_root_input).small().cleanable(true)),
                )
                .child(
                    Button::new("stor-port-browse")
                        .outline()
                        .small()
                        .icon(IconName::FolderOpen)
                        .label("Browse…")
                        .on_click(move |_, window, cx| {
                            v_pick_port.update(cx, |app, cx| {
                                app.pick_portable_custom_root(window, cx);
                            });
                        }),
                )
                .child(
                    Button::new("stor-port-save")
                        .primary()
                        .small()
                        .label("Save")
                        .on_click(move |_, _, cx| {
                            v_save_port.update(cx, |app, cx| {
                                app.save_portable_custom_root(cx);
                            });
                        }),
                )
                .when_some(port_root_val, |row, dir| {
                    row.child(
                        Button::new("stor-port-open")
                            .ghost()
                            .small()
                            .icon(IconName::ExternalLink)
                            .tooltip("Open portable root in Explorer")
                            .on_click(move |_, _, cx| {
                                cx.open_with_system(Path::new(&dir));
                            }),
                    )
                    .child(
                        Button::new("stor-port-clear")
                            .ghost()
                            .small()
                            .icon(IconName::X)
                            .tooltip("Reset portable root to default")
                            .on_click(move |_, window, cx| {
                                v_clear_port.update(cx, |app, cx| {
                                    app.portable_root_input.update(cx, |i, cx| {
                                        i.set_value("", window, cx);
                                    });
                                    app.state.settings.portable_custom_root = None;
                                    app.state.save_settings();
                                    app.audit_setting_change(
                                        "Custom Portable Root",
                                        "Reset to default",
                                    );
                                    app.push_toast(
                                        None,
                                        "Reset portable root to default (%LOCALAPPDATA%\\Programs\\AltairPortable).",
                                        Some(crate::toasts::ToastLevel::Info),
                                        cx,
                                    );
                                    cx.notify();
                                });
                            }),
                    )
                }),
        )
}
