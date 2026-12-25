use super::storage::{custom_folders, drives, exclusions, install_locations, preservation};
use crate::app::AltairApp;
use crate::views::settings::settings_section;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::*;

pub(super) fn render_storage_locations_section(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> AnyElement {
    settings_section(
        "Drives, Custom Folders & Location Preservation",
        v_flex()
            .gap_3p5()
            .child(drives::render_drives_section(app_root, &view, cx))
            .child(div().h(px(1.0)).w_full().bg(cx.theme().border))
            .child(install_locations::render_install_locations_section(
                app_root, &view, cx,
            ))
            .child(div().h(px(1.0)).w_full().bg(cx.theme().border))
            .child(custom_folders::render_custom_folders_section(
                app_root, &view, cx,
            ))
            .child(div().h(px(1.0)).w_full().bg(cx.theme().border))
            .child(preservation::render_preservation_section(
                app_root, &view, cx,
            ))
            .child(exclusions::render_exclusions_section(app_root, &view, cx)),
        cx,
    )
    .into_any_element()
}
