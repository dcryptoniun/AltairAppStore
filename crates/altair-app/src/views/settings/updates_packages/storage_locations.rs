use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::views::settings::{field_label, settings_section, toggle_row};
use altair_core::{DriveScanMode, PortableUpdateBackupMode};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;

pub(super) fn render_storage_locations_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    let state = &app_root.state;
    let s = &state.settings;
    let drives = &state.detected_drives;

    let v_ref_drives = view.clone();
    let v_pick_global = view.clone();
    let v_save_global = view.clone();
    let v_clear_global = view.clone();
    let v_pick_port = view.clone();
    let v_save_port = view.clone();
    let v_clear_port = view.clone();
    let v_add_folder_txt = view.clone();
    let v_pick_folder = view.clone();
    let v_pick_app = view.clone();
    let v_rescan_now = view.clone();
    let v_add_excl = view.clone();
    let v_add_keep = view.clone();
    let v_reset_keep = view.clone();

    let global_dir_val = s.custom_install_dir.clone();
    let port_root_val = s.portable_custom_root.clone();

    settings_section(
        "Drives, Custom Folders & Location Preservation",
        v_flex()
            .gap_3p5()
            // 1. Multi-drive auto-detection policy
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label("Drive Scan Mode", cx))
                    .children(DriveScanMode::all().into_iter().map(|mode| {
                        let v = view.clone();
                        filter_chip_with_hint(
                            &format!("drv-mode-{mode:?}"),
                            mode.display_label(),
                            s.drive_scan_mode == mode,
                            None,
                            Some(match mode {
                                DriveScanMode::SystemOnly => "Only auto-scan C:\\ app folders",
                                DriveScanMode::AllFixedDrives => {
                                    "Auto-scan all internal SSD/HDD drives (C:, D:, E:, ...)"
                                }
                                DriveScanMode::SelectedDrives => {
                                    "Only scan the specific drives toggled on below"
                                }
                                DriveScanMode::AllFixedAndRemovable => {
                                    "Also scan removable USB / external portable drives"
                                }
                            }),
                            cx,
                            move |_, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.drive_scan_mode = mode;
                                    app.state.save_settings();
                                    app.audit_setting_change(
                                        "Drive Scan Mode",
                                        mode.display_label(),
                                    );
                                    cx.notify();
                                });
                            },
                        )
                    }))
                    .child(
                        Button::new("drv-refresh-btn")
                            .outline()
                            .xsmall()
                            .icon(IconName::RefreshCw)
                            .label("Refresh Drives")
                            .on_click(move |_, _, cx| {
                                v_ref_drives.update(cx, |app, cx| {
                                    app.refresh_detected_drives(cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("drv-rescan-lib")
                            .primary()
                            .xsmall()
                            .icon(IconName::ScanSearch)
                            .label("Rescan Library")
                            .on_click(move |_, _, cx| {
                                v_rescan_now.update(cx, |app, cx| {
                                    app.refresh_installed_inventory(true, cx);
                                });
                            }),
                    ),
            )
            // 2. Live detected drives chips
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(field_label("Detected Drives", cx))
                    .when(drives.is_empty(), |row| {
                        row.child(badge_pill(
                            "No drives detected yet — click Refresh Drives",
                            cx.theme().muted_foreground,
                            cx.theme().secondary,
                        ))
                    })
                    .children(drives.iter().map(|drv| {
                        let letter = drv.letter.clone();
                        let is_rem = drv.is_removable;
                        let enabled = s.is_drive_enabled_for_scan(&letter, is_rem);
                        let summary = drv.display_summary();
                        let v_drv = view.clone();
                        filter_chip_with_hint(
                            &format!("drv-tog-{letter}"),
                            &summary,
                            enabled,
                            None,
                            Some("Click to include or exclude this drive during auto-detection"),
                            cx,
                            move |_, cx| {
                                let lt = letter.clone();
                                v_drv.update(cx, |app, cx| {
                                    let detected_snapshot = app.state.detected_drives.clone();
                                    let st = &mut app.state.settings;
                                    let currently_on = st.is_drive_enabled_for_scan(&lt, is_rem);
                                    let mut switched_mode_note: Option<String> = None;
                                    if currently_on {
                                        if !st
                                            .excluded_drives
                                            .iter()
                                            .any(|d| d.eq_ignore_ascii_case(&lt))
                                        {
                                            st.excluded_drives.push(lt.clone());
                                        }
                                        st.scanned_drives.retain(|d| !d.eq_ignore_ascii_case(&lt));
                                    } else {
                                        st.excluded_drives.retain(|d| !d.eq_ignore_ascii_case(&lt));
                                        match st.drive_scan_mode {
                                            DriveScanMode::SystemOnly => {
                                                let sys =
                                                    altair_core::AltairSettings::system_drive_letter();
                                                st.drive_scan_mode = DriveScanMode::SelectedDrives;
                                                st.scanned_drives = vec![sys, lt.clone()];
                                                st.scanned_drives.sort();
                                                st.scanned_drives.dedup();
                                                switched_mode_note = Some(format!(
                                                    "Switched to Selected Drives to include {lt}."
                                                ));
                                            }
                                            DriveScanMode::AllFixedDrives if is_rem => {
                                                st.drive_scan_mode =
                                                    DriveScanMode::AllFixedAndRemovable;
                                                switched_mode_note = Some(format!(
                                                    "Switched to All Fixed + Removable to include USB drive {lt}."
                                                ));
                                            }
                                            DriveScanMode::SelectedDrives => {
                                                if st.scanned_drives.is_empty() {
                                                    // Seed currently-enabled fixed drives before adding the new one.
                                                    for d in &detected_snapshot {
                                                        if !d.is_removable
                                                            && !st.excluded_drives.iter().any(|ex| {
                                                                ex.eq_ignore_ascii_case(&d.letter)
                                                            })
                                                        {
                                                            st.scanned_drives
                                                                .push(d.letter.clone());
                                                        }
                                                    }
                                                }
                                                if !st
                                                    .scanned_drives
                                                    .iter()
                                                    .any(|d| d.eq_ignore_ascii_case(&lt))
                                                {
                                                    st.scanned_drives.push(lt.clone());
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                    app.state.save_settings();
                                    app.audit_setting_change(
                                        "Drive Scan Toggle",
                                        &format!(
                                            "{lt} -> {}",
                                            if currently_on { "Excluded" } else { "Included" }
                                        ),
                                    );
                                    if let Some(note) = switched_mode_note {
                                        app.push_toast(
                                            Some("Drive Scan Mode Updated"),
                                            note,
                                            Some(crate::toasts::ToastLevel::Info),
                                            cx,
                                        );
                                    }
                                    cx.notify();
                                });
                            },
                        )
                    }))
                    .when(
                        s.drive_scan_mode == DriveScanMode::SelectedDrives
                            && s.scanned_drives.is_empty(),
                        |row| {
                            row.child(badge_pill(
                                "None selected — defaulting to all fixed drives",
                                cx.theme().warning,
                                cx.theme().warning.opacity(0.14),
                            ))
                        },
                    ),
            )
            // 3. Discovery toggles & depth
            .child(toggle_row(
                "stor-well-known",
                "Scan well-known app folders across enabled drives",
                s.scan_well_known_app_dirs,
                Some("Checks Program Files, Program Files (x86), Apps, Portable, PortableApps, Programs, Tools, Games, Software, Utilities, and Scoop"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.scan_well_known_app_dirs = c;
                            app.state.save_settings();
                            cx.notify();
                        });
                    }
                },
            ))
            .child(toggle_row(
                "stor-unreg-exes",
                "Detect unregistered / portable .exe apps",
                s.scan_include_unregistered_exes,
                Some("Finds PortableApps layouts and loose portable app folders even without Windows Registry ARP entries"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.scan_include_unregistered_exes = c;
                            app.state.save_settings();
                            cx.notify();
                        });
                    }
                },
            ))
            .child(toggle_row(
                "stor-scan-global",
                "Auto-scan default custom install root",
                s.scan_custom_dir_subfolders,
                Some("Automatically include the Global Custom Install Root below during Library scans"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.scan_custom_dir_subfolders = c;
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
                    .child(field_label("Default Scan Depth", cx))
                    .children([1u8, 2, 3, 4, 5].into_iter().map(|d| {
                        let v = view.clone();
                        filter_chip_with_hint(
                            &format!("stor-depth-{d}"),
                            &format!("{d} level{}", if d == 1 { "" } else { "s" }),
                            s.sanitized_scan_depth() == d,
                            None,
                            Some("How deeply to inspect subfolders inside each drive app root"),
                            cx,
                            move |_, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.scan_folder_max_depth = d;
                                    app.state.save_settings();
                                    cx.notify();
                                });
                            },
                        )
                    })),
            )
            // 4. Global custom install root & portable root
            .child(div().h(px(1.0)).w_full().bg(cx.theme().border))
            .child(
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
                            .when_some(global_dir_val.clone(), |row, dir| {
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
                            .when_some(port_root_val.clone(), |row, dir| {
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
                    ),
            )
            // 5. Custom scan folders list + add bar
            .child(div().h(px(1.0)).w_full().bg(cx.theme().border))
            .child(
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
                                                                    .unwrap_or_else(|| {
                                                                        f_path.clone()
                                                                    }),
                                                            ),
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
                                            .tooltip("Stop scanning this folder (files are untouched)")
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
                                                Button::new(SharedString::from(format!(
                                                    "ca-open-{idx}"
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
                                                    "ca-rm-{idx}"
                                                )))
                                                .ghost()
                                                .xsmall()
                                                .icon(IconName::Trash)
                                                .tooltip("Unpin from Library (files remain on disk)")
                                                .on_click(move |_, _, cx| {
                                                    let id = id_rm.clone();
                                                    let nm = nm_rm.clone();
                                                    v_rm.update(cx, |app, cx| {
                                                        if app
                                                            .state
                                                            .settings
                                                            .remove_custom_app(&id)
                                                        {
                                                            app.state.save_settings();
                                                            app.push_toast(
                                                                None,
                                                                format!(
                                                                    "Unpinned '{nm}' from Library (files kept on disk)."
                                                                ),
                                                                Some(
                                                                    crate::toasts::ToastLevel::Info,
                                                                ),
                                                                cx,
                                                            );
                                                            app.refresh_installed_inventory(
                                                                true, cx,
                                                            );
                                                        }
                                                    });
                                                }),
                                            ),
                                    )
                            }))
                    }),
            )
            // 6. Update location preservation & portable data safety
            .child(div().h(px(1.0)).w_full().bg(cx.theme().border))
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .child("Update Location Preservation & Data Safety"),
            )
            .child(toggle_row(
                "stor-preserve-loc",
                "Preserve custom install location when updating apps",
                s.preserve_custom_location_on_update,
                Some("Automatically passes each app's detected or locked folder to WinGet (--location) and updates GitHub portable apps in-place so duplicates are never created on C:\\"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.preserve_custom_location_on_update = c;
                            app.state.save_settings();
                            cx.notify();
                        });
                    }
                },
            ))
            .child(toggle_row(
                "stor-auto-remember",
                "Remember non-default custom locations automatically",
                s.auto_remember_custom_location,
                Some("Saves custom install directories detected during install/update into per-app overrides"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.auto_remember_custom_location = c;
                            app.state.save_settings();
                            cx.notify();
                        });
                    }
                },
            ))
            .child(toggle_row(
                "stor-dup-guard",
                "Prevent duplicate installations during updates",
                s.prevent_duplicate_install_on_update,
                Some("Blocks cross-source fallbacks from installing a second copy on C:\\ when an app lives in a custom folder or non-system drive"),
                cx,
                {
                    let v = view.clone();
                    move |c, cx| {
                        v.update(cx, |app, cx| {
                            app.state.settings.prevent_duplicate_install_on_update = c;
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
                    .child(field_label("Pre-Update Backup", cx))
                    .children(PortableUpdateBackupMode::all().into_iter().map(|mode| {
                        let v = view.clone();
                        filter_chip_with_hint(
                            &format!("stor-bkp-{mode:?}"),
                            mode.display_label(),
                            s.portable_update_backup_mode == mode,
                            None,
                            Some(match mode {
                                PortableUpdateBackupMode::Off => "Do not create pre-update snapshots",
                                PortableUpdateBackupMode::DataOnly => {
                                    "Back up matching user data & config files before updating portable apps in-place"
                                }
                                PortableUpdateBackupMode::FullSnapshot => {
                                    "Create a full folder snapshot inside your Altair Backup directory before updating portable apps"
                                }
                            }),
                            cx,
                            move |_, cx| {
                                v.update(cx, |app, cx| {
                                    app.state.settings.portable_update_backup_mode = mode;
                                    app.state.save_settings();
                                    cx.notify();
                                });
                            },
                        )
                    }))
                    .child({
                        let v_bkp_open = view.clone();
                        Button::new("stor-bkp-open")
                            .ghost()
                            .xsmall()
                            .icon(IconName::FolderOpen)
                            .label("Open Backups")
                            .tooltip("Open portable pre-update backup snapshots in Explorer")
                            .on_click(move |_, _, cx| {
                                v_bkp_open.update(cx, |app, cx| {
                                    app.open_portable_backups_folder(cx);
                                });
                            })
                    }),
            )
            // 7. Excluded folder names & preserve patterns
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(field_label("Skip Folders", cx))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(200.0))
                                    .child(Input::new(&app_root.scan_exclude_input).small().cleanable(true)),
                            )
                            .child(
                                Button::new("stor-add-excl")
                                    .outline()
                                    .small()
                                    .label("Add Skip")
                                    .on_click(move |_, window, cx| {
                                        v_add_excl.update(cx, |app, cx| {
                                            app.add_scan_exclude_pattern_from_input(window, cx);
                                        });
                                    }),
                            ),
                    )
                    .when(!s.scan_exclude_patterns.is_empty(), |box_el| {
                        box_el.child(h_flex().gap_1p5().flex_wrap().children(
                            s.scan_exclude_patterns.iter().enumerate().map(|(i, pat)| {
                                let p_rm = pat.clone();
                                let v_rm = view.clone();
                                Button::new(SharedString::from(format!("stor-excl-rm-{i}")))
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::X)
                                    .label(pat.clone())
                                    .tooltip("Remove exclusion pattern")
                                    .on_click(move |_, _, cx| {
                                        let p = p_rm.clone();
                                        v_rm.update(cx, |app, cx| {
                                            app.state
                                                .settings
                                                .scan_exclude_patterns
                                                .retain(|x| !x.eq_ignore_ascii_case(&p));
                                            app.state.save_settings();
                                            cx.notify();
                                        });
                                    })
                            }),
                        ))
                    }),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(field_label("Preserve Data", cx))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(200.0))
                                    .child(Input::new(&app_root.preserve_pattern_input).small().cleanable(true)),
                            )
                            .child(
                                Button::new("stor-add-keep")
                                    .outline()
                                    .small()
                                    .label("Add Pattern")
                                    .on_click(move |_, window, cx| {
                                        v_add_keep.update(cx, |app, cx| {
                                            app.add_preserve_data_pattern_from_input(window, cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("stor-reset-keep")
                                    .ghost()
                                    .xsmall()
                                    .label("Reset Defaults")
                                    .on_click(move |_, _, cx| {
                                        v_reset_keep.update(cx, |app, cx| {
                                            app.state.settings.portable_preserve_data_patterns =
                                                altair_core::default_portable_preserve_patterns();
                                            app.state.save_settings();
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                    .child(h_flex().gap_1p5().flex_wrap().children(
                        s.portable_preserve_data_patterns
                            .iter()
                            .enumerate()
                            .map(|(i, pat)| {
                                let p_rm = pat.clone();
                                let v_rm = view.clone();
                                Button::new(SharedString::from(format!("stor-keep-rm-{i}")))
                                    .outline()
                                    .xsmall()
                                    .icon(IconName::X)
                                    .label(pat.clone())
                                    .tooltip("Remove data-preservation pattern")
                                    .on_click(move |_, _, cx| {
                                        let p = p_rm.clone();
                                        v_rm.update(cx, |app, cx| {
                                            app.state
                                                .settings
                                                .portable_preserve_data_patterns
                                                .retain(|x| !x.eq_ignore_ascii_case(&p));
                                            app.state.save_settings();
                                            cx.notify();
                                        });
                                    })
                            }),
                    )),
            ),
        cx,
    )
    .into_any_element()
}
