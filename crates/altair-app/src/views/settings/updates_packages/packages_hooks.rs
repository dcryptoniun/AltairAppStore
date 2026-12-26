use crate::app::AltairApp;
use gpui_kit::component::v_flex;
use gpui_kit::*;

use super::{hooks_workbench, install_defaults, network_catalog, providers, storage_locations};

pub fn render_packages_hooks_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    v_flex()
        .gap_4()
        .w_full()
        .child(providers::render_providers_section(
            app_root,
            view.clone(),
            cx,
        ))
        .child(install_defaults::render_install_defaults_section(
            app_root,
            view.clone(),
            cx,
        ))
        .child(storage_locations::render_storage_locations_section(
            app_root,
            view.clone(),
            cx,
        ))
        .child(network_catalog::render_network_catalog_section(
            app_root,
            view.clone(),
            cx,
        ))
        .child(hooks_workbench::render_hooks_workbench_section(
            app_root, view, cx,
        ))
}
