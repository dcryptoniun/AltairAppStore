use crate::app::AltairApp;
use crate::components::app_squircle_icon;
use crate::state::{AltairState, Screen};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Global Ctrl+K Command Palette overlay for keyboard-first navigation & actions.
pub fn render_command_palette(
    state: &AltairState,
    palette_input: &Entity<InputState>,
    palette_query: &str,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let q = palette_query.trim().to_ascii_lowercase();
    let app_matches: Vec<_> = state
        .curated_apps
        .iter()
        .filter(|a| {
            q.is_empty()
                || a.name.to_ascii_lowercase().contains(&q)
                || a.slug.to_ascii_lowercase().contains(&q)
                || a.publisher.to_ascii_lowercase().contains(&q)
        })
        .take(7)
        .collect();

    let v_backdrop = view.clone();
    let v_upd = view.clone();
    let v_lib = view.clone();
    let v_set = view.clone();

    div()
        .id("cmd-palette-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x0000_0088))
        .flex()
        .items_start()
        .justify_center()
        .pt(px(84.0))
        .on_click(move |_, _, cx| {
            v_backdrop.update(cx, |app, cx| {
                app.state.command_palette_open = false;
                cx.notify();
            });
        })
        .child(
            div()
                .id("cmd-palette-card")
                .w(px(620.0))
                .rounded(px(14.0))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().primary.opacity(0.45))
                .shadow_lg()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    v_flex()
                        .p_3()
                        .gap_3()
                        .child(
                            Input::new(palette_input)
                                .cleanable(true)
                                .prefix(Icon::new(IconName::Search).small()),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .px_2()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("QUICK ACTIONS"),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .px_2()
                                        .flex_wrap()
                                        .child(
                                            Button::new("pal-upd")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::ArrowUp)
                                                .label("Check / Run Updates")
                                                .on_click(move |_, _, cx| {
                                                    v_upd.update(cx, |app, cx| {
                                                        app.state.command_palette_open = false;
                                                        app.navigate(Screen::Updates, cx);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("pal-lib")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Package)
                                                .label("Go to Library")
                                                .on_click(move |_, _, cx| {
                                                    v_lib.update(cx, |app, cx| {
                                                        app.state.command_palette_open = false;
                                                        app.navigate(Screen::Library, cx);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("pal-set")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Settings)
                                                .label("Open Settings")
                                                .on_click(move |_, _, cx| {
                                                    v_set.update(cx, |app, cx| {
                                                        app.state.command_palette_open = false;
                                                        app.navigate(Screen::Settings, cx);
                                                    });
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .pt_1()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("APPLICATIONS"),
                                )
                                .children(app_matches.into_iter().map(|app| {
                                    let slug = app.slug.clone();
                                    let v_open = view.clone();
                                    div()
                                        .id(SharedString::from(format!("pal-app-{}", app.slug)))
                                        .px_2p5()
                                        .py_2()
                                        .rounded(px(8.0))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(cx.theme().secondary))
                                        .on_click(move |_, _, cx| {
                                            let s = slug.clone();
                                            v_open.update(cx, |this, cx| {
                                                this.state.command_palette_open = false;
                                                this.open_app_detail(&s, cx);
                                            });
                                        })
                                        .child(
                                            h_flex()
                                                .gap_3()
                                                .items_center()
                                                .child(app_squircle_icon(app, 28.0))
                                                .child(
                                                    v_flex()
                                                        .flex_1()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_medium()
                                                                .text_color(cx.theme().foreground)
                                                                .child(app.name.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .child(app.summary.clone()),
                                                        ),
                                                ),
                                        )
                                }))
                                .child(
                                    div()
                                        .px_2()
                                        .pt_1()
                                        .border_t_1()
                                        .border_color(cx.theme().border)
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Press Enter to open top match • Esc to close"),
                                ),
                        ),
                ),
        )
}
