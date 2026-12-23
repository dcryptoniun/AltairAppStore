use crate::app::AltairApp;
use crate::components::badge_pill;
use crate::state::AltairState;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

pub(super) fn render_program_files_orphans_panel(
    state: &AltairState,
    view: Entity<AltairApp>,
    cx: &App,
) -> Option<AnyElement> {
    if !state.program_files_orphans_open {
        return None;
    }
    let v_close = view.clone();
    let v_rescan = view;
    Some(
        div()
            .p_4()
            .rounded(px(12.0))
            .bg(cx.theme().secondary)
            .border_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(if state.scanning_program_orphans {
                                        "Scanning Program Files for orphaned folders...".to_string()
                                    } else {
                                        format!(
                                            "Program Files Orphan Audit ({} found)",
                                            state.program_files_orphans.len()
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(
                                        Button::new("pf-orph-rescan")
                                            .outline()
                                            .small()
                                            .icon(IconName::RefreshCw)
                                            .label("Rescan")
                                            .on_click(move |_, _, cx| {
                                                v_rescan.update(cx, |app, cx| {
                                                    app.scan_program_files_orphans_now(cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("pf-orph-close")
                                            .ghost()
                                            .small()
                                            .icon(IconName::X)
                                            .on_click(move |_, _, cx| {
                                                v_close.update(cx, |app, cx| {
                                                    app.state.program_files_orphans_open = false;
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .children(state.program_files_orphans.iter().take(25).enumerate().map(
                        |(idx, orphan)| {
                            let path = orphan.path.clone();
                            let tip = SharedString::from(orphan.confidence.summary_tooltip());
                            h_flex()
                                .justify_between()
                                .items_center()
                                .p_2()
                                .rounded(px(8.0))
                                .bg(cx.theme().popover)
                                .border_1()
                                .border_color(cx.theme().border)
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            h_flex()
                                                .id(SharedString::from(format!("pf-why-{idx}")))
                                                .child(badge_pill(
                                                    orphan.confidence.tier.label(),
                                                    cx.theme().muted_foreground,
                                                    cx.theme().secondary,
                                                ))
                                                .tooltip(move |window, cx| {
                                                    Tooltip::new(tip.clone()).build(window, cx)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(orphan.path.display().to_string()),
                                        ),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("pf-open-{idx}")))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::FolderOpen)
                                        .on_click(move |_, _, cx| {
                                            cx.open_with_system(&path);
                                        }),
                                )
                        },
                    )),
            )
            .into_any_element(),
    )
}
