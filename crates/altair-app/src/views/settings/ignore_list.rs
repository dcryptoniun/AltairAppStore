use crate::app::AltairApp;
use gpui_kit::component::v_flex;
use gpui_kit::*;

use super::settings_section;

pub(super) fn render_ignore_list_tab(
    app_root: &AltairApp,
    view: Entity<AltairApp>,
    cx: &App,
) -> Div {
    let state = &app_root.state;
    v_flex().gap_4().w_full().child(settings_section(
        &state.t("settings-ignored-section"),
        crate::views::updates::render_suppressed_updates_card(state, "set", view, cx),
        cx,
    ))
}
