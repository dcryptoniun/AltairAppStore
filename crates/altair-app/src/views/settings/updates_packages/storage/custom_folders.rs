use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use altair_pm::RootScanStatus;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;

fn normalize_path_key(raw: &str) -> String {
    raw.trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

pub(in crate::views::settings::updates_packages) fn render_custom_folders_section(
    app_root: &AltairApp,
    view: &Entity<AltairApp>,
    cx: &App,
) -> Div {
    let state = &app_root.state;
    let s = &state.settings;
    let v_pick_app = view.clone();
    let v_pick_folder = view.clone();
    let v_add_folder_txt = view.clone();

    v_flex()
        .gap_2()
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
                            "Custom Scan Folders ({})",
                            s.custom_scan_folders.len()
                        )),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(
                            Button::new("stor-add-app-btn")
                                .outline()
                                .xsmall()
                                .icon(IconName::Plus)
                                .label("Pin Single App Folder…")
                                .tooltip("Manually add a single portable or custom app folder to Library")
                                .on_click(move |_, window, cx| {
                                    v_pick_app.update(cx, |app, cx| {
                                        app.pick_and_add_custom_app_folder(window, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("stor-pick-scan-btn")
                                .primary()
                                .xsmall()
                                .icon(IconName::FolderPlus)
                                .label("Browse & Add Folder…")
                                .on_click(move |_, window, cx| {
                                    v_pick_folder.update(cx, |app, cx| {
                                        app.pick_and_add_custom_scan_folder(window, cx);
                                    });
                                }),
                        ),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.0))
                        .child(Input::new(&app_root.custom_scan_folder_input).small().cleanable(true)),
                )
                .child(
                    div()
                        .w(px(170.0))
                        .child(Input::new(&app_root.custom_scan_label_input).small().cleanable(true)),
                )
                .child(
                    Button::new("stor-add-scan-txt")
                        .outline()
                        .small()
                        .icon(IconName::Plus)
                        .label("Add Path")
                        .on_click(move |_, window, cx| {
                            v_add_folder_txt.update(cx, |app, cx| {
                                app.add_custom_scan_folder_from_inputs(window, cx);
                            });
                        }),
                ),
        )
        .children(s.custom_scan_folders.iter().enumerate().map(|(idx, folder)| {
            let f_path = folder.path.clone();
            let f_path_open = folder.path.clone();
            let f_path_rm = folder.path.clone();
            let f_path_tog = folder.path.clone();
            let f_path_port = folder.path.clone();
            let f_path_orph = folder.path.clone();
            let f_path_depth = folder.path.clone();
            let is_missing = !Path::new(&f_path).is_dir();
            let f_key = normalize_path_key(&f_path);
            let root_report = state.drive_scan_summary.as_ref().and_then(|sum| {
                sum.root_reports
                    .iter()
                    .find(|r| normalize_path_key(&r.path.to_string_lossy()) == f_key)
            });
            let v_tog = view.clone();
            let v_port = view.clone();
            let v_orph = view.clone();
            let v_depth = view.clone();
            let v_rm = view.clone();
            let cur_depth = folder.sanitized_depth();
            let next_depth = if cur_depth >= 5 { 1 } else { cur_depth + 1 };
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .p_2p5()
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
                        .flex_1()
                        .min_w(px(180.0))
                        .child(
                            Switch::new(SharedString::from(format!("cf-en-{idx}")))
                                .checked(folder.enabled)
                                .on_change(move |checked, _, cx| {
                                    let en = *checked;
                                    let p = f_path_tog.clone();
                                    v_tog.update(cx, |app, cx| {
                                        if let Some(f) = app
                                            .state
                                            .settings
                                            .custom_scan_folders
                                            .iter_mut()
                                            .find(|x| x.path.eq_ignore_ascii_case(&p))
                                        {
                                            f.enabled = en;
                                            app.state.save_settings();
                                            cx.notify();
                                        }
                                    });
                                }),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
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
                                                .truncate()
                                                .child(
                                                    folder
                                                        .label
                                                        .clone()
                                                        .unwrap_or_else(|| f_path.clone()),
                                                ),
                                        )
                                        .when(is_missing, |row| {
                                            row.child(badge_pill(
                                                "Disconnected",
                                                cx.theme().warning,
                                                cx.theme().warning.opacity(0.16),
                                            ))
                                        })
                                        .when_some(root_report, |row, rep| {
                                            if is_missing
                                                && rep.status == RootScanStatus::SkippedUnavailable
                                            {
                                                return row;
                                            }
                                            let fg = match rep.status {
                                                RootScanStatus::Completed => cx.theme().success,
                                                RootScanStatus::SkippedDuplicateOverlap => {
                                                    cx.theme().muted_foreground
                                                }
                                                RootScanStatus::SkippedUnavailable
                                                | RootScanStatus::LimitReached
                                                | RootScanStatus::AccessError => cx.theme().warning,
                                            };
                                            let label = if rep.status == RootScanStatus::Completed {
                                                format!(
                                                    "{} • {}",
                                                    rep.status.display_label(),
                                                    crate::components::pluralize(
                                                        rep.apps_found,
                                                        "app",
                                                        "apps"
                                                    )
                                                )
                                            } else {
                                                rep.status.display_label().to_string()
                                            };
                                            row.child(badge_pill(&label, fg, fg.opacity(0.14)))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(f_path),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .flex_wrap()
                        .child(filter_chip_with_hint(
                            &format!("cf-depth-{idx}"),
                            &format!("Depth {cur_depth}"),
                            true,
                            None,
                            Some("Click to cycle folder scan depth (1–5)"),
                            cx,
                            move |_, cx| {
                                let p = f_path_depth.clone();
                                v_depth.update(cx, |app, cx| {
                                    if let Some(f) = app
                                        .state
                                        .settings
                                        .custom_scan_folders
                                        .iter_mut()
                                        .find(|x| x.path.eq_ignore_ascii_case(&p))
                                    {
                                        f.max_depth = next_depth;
                                        app.state.save_settings();
                                        cx.notify();
                                    }
                                });
                            },
                        ))
                        .child(filter_chip_with_hint(
                            &format!("cf-port-{idx}"),
                            "Portable EXEs",
                            folder.scan_portable_apps,
                            None,
                            Some("Toggle scanning loose portable executables in this folder"),
                            cx,
                            move |_, cx| {
                                let p = f_path_port.clone();
                                v_port.update(cx, |app, cx| {
                                    if let Some(f) = app
                                        .state
                                        .settings
                                        .custom_scan_folders
                                        .iter_mut()
                                        .find(|x| x.path.eq_ignore_ascii_case(&p))
                                    {
                                        f.scan_portable_apps = !f.scan_portable_apps;
                                        app.state.save_settings();
                                        cx.notify();
                                    }
                                });
                            },
                        ))
                        .child(filter_chip_with_hint(
                            &format!("cf-orph-{idx}"),
                            "Orphan Audit",
                            folder.scan_for_orphans,
                            None,
                            Some("Include this folder when running the Library Orphan Audit"),
                            cx,
                            move |_, cx| {
                                let p = f_path_orph.clone();
                                v_orph.update(cx, |app, cx| {
                                    if let Some(f) = app
                                        .state
                                        .settings
                                        .custom_scan_folders
                                        .iter_mut()
                                        .find(|x| x.path.eq_ignore_ascii_case(&p))
                                    {
                                        f.scan_for_orphans = !f.scan_for_orphans;
                                        app.state.save_settings();
                                        cx.notify();
                                    }
                                });
                            },
                        ))
                        .child(
                            Button::new(SharedString::from(format!("cf-open-{idx}")))
                                .ghost()
                                .xsmall()
                                .icon(IconName::FolderOpen)
                                .tooltip("Open folder in Explorer")
                                .on_click(move |_, _, cx| {
                                    cx.open_with_system(Path::new(&f_path_open));
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("cf-rm-{idx}")))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Trash)
                                .tooltip("Stop scanning this folder (files on disk are untouched)")
                                .on_click(move |_, _, cx| {
                                    let p = f_path_rm.clone();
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
            box_el
                .child(
                    div()
                        .pt_1()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(format!(
                            "Pinned Single App Folders ({})",
                            s.custom_apps.len()
                        )),
                )
                .children(s.custom_apps.iter().enumerate().map(|(idx, ca)| {
                    let p_open = ca.install_location.clone();
                    let id_rm = ca.id.clone();
                    let nm_rm = ca.name.clone();
                    let is_missing = !Path::new(&ca.install_location).is_dir();
                    let v_rm = view.clone();
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .p_2()
                        .rounded(px(8.0))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(if is_missing {
                            cx.theme().warning.opacity(0.55)
                        } else {
                            cx.theme().border
                        })
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(ca.name.clone()),
                                        )
                                        .when(is_missing, |row| {
                                            row.child(badge_pill(
                                                "Disconnected",
                                                cx.theme().warning,
                                                cx.theme().warning.opacity(0.16),
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(ca.install_location.clone()),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .child(
                                    Button::new(SharedString::from(format!("ca-open-{idx}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::FolderOpen)
                                        .tooltip("Open app folder in Explorer")
                                        .on_click(move |_, _, cx| {
                                            cx.open_with_system(Path::new(&p_open));
                                        }),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("ca-rm-{idx}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Trash)
                                        .tooltip("Unpin from Library (files remain on disk)")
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
        })
}
