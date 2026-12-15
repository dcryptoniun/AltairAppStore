use crate::app::AltairApp;
use gpui_kit::component::v_flex;
use gpui_kit::*;

use super::{install_network, providers};

pub fn render_packages_hooks_tab(app_root: &AltairApp, view: Entity<AltairApp>, cx: &App) -> Div {
    v_flex()
        .gap_4()
        .w_full()
        .child(providers::render_providers_section(
            app_root,
            view.clone(),
            cx,
        ))
        .child(install_network::render_install_network_section(
            app_root, view, cx,
        ))
}
