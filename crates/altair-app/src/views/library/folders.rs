use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::state::{AltairState, Screen, SettingsTab};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;

pub(super) fn render_library_folders_panel(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Option<AnyElement> {
    if !state.library_folders_panel_open {
        return None;
    }
    let v_close = view.clone();
    let v_add_scan = view.clone();
    let v_add_app = view.clone();
    let v_settings = view.clone();
    let v_rescan = view.clone();
    let s = &state.settings;

    Some(
        div()
            .p_4()
            .rounded(px(12.0))
            .bg(cx.theme().secondary)
            .border_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .gap_2p5()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(badge_pill(
                                        s.drive_scan_mode.display_label(),
                                        cx.theme().accent,
                                        cx.theme().accent.opacity(0.14),
                                    ))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(format!(
                                                "Drives & Custom Folders ({}, {})",
                                                crate::components::pluralize(
                                                    s.custom_scan_folders.len(),
                                                    "folder",
                                                    "folders"
                                                ),
                                                crate::components::pluralize(
                                                    s.custom_apps.len(),
                                                    "pinned app",
                                                    "pinned apps"
                                                ),
                                            )),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .child(
                                        Button::new("lib-fld-add-scan")
                                            .primary()
                                            .xsmall()
                                            .icon(IconName::FolderPlus)
                                            .label("Add Scan Folder…")
                                            .tooltip("Choose any folder on any drive to auto-detect portable & custom apps")
                                            .on_click(move |_, window, cx| {
                                                v_add_scan.update(cx, |app, cx| {
                                                    app.pick_and_add_custom_scan_folder(window, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("lib-fld-pin-app")
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::Plus)
                                            .label("Pin Single App…")
                                            .tooltip("Register a specific portable or custom app folder directly in Library")
                                            .on_click(move |_, window, cx| {
                                                v_add_app.update(cx, |app, cx| {
                                                    app.pick_and_add_custom_app_folder(window, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("lib-fld-settings")
                                            .outline()
                                            .xsmall()
                                            .icon(IconName::Settings)
                                            .label("Full Storage Settings")
                                            .on_click(move |_, _, cx| {
                                                v_settings.update(cx, |app, cx| {
                                                    app.state.settings_tab =
                                                        SettingsTab::PackagesHooks;
                                                    app.navigate(Screen::Settings, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("lib-fld-rescan")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::RefreshCw)
                                            .tooltip("Rescan drives and custom folders now")
                                            .on_click(move |_, _, cx| {
                                                v_rescan.update(cx, |app, cx| {
                                                    app.refresh_installed_inventory(true, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("lib-fld-close")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .on_click(move |_, _, cx| {
                                                v_close.update(cx, |app, cx| {
                                                    app.state.library_folders_panel_open = false;
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .when(!state.detected_drives.is_empty(), |box_el| {
                        box_el.child(
                            h_flex()
                                .gap_1p5()
                                .flex_wrap()
                                .items_center()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Drives:"),
                                )
                                .children(state.detected_drives.iter().map(|drv| {
                                    let on = s.is_drive_enabled_for_scan(
                                        &drv.letter,
                                        drv.is_removable,
                                    );
                                    let active_filter = state
                                        .library_drive_filter
                                        .as_deref()
                                        .is_some_and(|d| d.eq_ignore_ascii_case(&drv.letter));
                                    let drv_lt = drv.letter.clone();
                                    let v_flt = view.clone();
                                    let label = if on {
                                        drv.display_summary()
                                    } else {
                                        format!("{} (paused)", drv.display_summary())
                                    };
                                    filter_chip_with_hint(
                                        &format!("lib-panel-drv-{}", drv.letter),
                                        &label,
                                        active_filter,
                                        None,
                                        Some("Click to filter Library to apps on this drive (click again to clear)"),
                                        cx,
                                        move |_, cx| {
                                            let d = drv_lt.clone();
                                            v_flt.update(cx, |app, cx| {
                                                if app
                                                    .state
                                                    .library_drive_filter
                                                    .as_deref()
                                                    .is_some_and(|x| x.eq_ignore_ascii_case(&d))
                                                {
                                                    app.state.library_drive_filter = None;
                                                } else {
                                                    app.state.library_drive_filter = Some(d);
                                                }
                                                cx.notify();
                                            });
                                        },
                                    )
                                })),
                        )
                    })
                    .when(s.custom_scan_folders.is_empty() && s.custom_apps.is_empty(), |box_el| {
                        box_el.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Tip: Add custom folders like D:\\Apps, E:\\Portable, or external SSD directories. Apps installed in custom folders automatically preserve their location when updated."),
                        )
                    })
                    .children(s.custom_scan_folders.iter().enumerate().map(|(idx, f)| {
                        let p_open = f.path.clone();
                        let p_rm = f.path.clone();
                        let is_missing = !Path::new(&f.path).is_dir();
                        let v_rm = view.clone();
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(8.0))
                            .bg(cx.theme().popover)
                            .border_1()
                            .border_color(if is_missing {
                                cx.theme().warning.opacity(0.55)
                            } else {
                                cx.theme().border
                            })
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .min_w_0()
                                    .flex_1()
                                    .child(badge_pill(
                                        if is_missing {
                                            "Disconnected"
                                        } else if f.enabled {
                                            "Active"
                                        } else {
                                            "Paused"
                                        },
                                        if is_missing {
                                            cx.theme().warning
                                        } else if f.enabled {
                                            cx.theme().success
                                        } else {
                                            cx.theme().muted_foreground
                                        },
                                        if is_missing {
                                            cx.theme().warning.opacity(0.16)
                                        } else {
                                            cx.theme().secondary
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .truncate()
                                            .child(format!(
                                                "{}{}",
                                                f.label
                                                    .as_deref()
                                                    .map(|l| format!("{l} — "))
                                                    .unwrap_or_default(),
                                                f.path
                                            )),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_1()
                                    .child(
                                        Button::new(SharedString::from(format!("lib-cf-open-{idx}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::FolderOpen)
                                            .tooltip("Open folder in Explorer")
                                            .on_click(move |_, _, cx| {
                                                cx.open_with_system(Path::new(&p_open));
                                            }),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("lib-cf-rm-{idx}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Trash)
                                            .tooltip("Remove folder from scanning (keeps files on disk)")
                                            .on_click(move |_, _, cx| {
                                                let p = p_rm.clone();
                                                v_rm.update(cx, |app, cx| {
                                                    app.state.settings.remove_custom_scan_folder(&p);
                                                    app.state.save_settings();
                                                    app.refresh_installed_inventory(true, cx);
                                                });
                                            }),
                                    ),
                            )
                    }))
                    .when(!s.custom_apps.is_empty(), |box_el| {
                        box_el.children(s.custom_apps.iter().enumerate().map(|(idx, ca)| {
                            let p_open = ca.install_location.clone();
                            let id_rm = ca.id.clone();
                            let nm_rm = ca.name.clone();
                            let is_missing = !Path::new(&ca.install_location).is_dir();
                            let v_rm = view.clone();
                            h_flex()
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .px_2p5()
                                .py_1p5()
                                .rounded(px(8.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(if is_missing {
                                    cx.theme().warning.opacity(0.55)
                                } else {
                                    cx.theme().border
                                })
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .min_w_0()
                                        .flex_1()
                                        .child(badge_pill(
                                            if is_missing {
                                                "Disconnected"
                                            } else {
                                                "Pinned App"
                                            },
                                            if is_missing {
                                                cx.theme().warning
                                            } else {
                                                cx.theme().accent
                                            },
                                            if is_missing {
                                                cx.theme().warning.opacity(0.16)
                                            } else {
                                                cx.theme().accent.opacity(0.14)
                                            },
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(format!(
                                                    "{} — {}",
                                                    ca.name, ca.install_location
                                                )),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "lib-ca-open-{idx}"
                                            )))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::FolderOpen)
                                            .tooltip("Open app folder in Explorer")
                                            .on_click(move |_, _, cx| {
                                                cx.open_with_system(Path::new(&p_open));
                                            }),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "lib-ca-rm-{idx}"
                                            )))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Trash)
                                            .tooltip("Unpin from Library (keeps files on disk)")
                                            .on_click(move |_, _, cx| {
                                                let id = id_rm.clone();
                                                let nm = nm_rm.clone();
                                                v_rm.update(cx, |app, cx| {
                                                    if app.state.settings.remove_custom_app(&id) {
                                                        app.state.save_settings();
                                                        app.push_toast(
                                                            None,
                                                            format!(
                                                                "Unpinned '{nm}' from Library (files kept on disk)."
                                                            ),
                                                            Some(crate::toasts::ToastLevel::Info),
                                                            cx,
                                                        );
                                                        app.refresh_installed_inventory(true, cx);
                                                    }
                                                });
                                            }),
                                        ),
                                )
                        }))
                    }),
            )
            .into_any_element(),
    )
}
