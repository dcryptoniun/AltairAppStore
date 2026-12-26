use crate::app::AltairApp;
use crate::components::{app_squircle_icon_with_cache, badge_pill};
use crate::state::{AltairState, Screen};
use altair_core::StarterPack;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(super) fn render_hero_banner(
    state: &AltairState,
    pack: &StarterPack,
    active_idx: usize,
    total_packs: usize,
    view: Entity<AltairApp>,
    cx: &App,
) -> Stateful<Div> {
    let v_prev = view.clone();
    let v_next = view.clone();
    let v_pause = view.clone();
    let v_open = view.clone();
    let v_install = view.clone();
    let v_dots = view;
    let pack_slug = pack.slug.clone();
    let app_slugs = pack.app_slugs.clone();
    let paused = state.spotlight_paused;

    let primary = cx.theme().primary;
    let border = primary.opacity(0.35);
    div()
        .id("disc-hero-banner")
        .w_full()
        .min_h(px(230.0))
        .p_6()
        .rounded(px(16.0))
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(border)
        .hover(move |s| s.border_color(primary.opacity(0.6)).shadow_md())
        .child(
            v_flex()
                .h_full()
                .justify_between()
                .gap_4()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(badge_pill(
                            &state.t("discover-featured-pack-badge"),
                            cx.theme().accent,
                            cx.theme().accent.opacity(0.16),
                        ))
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .when(total_packs > 1, |row| {
                                    row.child(
                                        Button::new("hero-toggle-auto")
                                            .ghost()
                                            .xsmall()
                                            .icon(if paused {
                                                IconName::Play
                                            } else {
                                                IconName::Square
                                            })
                                            .tooltip(if paused {
                                                "Resume auto-rotation"
                                            } else {
                                                "Pause auto-rotation"
                                            })
                                            .on_click(move |_, _, cx| {
                                                v_pause.update(cx, |app, cx| {
                                                    app.state.spotlight_paused =
                                                        !app.state.spotlight_paused;
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                    .child(
                                        h_flex().gap_1().items_center().px_1().children(
                                            (0..total_packs.min(8)).map(|idx| {
                                                let is_active = idx == (active_idx % total_packs);
                                                let v_dot = v_dots.clone();
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "hero-dot-{idx}"
                                                    )))
                                                    .cursor_pointer()
                                                    .h(px(6.0))
                                                    .w(px(if is_active { 18.0 } else { 6.0 }))
                                                    .rounded_full()
                                                    .bg(if is_active {
                                                        cx.theme().primary
                                                    } else {
                                                        cx.theme().muted_foreground.opacity(0.35)
                                                    })
                                                    .on_click(move |_, _, cx| {
                                                        v_dot.update(cx, |app, cx| {
                                                            app.state.spotlight_index = idx;
                                                            app.state
                                                                .spotlight_manual_interaction_at =
                                                                Some(std::time::Instant::now());
                                                            cx.notify();
                                                        });
                                                    })
                                            }),
                                        ),
                                    )
                                })
                                .child(
                                    Button::new("hero-prev")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ChevronLeft)
                                        .on_click(move |_, _, cx| {
                                            v_prev.update(cx, |app, cx| {
                                                let len = app.state.starter_packs.len().max(1);
                                                app.state.spotlight_index =
                                                    (app.state.spotlight_index + len - 1) % len;
                                                app.state.spotlight_manual_interaction_at =
                                                    Some(std::time::Instant::now());
                                                cx.notify();
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("hero-next")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ChevronRight)
                                        .on_click(move |_, _, cx| {
                                            v_next.update(cx, |app, cx| {
                                                let len = app.state.starter_packs.len().max(1);
                                                app.state.spotlight_index =
                                                    (app.state.spotlight_index + 1) % len;
                                                app.state.spotlight_manual_interaction_at =
                                                    Some(std::time::Instant::now());
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .text_2xl()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child(state.localized_pack_name(pack)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .max_w(px(680.0))
                                .child(state.localized_pack_description(pack)),
                        ),
                )
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_2()
                                .children(pack.app_slugs.iter().take(6).filter_map(|slug| {
                                    state.curated_app_by_slug(slug).map(|a| {
                                        app_squircle_icon_with_cache(
                                            a,
                                            state.icon_paths.get(&a.slug).map(|p| p.as_path()),
                                            34.0,
                                        )
                                    })
                                })),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("hero-explore")
                                        .outline()
                                        .label(state.t("discover-explore-pack"))
                                        .on_click(move |_, _, cx| {
                                            let _ = &pack_slug;
                                            v_open.update(cx, |app, cx| {
                                                app.navigate(Screen::Packs, cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("hero-install")
                                        .primary()
                                        .icon(IconName::Download)
                                        .label(state.tf(
                                            "discover-install-all",
                                            &[(
                                                "count",
                                                altair_core::FluentValue::from(
                                                    app_slugs.len() as i64
                                                ),
                                            )],
                                        ))
                                        .on_click(move |_, window, cx| {
                                            let slugs = app_slugs.clone();
                                            v_install.update(cx, |app, cx| {
                                                app.install_pack(&slugs, window, cx);
                                            });
                                        }),
                                ),
                        ),
                ),
        )
}
