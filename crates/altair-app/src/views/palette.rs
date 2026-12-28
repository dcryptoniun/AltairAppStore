use crate::app::AltairApp;
use crate::components::app_squircle_icon_with_cache;
use crate::state::{AltairState, Screen};
use altair_core::CardDensity;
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
    let app_matches = state.matching_palette_apps(palette_query);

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
                app.palette_query.clear();
                cx.notify();
            });
        })
        .child(
            div()
                .id("cmd-palette-card")
                .w(px(620.0))
                .max_w_full()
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
                                        .child(state.t("palette-quick-actions")),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .px_2()
                                        .flex_wrap()
                                        .child(
                                            Button::new("pal-fav")
                                                .outline()
                                                .xsmall()
                                                .label(state.tf(
                                                    "palette-favorites",
                                                    &[(
                                                        "count",
                                                        altair_core::FluentValue::from(
                                                            state.favorite_count() as i64,
                                                        ),
                                                    )],
                                                ))
                                                .on_click({
                                                    let v_fav = view.clone();
                                                    move |_, _, cx| {
                                                        v_fav.update(cx, |app, cx| {
                                                            app.state.command_palette_open = false;
                                                            app.state.browse_favorites_only = true;
                                                            app.state.refresh_browse_results();
                                                            app.navigate(Screen::Browse, cx);
                                                        });
                                                    }
                                                }),
                                        )
                                        .child(
                                            Button::new("pal-upd")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::ArrowUp)
                                                .label(state.t("palette-check-updates"))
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
                                                .label(state.t("palette-go-library"))
                                                .on_click(move |_, _, cx| {
                                                    v_lib.update(cx, |app, cx| {
                                                        app.state.command_palette_open = false;
                                                        app.navigate(Screen::Library, cx);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("pal-cleaner")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Trash)
                                                .label(state.t("nav-cleaner"))
                                                .on_click({
                                                    let v_cln = view.clone();
                                                    move |_, _, cx| {
                                                        v_cln.update(cx, |app, cx| {
                                                            app.state.command_palette_open = false;
                                                            app.navigate(Screen::Cleaner, cx);
                                                        });
                                                    }
                                                }),
                                        )
                                        .child(
                                            Button::new("pal-debloater")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Sparkles)
                                                .label(state.t("nav-debloater"))
                                                .on_click({
                                                    let v_deb = view.clone();
                                                    move |_, _, cx| {
                                                        v_deb.update(cx, |app, cx| {
                                                            app.state.command_palette_open = false;
                                                            app.navigate(Screen::Debloater, cx);
                                                        });
                                                    }
                                                }),
                                        )
                                        .child(
                                            Button::new("pal-recovery")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::ShieldCheck)
                                                .label(state.t("nav-recovery"))
                                                .on_click({
                                                    let v_rec = view.clone();
                                                    move |_, _, cx| {
                                                        v_rec.update(cx, |app, cx| {
                                                            app.state.command_palette_open = false;
                                                            app.navigate(Screen::Recovery, cx);
                                                        });
                                                    }
                                                }),
                                        )
                                        .child(
                                            Button::new("pal-ignore")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::EyeOff)
                                                .label(state.t("palette-ignore-list"))
                                                .on_click({
                                                    let v_ign = view.clone();
                                                    move |_, _, cx| {
                                                        v_ign.update(cx, |app, cx| {
                                                            app.state.command_palette_open = false;
                                                            app.open_ignore_list_in_library(cx);
                                                        });
                                                    }
                                                }),
                                        )
                                        .child(
                                            Button::new("pal-density")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::ListFilter)
                                                .label(match state.settings.card_density {
                                                    CardDensity::Compact => {
                                                        state.t("palette-density-compact")
                                                    }
                                                    CardDensity::Comfortable => {
                                                        state.t("palette-density-comfortable")
                                                    }
                                                    CardDensity::Spacious => {
                                                        state.t("palette-density-spacious")
                                                    }
                                                })
                                                .on_click({
                                                    let v_den = view.clone();
                                                    move |_, _, cx| {
                                                        v_den.update(cx, |app, cx| {
                                                            app.state.settings.card_density =
                                                                match app
                                                                    .state
                                                                    .settings
                                                                    .card_density
                                                                {
                                                                    CardDensity::Compact => {
                                                                        CardDensity::Comfortable
                                                                    }
                                                                    CardDensity::Comfortable => {
                                                                        CardDensity::Spacious
                                                                    }
                                                                    CardDensity::Spacious => {
                                                                        CardDensity::Compact
                                                                    }
                                                                };
                                                            app.state.save_settings();
                                                            cx.notify();
                                                        });
                                                    }
                                                }),
                                        )
                                        .child(
                                            Button::new("pal-set")
                                                .outline()
                                                .xsmall()
                                                .icon(IconName::Settings)
                                                .label(state.t("palette-open-settings"))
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
                                        .child(if state.searching_winget {
                                            state.t("palette-apps-searching")
                                        } else {
                                            state.t("palette-apps-header")
                                        }),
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
                                                .child(app_squircle_icon_with_cache(
                                                    app,
                                                    state
                                                        .icon_paths
                                                        .get(&app.slug)
                                                        .map(|p| p.as_path()),
                                                    28.0,
                                                ))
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
                                        .child(state.t("palette-footer-hint")),
                                ),
                        ),
                ),
        )
}
