use crate::app::AltairApp;
use crate::components::{badge_pill, filter_chip_with_hint};
use crate::views::settings::{field_label, toggle_row};
use altair_core::DriveScanMode;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(in crate::views::settings::updates_packages) fn render_drives_section(
    app_root: &AltairApp,
    view: &Entity<AltairApp>,
    cx: &App,
) -> Div {
    let state = &app_root.state;
    let s = &state.settings;
    let drives = &state.detected_drives;
    let v_ref_drives = view.clone();
    let v_rescan_now = view.clone();

    v_flex()
        .gap_3()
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
                                app.audit_setting_change("Drive Scan Mode", mode.display_label());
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
                                                for d in &detected_snapshot {
                                                    if !d.is_removable
                                                        && !st.excluded_drives.iter().any(|ex| {
                                                            ex.eq_ignore_ascii_case(&d.letter)
                                                        })
                                                    {
                                                        st.scanned_drives.push(d.letter.clone());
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
        .when_some(state.drive_scan_summary.as_ref(), |box_el, sum| {
            let fg = if sum.complete {
                cx.theme().success
            } else {
                cx.theme().warning
            };
            let msg = if sum.complete {
                format!(
                    "Last scan complete: {} scanned, {}, {} discovered",
                    crate::components::pluralize(sum.roots_scanned, "root", "roots"),
                    crate::components::pluralize(sum.dirs_visited, "dir", "dirs"),
                    crate::components::pluralize(sum.apps_discovered, "app", "apps")
                )
            } else {
                format!(
                    "Last scan partial: {} scanned, {} unavailable, {} limited, {} • {}",
                    sum.roots_scanned,
                    sum.roots_unavailable,
                    sum.roots_limited,
                    crate::components::pluralize(sum.access_errors, "access error", "access errors"),
                    crate::components::pluralize(sum.apps_discovered, "app", "apps")
                )
            };
            box_el.child(badge_pill(&msg, fg, fg.opacity(0.14)))
        })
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
}
