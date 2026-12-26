use crate::app::AltairApp;
use crate::components::filter_chip_with_hint;
use crate::views::settings::{field_label, toggle_row};
use altair_core::PortableUpdateBackupMode;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

pub(in crate::views::settings::updates_packages) fn render_preservation_section(
    app_root: &AltairApp,
    view: &Entity<AltairApp>,
    cx: &App,
) -> Div {
    let s = &app_root.state.settings;
    let v_bkp_open = view.clone();

    v_flex()
        .gap_2p5()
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
            Some("Automatically passes each app's detected or locked folder to WinGet (--location), verifies the resulting path after updates, and updates GitHub portable apps in-place"),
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
                                "Back up matching user data & config files with a versioned completeness manifest before updating portable apps in-place"
                            }
                            PortableUpdateBackupMode::FullSnapshot => {
                                "Create a full folder snapshot with a versioned completeness manifest inside your Altair Backup directory"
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
                .child(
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
                        }),
                ),
        )
}
