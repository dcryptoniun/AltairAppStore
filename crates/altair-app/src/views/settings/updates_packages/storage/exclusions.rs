use crate::app::AltairApp;
use crate::views::settings::field_label;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(in crate::views::settings::updates_packages) fn render_exclusions_section(
    app_root: &AltairApp,
    view: &Entity<AltairApp>,
    cx: &App,
) -> Div {
    let s = &app_root.state.settings;
    let v_add_excl = view.clone();
    let v_add_keep = view.clone();
    let v_reset_keep = view.clone();

    v_flex()
        .gap_3()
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
                            div().flex_1().min_w(px(200.0)).child(
                                Input::new(&app_root.scan_exclude_input)
                                    .small()
                                    .cleanable(true),
                            ),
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
                            div().flex_1().min_w(px(200.0)).child(
                                Input::new(&app_root.preserve_pattern_input)
                                    .small()
                                    .cleanable(true),
                            ),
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
                .child(
                    h_flex().gap_1p5().flex_wrap().children(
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
                    ),
                ),
        )
}
